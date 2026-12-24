// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::library::encoded;
use crate::manifest::{hex, Chunk, Guid, Manifest};
use crate::{pieces, Epic, Error, Game, Result, Session};
use directec_content::{
    Ask, Download, GameFile, Pace, Part, Piece, Plan, Progress, Servers, Source, Web,
};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::Arc;

const RECORDS: &str = "directec";

#[derive(Debug, Clone)]
pub struct Key {
    folder: Arc<str>,
    place: String,
    chunk: Chunk,
}

impl Source<Key> for Servers {
    fn fetch(&self, key: &Key, attempt: u32, received: &AtomicU64) -> pieces::Result<Vec<u8>> {
        let path = format!("{}{}", key.folder, key.place);
        let bytes = self.get(&path, attempt, received)?;
        key.chunk.open(&bytes).map_err(|error| match error {
            Error::Content(error) => error,
            error => pieces::Error::Damaged(error.to_string()),
        })
    }

    fn hang_up(&self) {
        self.web.hang_up();
    }
}

#[derive(Deserialize)]
struct Builds {
    elements: Vec<Element>,
}

#[derive(Deserialize)]
struct Element {
    #[serde(default)]
    hash: String,
    manifests: Vec<Address>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Address {
    uri: String,
    #[serde(default)]
    query_params: Vec<Parameter>,
}

#[derive(Deserialize)]
struct Parameter {
    name: String,
    value: String,
}

impl Address {
    fn split(&self) -> Option<(&str, &str)> {
        let start = self.uri.find("://")? + 3;
        let path = start + self.uri[start..].find('/')?;
        let end = self.uri.rfind('/')?;
        (end >= path).then(|| (&self.uri[..path], &self.uri[path..end]))
    }

    fn whole(&self) -> String {
        let words = (self.query_params.iter())
            .map(|word| format!("{}={}", encoded(&word.name), encoded(&word.value)));
        let words: Vec<String> = words.collect();
        if words.is_empty() {
            self.uri.clone()
        } else {
            format!("{}?{}", self.uri, words.join("&"))
        }
    }
}

struct Described {
    manifest: Manifest,
    sum: String,
    folder: Arc<str>,
    servers: Vec<String>,
}

pub struct Build {
    game: Game,
    version: String,
    executable: String,
    arguments: String,
    plan: Plan<Key>,
    servers: Servers,
}

impl Epic {
    pub fn build(&self, session: &Session, game: &Game, connections: usize) -> Result<Build> {
        if let Some(launcher) = &game.other_launcher {
            return Err(Error::Refused(format!("managed.by.{launcher}")));
        }
        let mut all = vec![self.described(session, &game.namespace, &game.item, &game.app)?];
        for extension in &game.extensions {
            let (space, item) = (&extension.namespace, &extension.item);
            match self.described(session, space, item, &extension.app) {
                Ok(described) => all.push(described),
                Err(error) if error.name() == "epic-refused" => {}
                Err(error) => return Err(error),
            }
        }
        let servers = Servers::new(all[0].servers.clone(), Web::new(connections));
        let first = &all[0].manifest;
        if first.executable.trim().is_empty() {
            return Err(Error::Unexpected("the game has no program".into()));
        }
        Ok(Build {
            game: game.clone(),
            version: first.version.clone(),
            executable: first.executable.replace('\\', "/"),
            arguments: first.arguments.clone(),
            plan: plan(&all),
            servers,
        })
    }

    fn described(
        &self,
        session: &Session,
        space: &str,
        item: &str,
        app: &str,
    ) -> Result<Described> {
        let address = format!(
            "{}/launcher/api/public/assets/v2/platform/Windows/namespace/{}/catalogItem/{}/app/{}/label/Live",
            self.hosts.launcher,
            encoded(space),
            encoded(item),
            encoded(app)
        );
        let builds: Builds = self.json(session, &address, Ask::Get)?;
        let element = builds.elements.into_iter().next();
        let element = element.ok_or_else(|| Error::Refused("no.build".into()))?;
        let mut failure = Error::Unexpected("no server for the downloads".into());
        for address in &element.manifests {
            let Some((_, folder)) = address.split() else {
                continue;
            };
            let bytes = match self.web.get(&address.whole()) {
                Ok((200, bytes)) => bytes,
                Ok((status, _)) => {
                    failure = pieces::Error::Network(format!("description: {status}")).into();
                    continue;
                }
                Err(error) => {
                    failure = error.into();
                    continue;
                }
            };
            let sum = hex(&Sha1::digest(&bytes));
            if !element.hash.is_empty() && !element.hash.eq_ignore_ascii_case(&sum) {
                failure = pieces::Error::Damaged("the description".into()).into();
                continue;
            }
            let mut servers: Vec<String> = (element.manifests.iter())
                .filter_map(Address::split)
                .filter(|(_, other)| *other == folder)
                .map(|(server, _)| server.to_owned())
                .collect();
            servers.sort_by_key(|server| !server.starts_with("https://"));
            servers.dedup();
            return Ok(Described {
                manifest: Manifest::read(&bytes)?,
                sum,
                folder: folder.into(),
                servers,
            });
        }
        Err(failure)
    }
}

fn plan(all: &[Described]) -> Plan<Key> {
    let mut version = String::new();
    let mut last: HashMap<String, (usize, usize)> = HashMap::new();
    for (from, described) in all.iter().enumerate() {
        let _ = write!(version, "{} ", described.sum);
        for (at, file) in described.manifest.files.iter().enumerate() {
            last.insert(file.name.to_lowercase().replace('\\', "/"), (from, at));
        }
    }
    let mut kept: Vec<(usize, usize)> = last.into_values().collect();
    kept.sort_unstable();

    let mut files = Vec::new();
    let mut pieces: Vec<Piece<Key>> = Vec::new();
    let mut found: HashMap<(usize, Guid), usize> = HashMap::new();
    for (from, at) in kept {
        let described = &all[from];
        let file = &described.manifest.files[at];
        let mut size = 0;
        for part in &file.parts {
            let piece = *found.entry((from, part.chunk)).or_insert_with(|| {
                let chunk = &described.manifest.chunks[&part.chunk];
                pieces.push(Piece {
                    key: Key {
                        folder: described.folder.clone(),
                        place: described.manifest.place(chunk),
                        chunk: chunk.clone(),
                    },
                    bytes: chunk.bytes,
                    parts: Vec::new(),
                });
                pieces.len() - 1
            });
            pieces[piece].parts.push(Part {
                file: files.len(),
                at: size,
                from: part.from as usize,
                length: part.size as usize,
                sum: None,
            });
            size += u64::from(part.size);
        }
        files.push(GameFile {
            name: file.name.clone(),
            size,
            sha1: file.sha1.filter(|_| size > 0),
        });
    }
    Plan {
        version: version.trim_end().to_owned(),
        files,
        folders: Vec::new(),
        pieces,
    }
}

impl Build {
    pub fn size(&self) -> u64 {
        self.plan.size()
    }

    pub fn install(
        &self,
        root: &Path,
        pace: Pace,
        is_repair: bool,
        progress: &Progress,
    ) -> Result<Installed> {
        let place = Place::new(root, &self.game.app, &self.game.folder)?;
        Download {
            folder: &place.folder,
            record: &place.record,
            pace,
            is_repair,
        }
        .run(&self.plan, &self.servers, progress)?;
        let installed = Installed {
            game: self.game.clone(),
            version: self.version.clone(),
            executable: self.executable.clone(),
            arguments: self.arguments.clone(),
            folder: place.folder.clone(),
            bytes: self.plan.size(),
        };
        place.write(&installed)?;
        Ok(installed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    pub game: Game,
    pub version: String,
    pub executable: String,
    pub arguments: String,
    pub folder: PathBuf,
    pub bytes: u64,
}

impl Installed {
    pub fn all(root: &Path) -> Vec<Self> {
        let entries = fs::read_dir(root.join(RECORDS));
        let mut all: Vec<Self> = (entries.into_iter().flatten().flatten())
            .filter(|entry| entry.path().extension().is_some_and(|name| name == "json"))
            .filter_map(|entry| serde_json::from_slice(&fs::read(entry.path()).ok()?).ok())
            .filter_map(|mut one: Self| {
                one.folder = root.join(one.folder.file_name()?);
                one.folder.join(&one.executable).is_file().then_some(one)
            })
            .collect();
        all.sort_by_key(|one| one.game.name.to_lowercase());
        all
    }
}

pub struct Place {
    pub folder: PathBuf,
    described: PathBuf,
    record: PathBuf,
}

impl Place {
    pub fn new(root: &Path, app: &str, folder: &str) -> Result<Self> {
        let is_plain = |name: &str| {
            !name.trim_matches([' ', '.']).is_empty()
                && !name.contains(|c: char| c.is_control() || "\\/:*?\"<>|".contains(c))
        };
        if !is_plain(app) || !is_plain(folder) || folder.eq_ignore_ascii_case(RECORDS) {
            return Err(Error::Unexpected(
                "the folder of the game has no name".into(),
            ));
        }
        let records = root.join(RECORDS);
        let mut place = Self {
            folder: root.join(folder),
            described: records.join(format!("{app}.json")),
            record: records.join(format!("{app}.txt")),
        };
        let is_taken = |one: &Installed| one.game.app != app && one.folder == place.folder;
        if Installed::all(root).iter().any(is_taken) {
            place.folder = root.join(format!("{folder} {app}"));
        }
        Ok(place)
    }

    fn write(&self, installed: &Installed) -> Result<()> {
        let text = serde_json::to_vec(installed).map_err(io::Error::other)?;
        let new = self.described.with_extension("part");
        fs::write(&new, text)?;
        fs::rename(&new, &self.described)?;
        Ok(())
    }

    pub fn remove(&self) -> Result<()> {
        for result in [
            fs::remove_file(&self.described),
            fs::remove_dir_all(&self.folder),
            fs::remove_file(&self.record),
        ] {
            match result {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
                _ => {}
            }
        }
        Ok(())
    }
}

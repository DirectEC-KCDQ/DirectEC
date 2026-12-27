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

pub(crate) fn is_plain(name: &str) -> bool {
    !name.trim_matches([' ', '.']).is_empty()
        && !name.contains(|c: char| c.is_control() || "\\/:*?\"<>|".contains(c))
}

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

    pub fn size(&self, session: &Session, game: &Game) -> Result<u64> {
        Ok(self.build(session, game, 1)?.size())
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
            executable: real_name(&place.folder, &self.executable)?,
            arguments: self.arguments.clone(),
            folder: place.folder.clone(),
            bytes: self.plan.size(),
        };
        place.write(&installed)?;
        Ok(installed)
    }
}

fn real_name(folder: &Path, name: &str) -> Result<String> {
    let mut real = PathBuf::new();
    for part in name.split('/').filter(|part| !part.is_empty()) {
        let entries = fs::read_dir(folder.join(&real))?;
        let mut names = entries.flatten().map(|entry| entry.file_name());
        let found = names.find(|entry| entry.eq_ignore_ascii_case(part));
        real.push(found.ok_or_else(|| Error::Unexpected(format!("no program {name}")))?);
    }
    Ok(real.to_string_lossy().replace('\\', "/"))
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
                Some(one)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::tests::{game, session};
    use crate::manifest::{made, File, Part as FilePart};
    use crate::service::fake::{refusal, Store};
    use crate::Extension;
    use std::sync::{Arc, Mutex, OnceLock};

    const PACE: Pace = Pace {
        connections: 2,
        limit: None,
    };

    #[derive(Default, Clone)]
    struct Made {
        manifest: Vec<u8>,
        chunks: HashMap<String, Vec<u8>>,
    }

    fn made(version: &str, files: &[(&str, &[u8])]) -> Made {
        let mut chunks = HashMap::new();
        let (mut list, mut described) = (Vec::new(), Vec::new());
        for (at, (name, content)) in files.iter().enumerate() {
            let number = version.len() as u32 * 100 + at as u32;
            let (chunk, bytes) = made::chunk(number, content);
            chunks.insert(hex(&number.to_be_bytes()), bytes);
            described.push(File {
                name: (*name).into(),
                sha1: Some(Sha1::digest(content).into()),
                parts: vec![FilePart {
                    chunk: chunk.guid,
                    from: 0,
                    size: content.len() as u32,
                }],
            });
            list.push(chunk);
        }
        Made {
            manifest: made::manifest(version, &list, &described),
            chunks,
        }
    }

    fn store(games: Arc<Mutex<HashMap<&'static str, Made>>>) -> Store {
        let own = Arc::new(OnceLock::<String>::new());
        let address = own.clone();
        let store = Store::open(move |asked| {
            let games = games.lock().unwrap();
            let path = asked.line.trim_start_matches("GET ");
            if let Some((_, app)) = path.split_once("/app/") {
                let Some(made) = games.get(app.trim_end_matches("/label/Live")) else {
                    return (404, refusal("launcher.not_found"));
                };
                assert_eq!(asked.authorization, "bearer access-1");
                let sum = hex(&Sha1::digest(&made.manifest));
                let app = app.trim_end_matches("/label/Live");
                let uri = format!("{}/Builds/{app}/live.manifest", own.get().unwrap());
                let answer = format!(
                    r#"{{"elements":[{{"appName":"{app}","hash":"{sum}","manifests":[
                        {{"uri":"http://127.0.0.1:9/Builds/{app}/live.manifest"}},
                        {{"uri":"{uri}","queryParams":[{{"name":"f_token","value":"a=b/c"}}]}}]}}]}}"#
                );
                return (200, answer.into());
            }
            assert_eq!(asked.authorization, "");
            let app = path.split('/').nth(2).unwrap();
            let made = &games[app];
            if path.ends_with("live.manifest?f_token=a%3Db%2Fc") {
                return (200, made.manifest.clone());
            }
            let found = made.chunks.iter().find(|(name, _)| {
                let name = name.to_uppercase();
                path.split('/')
                    .next_back()
                    .is_some_and(|end| end.contains(&*name))
            });
            found.map_or((404, Vec::new()), |(_, bytes)| (200, bytes.clone()))
        });
        address.set(store.address.clone()).unwrap();
        store
    }

    fn shelf(games: &[(&'static str, Made)]) -> Arc<Mutex<HashMap<&'static str, Made>>> {
        Arc::new(Mutex::new(games.iter().cloned().collect()))
    }

    #[test]
    fn a_game_is_installed_completed_updated_then_removed() {
        let fish = made(
            "1.0",
            &[("bin/otter.exe", b"program"), ("Data/a.pak", b"first")],
        );
        let addon = made(
            "extra",
            &[("data/A.pak", b"better"), ("Data/b.pak", b"more")],
        );
        let games = shelf(&[("Fish", fish), ("Addon", addon)]);
        let store = store(games.clone());
        let mut game = game();
        let extension = |app: &str| Extension {
            app: app.into(),
            namespace: "n1".into(),
            item: "i2".into(),
        };
        game.extensions = vec![extension("Addon"), extension("Key")];

        let root = tempfile::tempdir().unwrap();
        let epic = store.epic();
        let build = epic.build(&session(), &game, 2).unwrap();
        assert_eq!(build.size(), 7 + 6 + 4);
        assert!(Installed::all(root.path()).is_empty());
        let progress = Progress::default();
        let installed = build.install(root.path(), PACE, false, &progress).unwrap();
        assert_eq!(installed.folder, root.path().join("Fish"));
        assert_eq!(
            (
                &*installed.executable,
                &*installed.arguments,
                installed.bytes
            ),
            ("bin/otter.exe", "-windowed", 17)
        );
        let read = |name: &str| fs::read(installed.folder.join(name)).unwrap();
        assert_eq!(read("bin/otter.exe"), b"program");
        assert_eq!(read("data/A.pak"), b"better");
        assert_eq!(read("data/b.pak"), b"more");
        assert_eq!(fs::read_dir(&installed.folder).unwrap().count(), 2);
        assert_eq!(
            Installed::all(root.path()),
            std::slice::from_ref(&installed)
        );

        let new = made("1.1.0", &[("Bin/Otter.exe", b"newer")]);
        games.lock().unwrap().insert("Fish", new);
        game.extensions.clear();
        let build = epic.build(&session(), &game, 2).unwrap();
        let updated = build.install(root.path(), PACE, false, &progress).unwrap();
        assert_eq!(updated.version, "1.1.0");
        assert_eq!(read("bin/otter.exe"), b"newer");
        assert_eq!(Installed::all(root.path()), std::slice::from_ref(&updated));
        let program = updated.folder.join(&updated.executable);
        fs::remove_file(&program).unwrap();
        assert_eq!(Installed::all(root.path()), [updated]);

        let place = Place::new(root.path(), "Fish", "Fish").unwrap();
        place.remove().unwrap();
        place.remove().unwrap();
        assert!(Installed::all(root.path()).is_empty() && !place.folder.exists());
    }

    #[test]
    fn the_size_of_a_game_is_known_before_it_is_installed() {
        let fish = made(
            "1.0",
            &[("Bin/Otter.exe", b"program"), ("Data/a.pak", b"first")],
        );
        let store = store(shelf(&[("Fish", fish)]));
        assert_eq!(store.epic().size(&session(), &game()).unwrap(), 7 + 5);
        let asked = store.asked();
        assert!(!asked.iter().any(|one| one.line.contains(".chunk")));

        let mut other = game();
        other.other_launcher = Some("The EA App".into());
        assert_eq!(
            store.epic().size(&session(), &other).unwrap_err().name(),
            "epic-refused"
        );
    }

    #[test]
    fn what_epic_sends_stays_in_the_folder_of_the_game() {
        let root = tempfile::tempdir().unwrap();
        for name in ["../out.txt", "Bin/../../out.txt", "/out.txt", "C:/out.txt"] {
            let bad = made("1.0", &[("Bin/Otter.exe", b"program"), (name, b"out")]);
            let store = store(shelf(&[("Fish", bad)]));
            let progress = Progress::default();
            let error = match store.epic().build(&session(), &game(), 2) {
                Ok(build) => build
                    .install(&root.path().join("games"), PACE, false, &progress)
                    .unwrap_err(),
                Err(error) => error,
            };
            assert_eq!(error.name(), "damaged-download", "{name}");
            assert!(!root.path().join("out.txt").exists());
        }
        for (app, folder) in [("..", "a"), ("a/b", "a"), ("a", ".."), ("a", "directec")] {
            assert!(
                Place::new(root.path(), app, folder).is_err(),
                "{app} {folder}"
            );
        }
    }

    #[test]
    fn a_description_that_was_changed_is_refused() {
        let mut fish = made("1.0", &[("Bin/Otter.exe", b"program")]);
        let good = fish.manifest.clone();
        let games = shelf(&[("Fish", fish.clone())]);
        let store = store(games.clone());
        assert!(store.epic().build(&session(), &game(), 2).is_ok());

        let (_, other) = made::chunk(300, b"PROGRAM");
        fish.chunks
            .values_mut()
            .for_each(|bytes| *bytes = other.clone());
        fish.manifest = good;
        games.lock().unwrap().insert("Fish", fish);
        let build = store.epic().build(&session(), &game(), 2).unwrap();
        let key = &build.plan.pieces[0].key;
        let is_there = |server: &String| **server == store.address;
        let at = build.servers.list.iter().position(is_there).unwrap();
        let good = Servers::new(vec![build.servers.list[at].clone()], Web::new(1));
        let error = good.fetch(key, 0, &AtomicU64::new(0)).unwrap_err();
        assert!(matches!(error, pieces::Error::Damaged(_)), "{error}");
    }

    #[test]
    fn a_game_of_another_launcher_is_not_downloaded() {
        let store = store(shelf(&[]));
        let mut game = game();
        let epic = store.epic();
        assert_eq!(
            epic.build(&session(), &game, 2).err().unwrap().name(),
            "epic-refused"
        );
        game.other_launcher = Some("Origin".into());
        assert!(epic.build(&session(), &game, 2).is_err());
        assert_eq!(store.asked().len(), 1);
    }

    #[test]
    fn two_games_never_share_a_folder() {
        let games = shelf(&[("Fish", made("1.0", &[("Bin/Otter.exe", b"program")]))]);
        let store = store(games);
        let root = tempfile::tempdir().unwrap();
        let build = store.epic().build(&session(), &game(), 2).unwrap();
        build
            .install(root.path(), PACE, false, &Progress::default())
            .unwrap();
        let other = Place::new(root.path(), "Bird", "Fish").unwrap();
        assert_eq!(other.folder, root.path().join("Fish Bird"));
        let same = Place::new(root.path(), "Fish", "Fish").unwrap();
        assert_eq!(same.folder, root.path().join("Fish"));
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::library::{self, Game, GameDepot};
use crate::manifest::{self, Key};
use crate::messages::{self as m, kind};
use crate::{pieces, Client, Code, Error, Result, Web};
use directec_content::{Download, GameFile, Pace, Part, Piece, Plan, Progress, Servers, Source};
use directec_steam::vdf::Table;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MOST_SERVERS: u32 = 20;
const MANIFEST_ATTEMPTS: u32 = 3;
const RACERS: usize = 5;
const HEAD_START: Duration = Duration::from_millis(700);
const FULLY_INSTALLED: u32 = 4;

#[derive(Debug, Clone)]
pub struct Choice {
    pub language: String,
}

#[derive(Debug, Clone)]
pub struct Chunk {
    depot: u32,
    key: Arc<Key>,
    id: [u8; 20],
    size: u32,
}

struct Content {
    depot: GameDepot,
    key: Arc<Key>,
    files: Vec<manifest::File>,
}

pub struct Depots {
    game: Game,
    owner: u64,
    language: String,
    contents: Vec<GameDepot>,
    plan: Plan<Chunk>,
    servers: Servers,
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn find_servers(client: &mut Client, app: u32, web: Web) -> Result<Servers> {
    let question = m::Servers {
        cell: Some(client.cell()),
        most: Some(MOST_SERVERS),
    };
    let method = "ContentServerDirectory.GetServersForSteamPipe#1";
    let answer: m::ServersAnswer = client.call(method, &question)?;
    let mut found: Vec<m::ContentServer> = (answer.servers.into_iter())
        .filter(|server| {
            let kind = server.kind.as_deref().unwrap_or_default();
            matches!(kind, "CDN" | "SteamCache")
                && server.is_for_china != Some(true)
                && (server.only_for.is_empty() || server.only_for.contains(&app))
        })
        .collect();
    found.sort_by(|a, b| a.load.unwrap_or(0.0).total_cmp(&b.load.unwrap_or(0.0)));
    let list: Vec<String> = (found.into_iter())
        .filter_map(|server| {
            let is_secure = matches!(server.https.as_deref(), Some("mandatory" | "optional"));
            let scheme = if is_secure { "https" } else { "http" };
            Some(format!("{scheme}://{}", server.host?))
        })
        .collect();
    if list.is_empty() {
        return Err(Error::Unexpected("no server for the downloads".into()));
    }
    Ok(Servers::new(list, web))
}

fn first_answer(servers: &Servers, path: &str) -> pieces::Result<Vec<u8>> {
    let web = Web::new(RACERS);
    let (tell, hear) = channel();
    let mut running: Vec<usize> = Vec::new();
    let mut asked = 0;
    let answer = loop {
        if asked < RACERS {
            let at = servers.ranking.best();
            let (web, tell) = (web.clone(), tell.clone());
            let address = format!("{}{path}", servers.list[at]);
            std::thread::spawn(move || {
                let start = Instant::now();
                let _ = tell.send((at, start, web.get(&address)));
            });
            running.push(at);
            asked += 1;
        }
        let Ok((at, start, answer)) = hear.recv_timeout(HEAD_START) else {
            continue;
        };
        running.retain(|other| *other != at);
        let address = &servers.list[at];
        let failure = match answer {
            Ok((200, body)) => {
                servers.ranking.answered(at, Some(body.len()), start);
                break Ok(body);
            }
            Ok((status, _)) => format!("{address} answers {status}"),
            Err(error) => format!("{address}: {error}"),
        };
        servers.ranking.answered(at, None, start);
        if running.is_empty() && asked == RACERS {
            break Err(pieces::Error::Network(failure));
        }
    };
    web.hang_up();
    (running.into_iter()).for_each(|at| servers.ranking.left(at));
    answer
}

impl Source<Chunk> for Servers {
    fn fetch(&self, chunk: &Chunk, attempt: u32, received: &AtomicU64) -> pieces::Result<Vec<u8>> {
        let id = hex(&chunk.id);
        let path = format!("/depot/{}/chunk/{id}", chunk.depot);
        let bytes = self.get(&path, attempt, received)?;
        let clear = manifest::open_chunk(&bytes, &chunk.key, chunk.size)
            .map_err(|error| pieces::Error::Damaged(format!("{id}: {error}")))?;
        if <[u8; 20]>::from(Sha1::digest(&clear)) != chunk.id {
            return Err(pieces::Error::Damaged(id));
        }
        Ok(clear)
    }

    fn hang_up(&self) {
        self.web.hang_up();
    }
}

struct Origin {
    depot: u32,
    key: Arc<Key>,
    chunks: Vec<manifest::Chunk>,
}

fn plan(game: &Game, contents: Vec<Content>) -> Plan<Chunk> {
    let mut version = format!("{}", game.build);
    let mut files: Vec<(GameFile, Option<Origin>)> = Vec::new();
    let mut known: HashMap<String, usize> = HashMap::new();
    let mut folders = Vec::new();
    for content in contents {
        let _ = write!(version, " {}:{}", content.depot.id, content.depot.manifest);
        for file in content.files {
            if file.is_folder {
                folders.push(file.name);
                continue;
            }
            let at = files.len();
            let same = known.insert(file.name.to_lowercase().replace('\\', "/"), at);
            let described = GameFile {
                name: file.name,
                size: file.size,
                sha1: file.sha1.filter(|_| file.size > 0),
            };
            files.push((
                described,
                Some(Origin {
                    depot: content.depot.id,
                    key: content.key.clone(),
                    chunks: file.chunks,
                }),
            ));
            if let Some(same) = same {
                files[same].1 = None;
            }
        }
    }
    files.retain(|(_, content)| content.is_some());
    let mut pieces: Vec<Piece<Chunk>> = Vec::new();
    let mut found: HashMap<(u32, [u8; 20]), usize> = HashMap::new();
    let mut all = Vec::new();
    for (file, (described, content)) in files.into_iter().enumerate() {
        all.push(described);
        let Origin { depot, key, chunks } = content.expect("only those with a content are left");
        for chunk in chunks {
            let at = *found.entry((depot, chunk.id)).or_insert_with(|| {
                pieces.push(Piece {
                    key: Chunk {
                        depot,
                        key: key.clone(),
                        id: chunk.id,
                        size: chunk.size,
                    },
                    bytes: u64::from(chunk.packed_size),
                    parts: Vec::new(),
                });
                pieces.len() - 1
            });
            pieces[at].parts.push(Part {
                file,
                at: chunk.at,
                from: 0,
                length: chunk.size as usize,
                sum: Some(chunk.id),
            });
        }
    }
    Plan {
        version,
        files: all,
        folders,
        pieces,
    }
}

impl Depots {
    pub fn prepare(
        client: &mut Client,
        game: &Game,
        choice: &Choice,
        connections: usize,
    ) -> Result<Self> {
        let mut game = game.clone();
        if let Some(now) = library::one(client, game.id)? {
            game.build = now.build;
            for depot in &mut game.depots {
                if let Some(new) = now.depots.iter().find(|new| new.id == depot.id) {
                    depot.manifest = new.manifest;
                    depot.size = new.size;
                    depot.download = new.download;
                }
            }
        }
        let depots: Vec<GameDepot> = game
            .depots_for(&choice.language)
            .into_iter()
            .cloned()
            .collect();
        if depots.is_empty() || game.folder.is_empty() {
            return Err(Error::Unexpected("nothing to download".into()));
        }
        let servers = find_servers(client, game.id, Web::new(connections))?;
        let mut contents = Vec::new();
        for depot in &depots {
            let key = Arc::new(key_of(client, depot)?);
            let files = files_of(client, &servers, depot, &key)?;
            contents.push(Content {
                depot: depot.clone(),
                key,
                files,
            });
        }
        Ok(Self {
            owner: client.steam_id(),
            language: choice.language.clone(),
            contents: depots,
            plan: plan(&game, contents),
            game,
            servers,
        })
    }

    pub fn size(&self) -> u64 {
        self.plan.size()
    }

    pub fn install(
        &self,
        place: &Installation,
        pace: Pace,
        is_repair: bool,
        progress: &Progress,
    ) -> Result<PathBuf> {
        Download {
            folder: &place.folder,
            record: &place.record,
            pace,
            is_repair,
        }
        .run(&self.plan, &self.servers, progress)?;
        let played = place.played();
        place.write(&self.described(played))?;
        Ok(place.folder.clone())
    }

    fn described(&self, played: u64) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        let mut depots = String::new();
        for depot in &self.contents {
            let extension = depot
                .extension
                .map(|id| format!("\t\t\t\"dlcappid\"\t\t\"{id}\"\n"));
            let _ = write!(
                depots,
                "\t\t\"{}\"\n\t\t{{\n\t\t\t\"manifest\"\t\t\"{}\"\n\t\t\t\"size\"\t\t\"{}\"\n{}\t\t}}\n",
                depot.id,
                depot.manifest,
                depot.size,
                extension.unwrap_or_default()
            );
        }
        let language = |name| {
            format!(
                "\t\"{name}\"\n\t{{\n\t\t\"language\"\t\t\"{}\"\n\t}}\n",
                self.language
            )
        };
        let mut text = "\"AppState\"\n{\n".to_owned();
        let size = self.plan.size();
        for (name, value) in [
            ("appid", self.game.id.to_string()),
            ("universe", "1".into()),
            ("name", self.game.name.replace(['"', '\\', '\n'], "")),
            ("StateFlags", FULLY_INSTALLED.to_string()),
            ("installdir", self.game.folder.clone()),
            ("LastUpdated", now.to_string()),
            ("LastPlayed", played.to_string()),
            ("SizeOnDisk", size.to_string()),
            ("StagingSize", "0".into()),
            ("buildid", self.game.build.to_string()),
            ("LastOwner", self.owner.to_string()),
            ("AutoUpdateBehavior", "0".into()),
            ("AllowOtherDownloadsWhileRunning", "0".into()),
            ("ScheduledAutoUpdate", "0".into()),
        ] {
            let _ = writeln!(text, "\t\"{name}\"\t\t\"{value}\"");
        }
        let _ = write!(text, "\t\"InstalledDepots\"\n\t{{\n{depots}\t}}\n");
        text + &language("UserConfig") + &language("MountedConfig") + "}\n"
    }
}

fn key_of(client: &mut Client, depot: &GameDepot) -> Result<Key> {
    let question = m::DepotKey {
        depot: Some(depot.id),
        app: Some(depot.app),
    };
    let job = client.ask(kind::DEPOT_KEY, &question)?;
    let packet = client.answer(kind::DEPOT_KEY_ANSWER, job)?;
    let answer: m::DepotKeyAnswer = packet.decode()?;
    Code::check(answer.result, "key of the files")?;
    let key = answer.key.and_then(|key| key.try_into().ok());
    key.map(Key)
        .ok_or_else(|| Error::Unexpected("a key has another size".into()))
}

fn files_of(
    client: &mut Client,
    servers: &Servers,
    depot: &GameDepot,
    key: &Key,
) -> Result<Vec<manifest::File>> {
    let mut failure = Error::Network("no answer".into());
    for _ in 0..MANIFEST_ATTEMPTS {
        let question = m::ManifestCode {
            app: Some(depot.app),
            depot: Some(depot.id),
            manifest: Some(depot.manifest),
            branch: Some("public".into()),
        };
        let method = "ContentServerDirectory.GetManifestRequestCode#1";
        let answer: m::ManifestCodeAnswer = client.call(method, &question)?;
        let code = answer.code.filter(|code| *code != 0);
        let code = code.ok_or(Error::Steam(Code::ACCESS_DENIED, "list of the files"))?;
        let path = format!("/depot/{}/manifest/{}/5/{code}", depot.id, depot.manifest);
        match first_answer(servers, &path) {
            Ok(bytes) => return manifest::read(&bytes, key),
            Err(error) => failure = error.into(),
        }
    }
    Err(failure)
}

#[cfg(unix)]
fn link(real: &Path, name: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(real, name)
}

#[cfg(not(unix))]
fn link(_real: &Path, _name: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

pub struct Installation {
    folder: PathBuf,
    described: PathBuf,
    record: PathBuf,
}

impl Installation {
    pub fn new(steamapps: &Path, app: u32, folder: &str) -> Result<Self> {
        let is_plain = !folder.is_empty() && !folder.contains(['/', '\\', '\0', ':', '"', '\n']);
        if !is_plain || folder.trim_end_matches([' ', '.']).is_empty() {
            return Err(Error::Unexpected(
                "the folder of the game has no name".into(),
            ));
        }
        Ok(Self {
            folder: steamapps.join("common").join(folder),
            described: steamapps.join(format!("appmanifest_{app}.acf")),
            record: steamapps.join(format!("directec/{app}.txt")),
        })
    }

    pub fn put_on(&self, disk: &Path) -> io::Result<()> {
        let name = self.folder.file_name().unwrap_or_default();
        let real = disk.join(name);
        match fs::read_link(&self.folder) {
            Ok(known) if known == real => fs::create_dir_all(real),
            Ok(_) => Ok(()),
            Err(_) if self.folder.exists() => Ok(()),
            Err(_) => {
                fs::create_dir_all(&real)?;
                if let Some(folder) = self.folder.parent() {
                    fs::create_dir_all(folder)?;
                }
                link(&real, &self.folder)
            }
        }
    }

    pub fn is_away(&self) -> bool {
        fs::read_link(&self.folder).is_ok() && !self.folder.exists()
    }

    pub fn has_started(&self) -> bool {
        self.record.is_file() && !self.described.is_file()
    }

    fn played(&self) -> u64 {
        let text = fs::read_to_string(&self.described).unwrap_or_default();
        let table = Table::parse(&text);
        let state = table.at(&["AppState"]);
        state
            .and_then(|state| state.number("LastPlayed"))
            .unwrap_or(0)
    }

    fn write(&self, text: &str) -> Result<()> {
        let new = self.described.with_extension("directec");
        fs::write(&new, text)
            .and_then(|()| fs::rename(&new, &self.described))
            .map_err(|error| pieces::Error::Io(error).into())
    }

    pub fn remove(&self) -> io::Result<()> {
        let is_missing = |error: &io::Error| error.kind() == io::ErrorKind::NotFound;
        let files = match fs::read_link(&self.folder) {
            Ok(real) => fs::remove_dir_all(real)
                .or_else(|error| {
                    if is_missing(&error) {
                        Ok(())
                    } else {
                        Err(error)
                    }
                })
                .and_then(|()| fs::remove_file(&self.folder)),
            Err(_) => fs::remove_dir_all(&self.folder),
        };
        for result in [
            fs::remove_file(&self.described),
            files,
            fs::remove_file(&self.record),
        ] {
            result.or_else(|error| {
                if is_missing(&error) {
                    Ok(())
                } else {
                    Err(error)
                }
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(id: u8, at: u64) -> manifest::Chunk {
        manifest::Chunk {
            id: [id; 20],
            at,
            size: 10,
            packed_size: 5,
        }
    }

    fn file(name: &str, chunks: &[(u8, u64)]) -> manifest::File {
        manifest::File {
            name: name.into(),
            size: chunks.len() as u64 * 10,
            is_folder: false,
            sha1: Some([0; 20]),
            chunks: chunks.iter().map(|(id, at)| chunk(*id, *at)).collect(),
        }
    }

    fn game() -> Game {
        let depot = |id, manifest, extension| GameDepot {
            id,
            app: 10,
            manifest,
            size: 20,
            download: 10,
            language: String::new(),
            extension,
        };
        Game {
            id: 10,
            name: "Otter \"Quest\"".into(),
            is_shared: false,
            folder: "Otter Quest".into(),
            build: 77,
            bought: 0,
            cover: None,
            banner: None,
            safe_mode: None,
            look: None,
            depots: vec![depot(11, 111, None), depot(12, 112, Some(20))],
        }
    }

    fn depots() -> Depots {
        let game = game();
        let folder = manifest::File {
            is_folder: true,
            ..file("Data", &[])
        };
        let first = vec![
            folder,
            file("Data\\a.pak", &[(1, 0), (2, 10)]),
            file("b.txt", &[(3, 0)]),
        ];
        let second = vec![
            file("data/A.pak", &[(1, 0)]),
            file("c.txt", &[(1, 0), (1, 10)]),
        ];
        let content = |at: usize, files| Content {
            depot: game.depots[at].clone(),
            key: Arc::new(Key([0; 32])),
            files,
        };
        let plan = plan(&game, vec![content(0, first), content(1, second)]);
        Depots {
            owner: 42,
            language: "french".into(),
            contents: game.depots.clone(),
            plan,
            servers: Servers::new(Vec::new(), Web::new(1)),
            game,
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_game_can_be_on_another_disk() {
        let all = tempfile::tempdir().unwrap();
        let (steamapps, disk) = (all.path().join("steamapps"), all.path().join("disk"));
        let place = Installation::new(&steamapps, 10, "Otter").unwrap();
        place.put_on(&disk).unwrap();
        fs::write(steamapps.join("common/Otter/otter.exe"), "x").unwrap();
        assert!(disk.join("Otter/otter.exe").is_file());
        assert!(!place.is_away());
        place.put_on(&all.path().join("other")).unwrap();
        assert!(!all.path().join("other").exists());

        fs::rename(&disk, all.path().join("unplugged")).unwrap();
        assert!(place.is_away());
        fs::rename(all.path().join("unplugged"), &disk).unwrap();
        fs::write(disk.join("photo.jpg"), "x").unwrap();
        place.remove().unwrap();
        assert!(!disk.join("Otter").exists() && disk.join("photo.jpg").is_file());
        assert!(fs::symlink_metadata(steamapps.join("common/Otter")).is_err());
        place.remove().unwrap();
        fs::create_dir_all(steamapps.join("common/Otter")).unwrap();
        place.put_on(&disk).unwrap();
        assert!(!disk.join("Otter").exists());
    }

    #[test]
    fn the_last_depot_wins_and_the_same_bytes_are_asked_once() {
        let plan = depots().plan;
        let names: Vec<&str> = plan.files.iter().map(|file| &*file.name).collect();
        assert_eq!(names, ["b.txt", "data/A.pak", "c.txt"]);
        assert_eq!(plan.folders, ["Data"]);
        assert_eq!(plan.version, "77 11:111 12:112");
        let pieces: Vec<_> = (plan.pieces.iter())
            .map(|piece| (piece.key.depot, piece.key.id[0], piece.parts.len()))
            .collect();
        assert_eq!(pieces, [(11, 3, 1), (12, 1, 3)]);
        assert_eq!(plan.download_size(), 10);
    }

    #[test]
    fn the_client_of_valve_finds_the_game() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("steam.exe"), "").unwrap();
        let steamapps = root.path().join("steamapps");
        let place = Installation::new(&steamapps, 10, "Otter Quest").unwrap();
        fs::create_dir_all(&place.folder).unwrap();
        assert_eq!(place.played(), 0);
        place.write(&depots().described(1234)).unwrap();
        assert_eq!(place.played(), 1234);

        let steam = directec_steam::Steam::open(root.path()).unwrap();
        let apps = steam.apps(&|_| None);
        assert_eq!(apps.len(), 1);
        assert_eq!((apps[0].id, &*apps[0].name), (10, "Otter Quest"));
        assert!(apps[0].is_installed);
        assert_eq!(apps[0].last_played, 1234);
        let table = Table::parse(&fs::read_to_string(&place.described).unwrap());
        let depot = table.at(&["AppState", "InstalledDepots", "12"]).unwrap();
        assert_eq!(
            (depot.text("manifest"), depot.text("dlcappid")),
            (Some("112"), Some("20"))
        );
        let user = table.at(&["AppState", "UserConfig"]).unwrap();
        assert_eq!(user.text("language"), Some("french"));

        place.remove().unwrap();
        place.remove().unwrap();
        assert!(steam.apps(&|_| None).is_empty() && !place.folder.exists());
        for name in ["", "..", "a/b", "a\\b", "C:"] {
            assert!(Installation::new(&steamapps, 10, name).is_err(), "{name:?}");
        }
    }
}

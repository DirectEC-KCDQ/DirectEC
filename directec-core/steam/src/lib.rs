// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the Steam client of a Windows environment installed.
//!
//! Only the state of the games is read, and the limit of the downloads changed.
//! The names of the accounts and the tokens, which some of these files also hold,
//! are never looked at.

#![forbid(unsafe_code)]

mod achievements;
mod downloads;
mod vdf;

pub use achievements::{Achievement, Progress};
pub use downloads::Speed;

use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use vdf::{Table, Value};

/// Shared by all games, and not one of them.
const REDISTRIBUTABLES: u32 = 228_980;
const FULLY_INSTALLED: u32 = 1 << 2;
/// Files of Steam stay far below.
const LARGEST_FILE: u64 = 64 << 20;

/// State of the saves of a game, as Steam knew it last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cloud {
    /// Steam never said anything: the game may have no saves in the cloud.
    Unknown,
    Synchronized,
    InProgress,
    ChangesInCloud,
    ChangesLocally,
    /// The player will have to choose one of the two.
    Conflict,
    Disabled,
}

impl Cloud {
    fn from_name(name: &str) -> Self {
        match name {
            "synchronized" => Self::Synchronized,
            "inprogress" => Self::InProgress,
            "changesincloud" => Self::ChangesInCloud,
            "changeslocally" => Self::ChangesLocally,
            "changesincloudandlocally" | "conflictingchanges" => Self::Conflict,
            "disabled" => Self::Disabled,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct App {
    pub id: u32,
    pub name: String,
    pub folder: PathBuf,
    /// Otherwise Steam still has something to download.
    pub is_installed: bool,
    pub bytes: u64,
    pub bytes_to_download: u64,
    pub bytes_downloaded: u64,
    /// Seconds since 1970, 0 if never.
    pub last_played: u64,
    pub cloud: Cloud,
    /// None if the game has none, or if Steam never received them.
    pub achievements: Option<Progress>,
}

/// The folder of the Steam client.
pub struct Steam {
    root: PathBuf,
}

fn read(path: &Path) -> Option<Table> {
    if fs::metadata(path).ok()?.len() > LARGEST_FILE {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    Some(Table::parse(&String::from_utf8_lossy(&bytes)))
}

fn children(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path())
}

/// Identifier in the name of `appmanifest_<id>.acf`.
fn manifest_id(path: &Path) -> Option<u32> {
    let name = path.file_name()?.to_str()?;
    let id = name.strip_prefix("appmanifest_")?.strip_suffix(".acf")?;
    id.parse().ok()
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0'])
}

impl Steam {
    /// None if the client is not installed there.
    pub fn open(root: impl Into<PathBuf>) -> Option<Self> {
        let root = root.into();
        root.join("steam.exe").is_file().then_some(Self { root })
    }

    /// The client itself.
    pub fn program(&self) -> PathBuf {
        self.root.join("steam.exe")
    }

    /// The games, last played first. `locate` finds a folder of Windows.
    pub fn apps(&self, locate: &dyn Fn(&str) -> Option<PathBuf>) -> Vec<App> {
        let states = self.cloud_states();
        let mut apps: Vec<App> = Vec::new();
        for library in self.libraries(locate) {
            let steamapps = library.join("steamapps");
            for path in children(&steamapps).filter(|path| manifest_id(path).is_some()) {
                let Some(mut app) = read_app(&steamapps, &path) else {
                    continue;
                };
                if app.id == REDISTRIBUTABLES || apps.iter().any(|known| known.id == app.id) {
                    continue;
                }
                let state = states.iter().find(|(id, _)| *id == app.id);
                app.cloud = state.map_or(Cloud::Unknown, |(_, cloud)| *cloud);
                app.achievements = achievements::progress(&self.achievements(app.id, &[]));
                apps.push(app);
            }
        }
        apps.sort_by(|a, b| (b.last_played, &a.name).cmp(&(a.last_played, &b.name)));
        apps
    }

    fn libraries(&self, locate: &dyn Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
        let mut found = vec![self.root.clone()];
        let list = read(&self.root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
        let folders = list
            .at(&["libraryfolders"])
            .into_iter()
            .flat_map(Table::entries);
        for (_, folder) in folders {
            let path = match folder {
                Value::Table(folder) => folder.text("path"),
                Value::Text(_) => None,
            };
            if let Some(path) = path.and_then(locate) {
                if !found.contains(&path) {
                    found.push(path);
                }
            }
        }
        found
    }

    /// Of the account used last.
    fn cloud_states(&self) -> Vec<(u32, Cloud)> {
        let changed = |path: &PathBuf| fs::metadata(path).and_then(|file| file.modified()).ok();
        let config = children(&self.root.join("userdata"))
            .map(|account| account.join("config/localconfig.vdf"))
            .filter(|path| path.is_file())
            .max_by_key(changed)
            .and_then(|path| read(&path));
        let Some(config) = config else {
            return Vec::new();
        };
        let apps = config.at(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]);
        apps.into_iter()
            .flat_map(Table::entries)
            .filter_map(|(id, app)| match app {
                Value::Table(app) => {
                    let state = app.at(&["cloud"])?.text("last_sync_state")?;
                    Some((id.parse().ok()?, Cloud::from_name(state)))
                }
                Value::Text(_) => None,
            })
            .collect()
    }

    fn stats(&self) -> PathBuf {
        self.root.join("appcache/stats")
    }

    /// Those of a game, the last obtained first, in the first language it has.
    pub fn achievements(&self, id: u32, languages: &[&str]) -> Vec<Achievement> {
        achievements::achievements(&self.stats(), id, languages)
    }

    /// When Steam last wrote what the player obtained, in milliseconds since 1970.
    pub fn last_achievement_change(&self, id: u32) -> Option<u64> {
        achievements::last_change(&self.stats(), id)
    }

    /// The client must not be running.
    pub fn set_download_speed(&self, speed: Speed) -> io::Result<()> {
        downloads::set_speed(&self.root, speed)
    }

    /// The picture Steam shows for a game, upright rather than wide.
    pub fn cover(&self, id: u32, language: &str) -> Option<PathBuf> {
        cover(&self.root.join("appcache/librarycache"), id, language)
    }
}

fn read_app(steamapps: &Path, manifest: &Path) -> Option<App> {
    let file = read(manifest)?;
    let state = file.at(&["AppState"])?;
    let folder = state
        .text("installdir")
        .filter(|name| is_plain_name(name))?;
    Some(App {
        id: state.number("appid")?,
        name: state.text("name").unwrap_or(folder).to_owned(),
        folder: steamapps.join("common").join(folder),
        is_installed: state.number::<u32>("StateFlags")? & FULLY_INSTALLED != 0,
        bytes: state.number("SizeOnDisk").unwrap_or(0),
        bytes_to_download: state.number("BytesToDownload").unwrap_or(0),
        bytes_downloaded: state.number("BytesDownloaded").unwrap_or(0),
        last_played: state.number("LastPlayed").unwrap_or(0),
        cloud: Cloud::Unknown,
        achievements: None,
    })
}

/// Files are in `<id>/`, `<id>/<hash>/`, or in older versions `<id>_<name>`.
fn cover(cache: &Path, id: u32, language: &str) -> Option<PathBuf> {
    let folder = cache.join(id.to_string());
    let mut folders = vec![folder.clone()];
    folders.extend(children(&folder).filter(|path| path.is_dir()));
    let names = [
        "library_600x900",
        "library_capsule",
        "header",
        "library_header",
    ];
    names.iter().find_map(|name| {
        [format!("{name}_{language}.jpg"), format!("{name}.jpg")]
            .iter()
            .flat_map(|file| {
                let inside = folders.iter().map(move |folder| folder.join(file));
                inside.chain([cache.join(format!("{id}_{file}"))])
            })
            .find(|path| path.is_file())
    })
}

/// The number Steam gave to a game, from the files next to it.
pub fn app_of(game: &Path) -> Option<u32> {
    let number = |folder: &Path| -> Option<u32> {
        let path = folder.join("steam_appid.txt");
        let text = fs::read_to_string(path).ok()?;
        text.trim_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .ok()
    };
    if let Some(id) = number(game) {
        return Some(id);
    }
    // `<library>/steamapps/common/<game>`
    let common = game.parent()?;
    let steamapps = common.parent()?;
    let name = game.file_name()?.to_str()?;
    if !common.file_name()?.eq_ignore_ascii_case("common") {
        return None;
    }
    children(steamapps).find_map(|path| {
        let id = manifest_id(&path)?;
        let file = read(&path)?;
        let folder = file.at(&["AppState"])?.text("installdir")?;
        folder.eq_ignore_ascii_case(name).then_some(id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: PathBuf, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn manifest(id: u32, folder: &str, flags: u32, played: u32) -> String {
        format!(
            "\"AppState\"\n{{\n\"appid\" \"{id}\"\n\"name\" \"Game {id}\"\n\"StateFlags\" \"{flags}\"\n\
             \"installdir\" \"{folder}\"\n\"LastPlayed\" \"{played}\"\n\"SizeOnDisk\" \"1000\"\n\
             \"LastOwner\" \"76561198000000001\"\n}}"
        )
    }

    /// A client with a second library on another drive.
    fn installed(root: &Path) -> Steam {
        let steam = root.join("Steam");
        write(steam.join("steam.exe"), "");
        write(
            steam.join("steamapps/libraryfolders.vdf"),
            r#""libraryfolders" { "0" { "path" "C:\\Steam" } "1" { "path" "D:\\Games" } "2" { "path" "Z:\\gone" } }"#,
        );
        for (library, id, folder, flags, played) in [
            (&steam, 228_980, "Steamworks Shared", 4, 0),
            (&steam, 10, "Ten", 4, 100),
            (&root.join("Games"), 20, "Twenty", 1026, 0),
            (&root.join("Games"), 30, "../../escape", 4, 0),
            (&root.join("Games"), 40, "Forty", 6, 200),
        ] {
            let path = library.join(format!("steamapps/appmanifest_{id}.acf"));
            write(path, &manifest(id, folder, flags, played));
        }
        write(
            steam.join("userdata/1/config/localconfig.vdf"),
            r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "Apps" {
                "10" { "cloud" { "last_sync_state" "synchronized" } }
                "40" { "cloud" { "last_sync_state" "conflictingchanges" } "LastPlayed" "1" } } } } }
                "SharedAuth" { "AuthData" "secret" } }"#,
        );
        Steam::open(steam).unwrap()
    }

    #[test]
    fn games_of_every_library_are_listed() {
        let root = tempfile::tempdir().unwrap();
        let steam = installed(root.path());
        let locate = |path: &str| match path {
            "C:\\Steam" => Some(root.path().join("Steam")),
            "D:\\Games" => Some(root.path().join("Games")),
            _ => None,
        };
        let apps = steam.apps(&locate);
        let summary: Vec<_> = apps
            .iter()
            .map(|app| (app.id, app.is_installed, app.cloud))
            .collect();
        assert_eq!(
            summary,
            [
                (40, true, Cloud::Conflict),
                (10, true, Cloud::Synchronized),
                (20, false, Cloud::Unknown),
            ]
        );
        assert_eq!(
            apps[1].folder,
            root.path().join("Steam/steamapps/common/Ten")
        );
        assert_eq!(app_of(&apps[1].folder), Some(10));
        assert_eq!(apps[1].achievements, None);
        achievements::tests::write_stats(&steam.stats(), 10);
        let expected = Progress {
            unlocked: 2,
            total: 3,
        };
        assert_eq!(steam.apps(&locate)[1].achievements, Some(expected));
        assert!(Steam::open(root.path()).is_none());
    }

    #[test]
    fn covers_are_found_in_every_layout() {
        let root = tempfile::tempdir().unwrap();
        let steam = installed(root.path());
        let cache = root.path().join("Steam/appcache/librarycache");
        for path in [
            "10/header.jpg",
            "10/0a1b/library_600x900.jpg",
            "20/library_600x900.jpg",
            "20/library_600x900_french.jpg",
            "30_library_600x900.jpg",
            "40/logo.png",
        ] {
            write(cache.join(path), "picture");
        }
        let found = |id| steam.cover(id, "french");
        assert_eq!(found(10), Some(cache.join("10/0a1b/library_600x900.jpg")));
        assert_eq!(found(20), Some(cache.join("20/library_600x900_french.jpg")));
        assert_eq!(found(30), Some(cache.join("30_library_600x900.jpg")));
        assert_eq!(found(40), None);
    }

    #[test]
    fn a_game_may_carry_its_number() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(app_of(root.path()), None);
        write(root.path().join("steam_appid.txt"), "\u{feff}329050\r\n");
        assert_eq!(app_of(root.path()), Some(329_050));
    }
}

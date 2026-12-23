// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the Epic Games launcher of a Windows environment installed.
//!
//! The launcher describes each game in a file of its own. Nothing else is read: neither
//! its settings, nor its logs, which may say something of the account.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const LAUNCHER: &str =
    "Program Files/Epic Games/Launcher/Portal/Binaries/Win64/EpicGamesLauncher.exe";
const MANIFESTS: &str = "ProgramData/Epic/EpicGamesLauncher/Data/Manifests";
/// These files stay far below.
const LARGEST_FILE: u64 = 16 << 20;

/// The fields of a file `.item` that matter here.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Manifest {
    app_name: String,
    display_name: String,
    install_location: String,
    launch_executable: String,
    install_size: u64,
    #[serde(rename = "bIsIncompleteInstall")]
    is_incomplete: bool,
    app_categories: Vec<String>,
    catalog_namespace: String,
    catalog_item_id: String,
    /// Another one for what completes a game.
    main_game_app_name: String,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            app_name: String::new(),
            display_name: String::new(),
            install_location: String::new(),
            launch_executable: String::new(),
            install_size: 0,
            is_incomplete: true,
            app_categories: Vec::new(),
            catalog_namespace: String::new(),
            catalog_item_id: String::new(),
            main_game_app_name: String::new(),
        }
    }
}

impl Manifest {
    fn read(path: &Path) -> Option<Self> {
        if fs::metadata(path).ok()?.len() > LARGEST_FILE {
            return None;
        }
        let text = fs::read_to_string(path).ok()?;
        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
    }

    /// Neither an extension of a game, nor the Unreal Engine.
    fn is_game(&self) -> bool {
        let has = |name: &str| self.app_categories.iter().any(|one| one == name);
        has("games")
            && !has("addons")
            && (self.main_game_app_name.is_empty() || self.main_game_app_name == self.app_name)
    }

    fn app(self, locate: &dyn Fn(&str) -> Option<PathBuf>) -> Option<App> {
        if !self.is_game() || self.app_name.is_empty() || self.launch_executable.is_empty() {
            return None;
        }
        let folder = locate(&self.install_location)?;
        let id = [
            self.catalog_namespace.as_str(),
            &self.catalog_item_id,
            &self.app_name,
        ]
        .join(":");
        Some(App {
            id,
            name: match self.display_name.trim() {
                "" => self.app_name,
                name => name.to_owned(),
            },
            folder,
            windows_folder: self.install_location,
            executable: self.launch_executable.replace('\\', "/"),
            is_installed: !self.is_incomplete,
            bytes: self.install_size,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct App {
    /// What the launcher calls it: three names separated by colons.
    pub id: String,
    pub name: String,
    pub folder: PathBuf,
    /// As the launcher wrote it, with its drive.
    pub windows_folder: String,
    /// From the folder, with slashes.
    pub executable: String,
    /// Otherwise the launcher still has something to download.
    pub is_installed: bool,
    pub bytes: u64,
}

/// The drive `C:` where the launcher is installed.
pub struct Epic {
    drive: PathBuf,
}

impl Epic {
    /// None if the launcher is not installed there.
    pub fn open(drive: impl Into<PathBuf>) -> Option<Self> {
        let drive = drive.into();
        drive.join(LAUNCHER).is_file().then_some(Self { drive })
    }

    pub fn program(&self) -> PathBuf {
        self.drive.join(LAUNCHER)
    }

    /// Games in the order of their names. `locate` finds the paths of Windows.
    pub fn apps(&self, locate: &dyn Fn(&str) -> Option<PathBuf>) -> Vec<App> {
        let entries = fs::read_dir(self.drive.join(MANIFESTS));
        let files = entries.into_iter().flatten().flatten();
        let mut apps: Vec<App> = files
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|name| name == "item"))
            .filter_map(|path| Manifest::read(&path)?.app(locate))
            .collect();
        apps.sort_by_key(|app| (app.name.to_lowercase(), app.id.clone()));
        apps.dedup_by(|one, other| one.id == other.id);
        apps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn manifest(name: &str, more: &str) -> String {
        format!(
            r#"{{"FormatVersion":0,"AppName":"{name}","DisplayName":" {name} Deluxe ",
            "InstallLocation":"C:\\Program Files\\Epic Games\\{name}","CatalogNamespace":"space",
            "LaunchExecutable":"bin\\{name}.exe","CatalogItemId":"item","InstallSize":42,
            "ExpectingDLCInstalled":{{}},"bIsIncompleteInstall":false{more}}}"#
        )
    }

    #[test]
    fn only_games_are_listed() {
        let folder = tempfile::tempdir().unwrap();
        let drive = folder.path();
        assert!(Epic::open(drive).is_none());
        write(&drive.join(LAUNCHER), "");
        let epic = Epic::open(drive).unwrap();
        assert!(epic.apps(&|_| None).is_empty());

        let game = r#","AppCategories":["public","games","applications"]"#;
        let files = [
            ("2.item", format!("\u{feff}{}", manifest("Otter", game))),
            (
                "1.item",
                manifest("Badger", game).replace("\":false", "\":true"),
            ),
            // The same game again, an extension in both manners, and the engine.
            ("3.item", manifest("Otter", game)),
            (
                "4.item",
                manifest("Map", r#","AppCategories":["games","addons"]"#),
            ),
            (
                "5.item",
                manifest("Song", &format!(r#"{game},"MainGameAppName":"Otter""#)),
            ),
            (
                "6.item",
                manifest("UE_5", r#","AppCategories":["engines"]"#),
            ),
            ("7.item", "{ damaged".to_owned()),
            ("8.txt", manifest("Text", game)),
        ];
        for (name, text) in &files {
            write(&drive.join(MANIFESTS).join(name), text);
        }
        let apps = epic.apps(&|path| Some(PathBuf::from(path.rsplit('\\').next()?)));
        let names: Vec<_> = apps.iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["Badger Deluxe", "Otter Deluxe"]);
        assert!(!apps[0].is_installed && apps[1].is_installed);
        assert_eq!(apps[1].id, "space:item:Otter");
        assert_eq!(apps[1].executable, "bin/Otter.exe");
        assert_eq!(
            apps[1].windows_folder,
            "C:\\Program Files\\Epic Games\\Otter"
        );
        assert_eq!(
            (apps[1].folder.as_path(), apps[1].bytes),
            (Path::new("Otter"), 42)
        );
        // A game whose folder was deleted.
        assert!(epic.apps(&|_| None).is_empty());
    }
}

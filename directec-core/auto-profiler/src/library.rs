// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

const MAX_DEPTH: usize = 5;
const MAX_ENTRIES: usize = 50_000;

const TOOLS: [&str; 18] = [
    "anticheat",
    "battleye",
    "beservice",
    "cleanup",
    "crash",
    "dotnet",
    "dxsetup",
    "dxwebsetup",
    "oalinst",
    "physx",
    "prereq",
    "redist",
    "report",
    "setup",
    "touchup",
    "unins",
    "updater",
    "webhelper",
];

const OF_WINDOWS: [&str; 5] = [
    "common files",
    "internet explorer",
    "windows media player",
    "windows nt",
    "installshield installation information",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Executable {
    pub path: String,
    pub bytes: u64,
    pub is_tool: bool,
}

pub fn find_executables(folder: &Path) -> io::Result<Vec<Executable>> {
    search(folder, MAX_DEPTH, &[".exe", ".msi"], |_| true)
}

pub fn find_installed(drive: &Path) -> io::Result<Vec<Executable>> {
    search(drive, MAX_DEPTH + 3, &[".exe"], |path| {
        let path = path.to_ascii_lowercase();
        let mut names = path.split('/');
        match (names.next(), names.next()) {
            (Some("windows" | "programdata"), _) => false,
            (Some("program files" | "program files (x86)"), Some(name)) => {
                !OF_WINDOWS.contains(&name)
            }
            _ => !path.ends_with("/temp"),
        }
    })
}

fn search(
    folder: &Path,
    max_depth: usize,
    endings: &[&str],
    enters: impl Fn(&str) -> bool,
) -> io::Result<Vec<Executable>> {
    let mut found = Vec::new();
    let mut entries = 0;
    let mut pending = vec![(folder.to_path_buf(), String::new(), 0)];
    while let Some((directory, prefix, depth)) = pending.pop() {
        let listing = match std::fs::read_dir(&directory) {
            Ok(listing) => listing,
            Err(error) if depth == 0 => return Err(error),
            Err(_) => continue,
        };
        for entry in listing.flatten() {
            entries += 1;
            if entries > MAX_ENTRIES {
                break;
            }
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = format!("{prefix}{name}");
            let lower = path.to_ascii_lowercase();
            if kind.is_dir() && depth < max_depth && enters(&path) {
                pending.push((entry.path(), format!("{path}/"), depth + 1));
            } else if kind.is_file() && endings.iter().any(|ending| lower.ends_with(ending)) {
                found.push(Executable {
                    bytes: entry.metadata().map_or(0, |metadata| metadata.len()),
                    is_tool: lower.ends_with(".msi")
                        || TOOLS.iter().any(|tool| lower.contains(tool)),
                    path,
                });
            }
        }
    }
    found.sort_by(|a, b| {
        let depth = |executable: &Executable| executable.path.matches('/').count();
        (a.is_tool, depth(a))
            .cmp(&(b.is_tool, depth(b)))
            .then(b.bytes.cmp(&a.bytes))
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_comes_before_its_tools() {
        let folder = tempfile::tempdir().unwrap();
        let write = |path: &str, size: usize| {
            let path = folder.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![0; size]).unwrap();
        };
        write("DevilMayCry4SpecialEdition.exe", 300);
        write("Config.EXE", 20);
        write("unins000.exe", 900);
        write("_CommonRedist/vcredist/vcredist_x86.exe", 800);
        write("Game/Binaries/Win64/Game-Win64-Shipping.exe", 5000);
        write("nativePC/data.arc", 10);
        let found = find_executables(folder.path()).unwrap();
        let paths: Vec<&str> = found.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "DevilMayCry4SpecialEdition.exe",
                "Config.EXE",
                "Game/Binaries/Win64/Game-Win64-Shipping.exe",
                "unins000.exe",
                "_CommonRedist/vcredist/vcredist_x86.exe",
            ]
        );
        assert_eq!(found[0].bytes, 300);
        assert!(found[3].is_tool && !found[2].is_tool);
        assert!(find_executables(&folder.path().join("absent")).is_err());
    }

    #[test]
    fn packages_are_installers_and_what_they_install_is_found() {
        let folder = tempfile::tempdir().unwrap();
        let write = |path: &str| {
            let path = folder.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        };
        write("Otter.MSI");
        write("notes.txt");
        let found = find_executables(folder.path()).unwrap();
        assert_eq!((found.len(), found[0].path.as_str()), (1, "Otter.MSI"));
        assert!(found[0].is_tool);

        for path in [
            "windows/notepad.exe",
            "ProgramData/Package Cache/otter.exe",
            "Program Files/Internet Explorer/iexplore.exe",
            "Program Files (x86)/Common Files/helper.exe",
            "users/steamuser/AppData/Local/Temp/otter.exe",
            "Program Files/Otter/bin/Otter.exe",
            "Program Files/Otter/unins000.exe",
            "users/steamuser/AppData/Local/Programs/Heron/heron.exe",
        ] {
            write(&format!("c/{path}"));
        }
        let found = find_installed(&folder.path().join("c")).unwrap();
        let paths: Vec<&str> = found.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "Program Files/Otter/bin/Otter.exe",
                "users/steamuser/AppData/Local/Programs/Heron/heron.exe",
                "Program Files/Otter/unins000.exe",
            ]
        );
    }
}

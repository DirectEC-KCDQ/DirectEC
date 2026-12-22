// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Finds the program to start in a folder picked by the player.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

/// Unreal Engine hides the real program four folders deep.
const MAX_DEPTH: usize = 5;
const MAX_ENTRIES: usize = 50_000;

/// Parts of the names of programs shipped with games that are not the game.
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Executable {
    /// From the folder, with `/` between names.
    pub path: String,
    pub bytes: u64,
    /// Installer, crash reporter… rather than the game.
    pub is_tool: bool,
}

/// Lists the programs of `folder`, the most likely game first.
pub fn find_executables(folder: &Path) -> io::Result<Vec<Executable>> {
    let mut found = Vec::new();
    let mut entries = 0;
    let mut pending = vec![(folder.to_path_buf(), String::new(), 0)];
    while let Some((directory, prefix, depth)) = pending.pop() {
        let listing = match std::fs::read_dir(&directory) {
            Ok(listing) => listing,
            Err(error) if depth == 0 => return Err(error),
            // One unreadable folder must not hide the others.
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
            // Links are not followed: they could lead back to a parent.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = format!("{prefix}{name}");
            if kind.is_dir() && depth < MAX_DEPTH {
                pending.push((entry.path(), format!("{path}/"), depth + 1));
            } else if kind.is_file() && name.to_ascii_lowercase().ends_with(".exe") {
                let lower = path.to_ascii_lowercase();
                found.push(Executable {
                    bytes: entry.metadata().map_or(0, |metadata| metadata.len()),
                    is_tool: TOOLS.iter().any(|tool| lower.contains(tool)),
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
}

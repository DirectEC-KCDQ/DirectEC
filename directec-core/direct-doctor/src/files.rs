// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Files of the doctor, and those of a game it sets aside.

use directec_auto_profiler::anti_cheats_in;
use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Libraries of Direct3D that a mod may have put next to a game. The game takes them before
/// those of DirectEC.
const GRAPHICS: [&str; 8] = [
    "d3d8.dll",
    "d3d9.dll",
    "d3d10.dll",
    "d3d10core.dll",
    "d3d11.dll",
    "d3d12.dll",
    "dxgi.dll",
    "opengl32.dll",
];
/// Added to the name of a file set aside: it stays in the folder of the game, where the
/// player finds it even without DirectEC.
const ASIDE: &str = ".directec-doctor";

/// Never half written, even if the phone turns off.
pub fn write(path: &Path, value: &impl Serialize) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let next = path.with_extension("new");
    let mut file = File::create(&next)?;
    file.write_all(&serde_json::to_vec(value)?)?;
    file.sync_all()?;
    drop(file);
    fs::rename(next, path)
}

/// Graphics libraries next to the program, when they can be touched.
///
/// Never in a game with an anti-cheat, nor in one that cannot be read whole: a changed file
/// could get the player banned.
pub fn own_graphics(folder: &Path, executable: &str) -> Vec<PathBuf> {
    let program = folder.join(executable.replace('\\', "/"));
    let Some(entries) = program.parent().and_then(|place| fs::read_dir(place).ok()) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            GRAPHICS.contains(&name.as_str())
        })
        .map(|entry| entry.path())
        .collect();
    if !found.is_empty() && !anti_cheats_in(folder).is_some_and(|found| found.is_empty()) {
        return Vec::new();
    }
    found.sort();
    found
}

fn aside(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(ASIDE);
    name.into()
}

/// All of them or none.
pub fn set_aside(files: &[PathBuf]) -> io::Result<()> {
    for (done, file) in files.iter().enumerate() {
        let target = aside(file);
        let result = match target.try_exists() {
            // Of another time: whose is it?
            Ok(true) => Err(io::ErrorKind::AlreadyExists.into()),
            Ok(false) => fs::rename(file, target),
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            put_back(&files[..done])?;
            return Err(error);
        }
    }
    Ok(())
}

/// A file that the game, or its store, has written again since is newer: it stays.
pub fn put_back(files: &[PathBuf]) -> io::Result<()> {
    for file in files {
        let kept = aside(file);
        if !kept.try_exists()? {
            continue;
        }
        if file.try_exists()? {
            fs::remove_file(kept)?;
        } else {
            fs::rename(kept, file)?;
        }
    }
    Ok(())
}

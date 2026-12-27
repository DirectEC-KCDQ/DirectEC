// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_auto_profiler::anti_cheats_in;
use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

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
const PROGRAMS: [&str; 10] = [
    "bin", "bin32", "bin64", "binaries", "win32", "win64", "wingdk", "x64", "x86", "x86_64",
];
const ASIDE: &str = ".directec-doctor";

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

pub fn is_partial(folder: &Path, executable: &str) -> bool {
    let is_inside = !executable.is_empty() && !executable.contains(['/', '\\']);
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    is_inside && PROGRAMS.contains(&name.to_ascii_lowercase().as_str())
}

fn aside(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(ASIDE);
    name.into()
}

pub fn set_aside(files: &[PathBuf]) -> io::Result<()> {
    for (done, file) in files.iter().enumerate() {
        let target = aside(file);
        let result = match target.try_exists() {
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

pub fn put_back(files: &[PathBuf]) -> io::Result<()> {
    for file in files {
        let kept = aside(file);
        if !kept.try_exists()? {
            continue;
        }
        let mut target = file.clone();
        let mut number = 0;
        while target.try_exists()? {
            number += 1;
            let mut name = kept.as_os_str().to_owned();
            name.push(format!(".{number}"));
            target = name.into();
        }
        fs::rename(kept, target)?;
    }
    Ok(())
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The picture a game was shipped with, or one the player put next to it.

use std::fs;
use std::path::{Path, PathBuf};

/// From the most to the least suitable. The names are those that launchers,
/// media centres and collectors use.
const NAMES: [&str; 14] = [
    "directec",
    "library_600x900",
    "cover",
    "jaquette",
    "pochette",
    "poster",
    "boxart",
    "folder",
    "front",
    "library_capsule",
    "capsule",
    "keyart",
    "header",
    "library_header",
];
const FORMATS: [&str; 5] = ["jpg", "jpeg", "png", "webp", "bmp"];
const LARGEST_PICTURE: u64 = 32 << 20;

/// Looks in the folder of the game, then in the one of its program.
pub fn find_cover(folder: &Path, executable: &str) -> Option<PathBuf> {
    let program = folder.join(executable.replace('\\', "/"));
    let mut folders = vec![folder];
    folders.extend(program.parent().filter(|parent| *parent != folder));
    folders.into_iter().find_map(cover_in)
}

fn cover_in(folder: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(folder).ok()?.flatten();
    let pictures = entries.filter_map(|entry| {
        let path = entry.path();
        let format = path.extension()?.to_str()?.to_ascii_lowercase();
        let format = FORMATS.iter().position(|known| *known == format)?;
        let stem = path.file_stem()?.to_str()?.to_ascii_lowercase();
        let name = NAMES.iter().position(|known| *known == stem)?;
        let file = entry.metadata().ok()?;
        let is_picture = file.is_file() && (1..=LARGEST_PICTURE).contains(&file.len());
        is_picture.then_some((name, format, path))
    });
    pictures.min().map(|(_, _, path)| path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_suitable_picture_is_chosen() {
        let game = tempfile::tempdir().unwrap();
        let write = |name: &str, content: &str| {
            let path = game.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, content).unwrap();
            path
        };
        let found = || find_cover(game.path(), "bin\\game.exe");
        write("screenshot.png", "x");
        write("cover.txt", "x");
        write("cover.png", "");
        fs::create_dir(game.path().join("poster.jpg")).unwrap();
        assert_eq!(found(), None);
        let near = write("bin/header.jpg", "x");
        assert_eq!(found(), Some(near));
        let header = write("header.jpg", "x");
        assert_eq!(found(), Some(header));
        let folder = write("Folder.JPG", "x");
        assert_eq!(found(), Some(folder));
        write("cover.bmp", "x");
        let cover = write("Cover.webp", "x");
        assert_eq!(found(), Some(cover));
        assert_eq!(find_cover(&game.path().join("gone"), "a.exe"), None);
    }
}

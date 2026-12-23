// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use std::fs;
use std::path::{Path, PathBuf};

const COVERS: [&str; 14] = [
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
const BACKGROUNDS: [&str; 9] = [
    "library_hero",
    "hero",
    "background",
    "wallpaper",
    "fond",
    "splash",
    "splashscreen",
    "screenselector",
    "title",
];
const FORMATS: [&str; 5] = ["jpg", "jpeg", "png", "webp", "bmp"];
const LARGEST_PICTURE: u64 = 32 << 20;

pub fn find_cover(folder: &Path, executable: &str) -> Option<PathBuf> {
    let mut folders = folders_of(folder, executable).into_iter();
    folders.find_map(|folder| picture_in(&folder, &COVERS))
}

pub fn find_background(folder: &Path, executable: &str) -> Option<PathBuf> {
    let folders = folders_of(folder, executable);
    let mut near = folders.iter();
    near.find_map(|folder| picture_in(folder, &BACKGROUNDS))
        .or_else(|| folders.iter().find_map(|folder| engine_picture(folder)))
}

fn folders_of(folder: &Path, executable: &str) -> Vec<PathBuf> {
    let program = folder.join(executable.replace('\\', "/"));
    let mut folders = vec![folder.to_path_buf()];
    let parent = program.parent().filter(|parent| *parent != folder);
    folders.extend(parent.map(Path::to_path_buf));
    folders
}

fn engine_picture(folder: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(folder).ok()?.flatten();
    let mut folders: Vec<PathBuf> = entries
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    let is_unity = |path: &Path| path.to_string_lossy().ends_with("_Data");
    folders.iter().find_map(|path| {
        picture_in(&path.join("Content/Splash"), &BACKGROUNDS).or_else(|| {
            let pictures = is_unity(path).then_some(path)?;
            picture_in(pictures, &BACKGROUNDS)
        })
    })
}

fn picture_in(folder: &Path, names: &[&str]) -> Option<PathBuf> {
    let entries = fs::read_dir(folder).ok()?.flatten();
    let pictures = entries.filter_map(|entry| {
        let path = entry.path();
        let format = path.extension()?.to_str()?.to_ascii_lowercase();
        let format = FORMATS.iter().position(|known| *known == format)?;
        let stem = path.file_stem()?.to_str()?.to_ascii_lowercase();
        let name = names.iter().position(|known| *known == stem)?;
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

    #[test]
    fn the_background_of_a_program_is_used_when_it_has_no_cover() {
        let game = tempfile::tempdir().unwrap();
        let write = |name: &str| {
            let path = game.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "x").unwrap();
            path
        };
        let found = || find_background(game.path(), "game.exe");
        write("Saves/background.png");
        assert_eq!(found(), None);
        let unity = write("game_Data/ScreenSelector.bmp");
        assert_eq!(found(), Some(unity));
        let unreal = write("Project/Content/Splash/Splash.bmp");
        assert_eq!(found(), Some(unreal));
        let background = write("Background.jpg");
        assert_eq!(found(), Some(background));
        assert_eq!(find_cover(game.path(), "game.exe"), None);
    }
}

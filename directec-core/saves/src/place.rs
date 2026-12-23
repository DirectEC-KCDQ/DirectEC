// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Where games write their saves.
//!
//! A file of a game has a name that does not depend on the phone, such as
//! `user/Documents/My Games/save.dat`: copies can be moved to another one.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Name of the player in the Windows of Proton. Other builds of Wine choose theirs.
const PLAYER: &str = "steamuser";
/// Anything larger is not a save.
pub(crate) const LARGEST_FILE: u64 = 64 << 20;
pub(crate) const LARGEST_COPY: u64 = 1 << 30;
pub(crate) const MOST_FILES: usize = 20_000;
const DEEPEST: usize = 24;

/// The folder of the game itself, of which only the saves are read.
const GAME: &str = "game";
/// How far from the program old games keep their saves.
const DEEPEST_SAVE_FOLDER: usize = 2;

/// The folders of a game.
#[derive(Debug, Clone)]
pub struct Place {
    /// Its Windows environment.
    pub prefix: PathBuf,
    /// Where it is installed, for games that write next to their program.
    pub game: Option<PathBuf>,
}

/// A file that exists now.
pub(crate) struct Found {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
    /// Milliseconds since 1970.
    pub modified: u64,
}

fn is_save_folder(name: &str) -> bool {
    let name = name.to_lowercase();
    name.starts_with("save") || matches!(name.as_str(), "userdata" | "profiles")
}

/// Written by programs, but useless on another day.
fn is_ignored_folder(name: &str) -> bool {
    const IGNORED: [&str; 14] = [
        "temp",
        "tmp",
        "log",
        "logs",
        "crashes",
        "crashdumps",
        "crashreports",
        "crash reports",
        "microsoft",
        "nvidia",
        "nvidia corporation",
        "amd",
        "cef",
        "inetcookies",
    ];
    let name = name.to_lowercase();
    name.contains("cache") || IGNORED.contains(&name.as_str())
}

fn is_ignored_file(name: &str) -> bool {
    const IGNORED: [&str; 7] = ["log", "dmp", "mdmp", "tmp", "etl", "foz", "dxvk-cache"];
    let end = name.rsplit_once('.').map(|(_, end)| end.to_lowercase());
    end.is_some_and(|end| IGNORED.contains(&end.as_str()))
}

/// Accepted by Windows and by Android, and going nowhere else.
fn is_plain(part: &str) -> bool {
    !part.is_empty()
        && part != "."
        && part != ".."
        && !part.contains(['\\', ':'])
        && !part.contains(char::is_control)
}

impl Place {
    /// Folder of the player in Windows.
    fn player(&self) -> PathBuf {
        let users = self.prefix.join("drive_c/users");
        let usual = users.join(PLAYER);
        if usual.exists() {
            return usual;
        }
        let known = fs::read_dir(users).into_iter().flatten().flatten();
        known
            .filter(|user| !user.file_name().eq_ignore_ascii_case("public"))
            .map(|user| user.path())
            .filter(|user| user.is_dir())
            .min()
            .unwrap_or(usual)
    }

    /// Name in copies, then folder in the Windows environment.
    fn folders(&self) -> [(&'static str, PathBuf); 7] {
        let player = self.player();
        let drive = self.prefix.join("drive_c");
        [
            ("user/Documents", player.join("Documents")),
            ("user/Saved Games", player.join("Saved Games")),
            ("user/Roaming", player.join("AppData/Roaming")),
            ("user/Local", player.join("AppData/Local")),
            ("user/LocalLow", player.join("AppData/LocalLow")),
            ("public/Documents", drive.join("users/Public/Documents")),
            ("programdata", drive.join("ProgramData")),
        ]
    }

    /// Where a file of a copy goes, None if DirectEC would not have copied it:
    /// copies may come from someone else.
    pub(crate) fn path_of(&self, name: &str) -> Option<PathBuf> {
        let parts: Vec<&str> = name.split('/').collect();
        let (file, folders) = parts.split_last()?;
        let is_kept = is_plain(file)
            && !is_ignored_file(file)
            && folders
                .iter()
                .all(|folder| is_plain(folder) && !is_ignored_folder(folder));
        if !is_kept {
            return None;
        }
        if let Some(inner) = name.strip_prefix("game/") {
            let mut above = folders.iter().skip(1).take(DEEPEST_SAVE_FOLDER);
            let game = self.game.as_ref()?;
            return above
                .any(|folder| is_save_folder(folder))
                .then(|| game.join(inner));
        }
        self.folders().iter().find_map(|(known, folder)| {
            let inner = name.strip_prefix(known)?.strip_prefix('/')?;
            Some(folder.join(inner))
        })
    }

    /// Creates the folder of a file, which must stay in those of the game even
    /// through links.
    pub(crate) fn prepare(&self, path: &Path) -> io::Result<()> {
        let outside = || io::Error::other(format!("outside of the game: {}", path.display()));
        let folder = path.parent().ok_or_else(outside)?;
        let roots = [Some(&self.prefix), self.game.as_ref()];
        let roots: Vec<PathBuf> = roots
            .into_iter()
            .flatten()
            .filter_map(|root| fs::canonicalize(root).ok())
            .collect();
        let is_inside = |folder: &Path| {
            fs::canonicalize(folder).is_ok_and(|real| roots.iter().any(|r| real.starts_with(r)))
        };
        // Before anything is created: the closest folder that exists.
        let existing = folder.ancestors().find(|folder| folder.exists());
        if !existing.is_some_and(is_inside) {
            return Err(outside());
        }
        fs::create_dir_all(folder)
    }

    pub(crate) fn scan(&self) -> Scan {
        let mut scan = Scan::default();
        let prefix = fs::canonicalize(&self.prefix).unwrap_or_else(|_| self.prefix.clone());
        for (name, folder) in self.folders() {
            // Windows links some of them to the home folder.
            let Ok(folder) = fs::canonicalize(folder) else {
                continue;
            };
            let is_new = !scan.roots.iter().any(|known| folder.starts_with(known));
            if folder.starts_with(&prefix) && is_new {
                scan.roots.push(folder.clone());
                scan.visit(&folder, name, 0);
            }
        }
        if let Some(game) = &self.game {
            scan.look_for_saves(game, GAME, 1);
        }
        scan.files.sort_by(|a, b| a.name.cmp(&b.name));
        scan
    }
}

#[derive(Default)]
pub(crate) struct Scan {
    pub files: Vec<Found>,
    /// Too large, or too many.
    pub skipped: u32,
    roots: Vec<PathBuf>,
    bytes: u64,
}

/// Name, path and kind of what a folder holds. Links are left out.
fn entries(folder: &Path) -> impl Iterator<Item = (String, fs::DirEntry, bool)> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.filter_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        let kind = entry.file_type().ok()?;
        (is_plain(&name) && !kind.is_symlink()).then_some((name, entry, kind.is_dir()))
    })
}

impl Scan {
    fn look_for_saves(&mut self, folder: &Path, name: &str, depth: usize) {
        for (child, entry, is_folder) in entries(folder) {
            if !is_folder || is_ignored_folder(&child) {
                continue;
            }
            let name = format!("{name}/{child}");
            if is_save_folder(&child) {
                self.visit(&entry.path(), &name, depth);
            } else if depth < DEEPEST_SAVE_FOLDER {
                self.look_for_saves(&entry.path(), &name, depth + 1);
            }
        }
    }

    fn visit(&mut self, folder: &Path, name: &str, depth: usize) {
        for (child, entry, is_folder) in entries(folder) {
            let name = format!("{name}/{child}");
            if is_folder {
                if depth < DEEPEST && !is_ignored_folder(&child) {
                    self.visit(&entry.path(), &name, depth + 1);
                }
                continue;
            }
            let Some(file) = entry.metadata().ok().filter(|_| !is_ignored_file(&child)) else {
                continue;
            };
            let bytes = file.len();
            let is_too_much = bytes > LARGEST_FILE
                || self.bytes + bytes > LARGEST_COPY
                || self.files.len() >= MOST_FILES;
            if is_too_much {
                self.skipped += 1;
                continue;
            }
            self.bytes += bytes;
            let modified = file.modified().ok().map_or(0, crate::milliseconds);
            self.files.push(Found {
                name,
                path: entry.path(),
                bytes,
                modified,
            });
        }
    }
}

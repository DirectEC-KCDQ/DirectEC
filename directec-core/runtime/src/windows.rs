// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The files of Windows, that every game shares.
//!
//! `wineboot` writes a copy of Wine in each environment, close to a gigabyte. Links to
//! the files of Wine take their place, and a program that changes one gets its own copy:
//! this is what the packages with `sharesFiles` do.

use crate::layout::replace_link;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Folder of Windows, then the one of Wine that fills it.
const SYSTEM: [(&str, &str); 2] = [
    ("system32", "aarch64-windows"),
    ("syswow64", "i386-windows"),
];
/// Where `wineboot` writes files of Wine, below `drive_c`.
const WRITTEN: [&str; 9] = [
    "windows",
    "Program Files/Common Files",
    "Program Files/Internet Explorer",
    "Program Files/Windows Media Player",
    "Program Files/Windows NT",
    "Program Files (x86)/Common Files",
    "Program Files (x86)/Internet Explorer",
    "Program Files (x86)/Windows Media Player",
    "Program Files (x86)/Windows NT",
];
/// Programs open the fonts of Windows by their path. This one of Android has every letter
/// of Asia, the first of the names being those the registry of Wine announces.
const ASIAN_FONT: &str = "/system/fonts/NotoSansCJK-Regular.ttc";
const ASIAN_NAMES: [&str; 8] = [
    "malgun.ttf",
    "msgothic.ttc",
    "msyh.ttf",
    "simsun.ttc",
    "gulim.ttc",
    "meiryo.ttc",
    "msjh.ttc",
    "msyh.ttc",
];

fn is_absent(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
}

/// Calls `action` for every file and every link below `folder`, if it exists.
fn visit(
    folder: &Path,
    action: &mut dyn FnMut(&Path, fs::FileType) -> io::Result<()>,
) -> io::Result<()> {
    let entries = match fs::read_dir(folder) {
        Err(error) if is_absent(&error) => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            visit(&entry.path(), action)?;
        } else {
            action(&entry.path(), kind)?;
        }
    }
    Ok(())
}

/// Puts a link, unless the game or a component has a file there.
fn share(original: &Path, path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(error) if is_absent(&error) => replace_link(original, path),
        found => found.map(drop),
    }
}

/// The drive `C:` of an environment, and the package of Wine it uses.
pub(crate) struct Windows<'a> {
    pub drive: PathBuf,
    pub wine: &'a Path,
    /// Whether this Wine protects its files.
    pub is_shared: bool,
}

impl Windows<'_> {
    /// Puts what `wineboot` would copy in the folders of the system, which is nearly
    /// everything. It leaves what is already there.
    pub fn before_boot(&self) -> io::Result<()> {
        // A Wine that does not protect them would write through these links.
        self.forget_other_packages()?;
        if !self.is_shared {
            return Ok(());
        }
        let Some(placed) = self.placed_by_name()? else {
            return Ok(());
        };
        for (folder, origin) in SYSTEM {
            let folder = self.drive.join("windows").join(folder);
            fs::create_dir_all(&folder)?;
            for (name, original) in self.originals(&format!("lib/wine/{origin}"))? {
                let kind = name.rsplit_once('.').map(|(_, kind)| format!("*.{kind}"));
                if !placed.contains(&name) && !kind.is_some_and(|kind| placed.contains(&kind)) {
                    share(&original, &folder.join(name))?;
                }
            }
        }
        Ok(())
    }

    /// Replaces by links what `wineboot` copied anyway, and adds the fonts.
    pub fn after_boot(&self) -> io::Result<()> {
        if !self.is_shared {
            return Ok(());
        }
        let mut originals: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for folder in [
            "lib/wine/aarch64-windows",
            "lib/wine/i386-windows",
            "share/wine/nls",
            "share/wine/winmd",
        ] {
            for (name, original) in self.originals(folder)? {
                // Installed without its suffix, in a folder of its own.
                let name = name.replace("_v6.dll", ".dll");
                originals.entry(name).or_default().push(original);
            }
        }
        for folder in WRITTEN {
            visit(&self.drive.join(folder), &mut |path, kind| {
                let name = path.file_name().and_then(|name| name.to_str());
                let known = name.and_then(|name| originals.get(name));
                let (true, Some(known)) = (kind.is_file(), known) else {
                    return Ok(());
                };
                let size = fs::metadata(path)?.len();
                for original in known {
                    if fs::metadata(original)?.len() == size
                        && fs::read(original)? == fs::read(path)?
                    {
                        return replace_link(original, path);
                    }
                }
                Ok(())
            })?;
        }
        self.link_fonts()
    }

    /// Puts the file of Wine back at `path`, below the drive, once a component no longer
    /// has one there: programs do not start without it.
    pub fn restore(&self, path: &Path) -> io::Result<()> {
        for (folder, origin) in SYSTEM {
            let Ok(name) = path.strip_prefix(Path::new("windows").join(folder)) else {
                continue;
            };
            let original = self.wine.join("lib/wine").join(origin).join(name);
            if original.exists() {
                let path = self.drive.join(path);
                return match self.is_shared {
                    true => share(&original, &path),
                    false => fs::copy(&original, &path).map(drop),
                };
            }
        }
        Ok(())
    }

    fn link_fonts(&self) -> io::Result<()> {
        let fonts = self.drive.join("windows/Fonts");
        fs::create_dir_all(&fonts)?;
        for (name, original) in self.originals("share/wine/fonts")? {
            share(&original, &fonts.join(name))?;
        }
        if Path::new(ASIAN_FONT).exists() {
            for name in ASIAN_NAMES {
                share(Path::new(ASIAN_FONT), &fonts.join(name))?;
            }
        }
        Ok(())
    }

    /// Name in Windows and path of the files of a folder of the package.
    fn originals(&self, folder: &str) -> io::Result<Vec<(String, PathBuf)>> {
        let mut found = Vec::new();
        visit(&self.wine.join(folder), &mut |path, _| {
            let name = path.file_name().and_then(|name| name.to_str());
            // Wine only installs a part of those made for Windows 3.
            if let Some(name) = name.filter(|name| !name.ends_with("16")) {
                found.push((name.to_owned(), path.to_owned()));
            }
            Ok(())
        })?;
        Ok(found)
    }

    /// The links to the package used before would lead nowhere once it is removed.
    fn forget_other_packages(&self) -> io::Result<()> {
        let Some(packages) = self.wine.parent() else {
            return Ok(());
        };
        for folder in WRITTEN {
            visit(&self.drive.join(folder), &mut |path, kind| {
                let target = if kind.is_symlink() {
                    fs::read_link(path)?
                } else {
                    PathBuf::new()
                };
                if target.starts_with(packages) && !target.starts_with(self.wine) {
                    fs::remove_file(path)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// Names, and patterns such as `*.sys`, that the setup file of Wine gives a place of
    /// their own. `None` if the package has no such file.
    fn placed_by_name(&self) -> io::Result<Option<HashSet<String>>> {
        let text = match fs::read(self.wine.join("share/wine/wine.inf")) {
            Err(error) if is_absent(&error) => return Ok(None),
            text => text?,
        };
        let mut names = HashSet::new();
        let mut is_list = false;
        for line in String::from_utf8_lossy(&text).lines() {
            if line.starts_with('[') {
                is_list = line.starts_with("[FakeDlls");
            } else if is_list && !line.starts_with(';') {
                names.extend(
                    line.split(',')
                        .skip(2)
                        .map(|name| name.trim().to_ascii_lowercase()),
                );
            }
        }
        Ok(Some(names))
    }
}

/// Copies a Windows environment that will live in `home`: its links between its own
/// folders must not lead back to the first one.
pub(crate) fn copy(
    from: &Path,
    to: &Path,
    home: &Path,
    is_wanted: &dyn Fn(&Path) -> bool,
) -> io::Result<()> {
    // The storage of an application has two names.
    let names = [from.to_owned(), fs::canonicalize(from)?];
    copy_folder(
        from,
        to,
        Path::new(""),
        &|target: &Path| {
            let inside = names.iter().find_map(|name| target.strip_prefix(name).ok());
            inside.map_or_else(|| target.to_owned(), |inside| home.join(inside))
        },
        is_wanted,
    )
}

fn copy_folder(
    from: &Path,
    to: &Path,
    folder: &Path,
    moved: &dyn Fn(&Path) -> PathBuf,
    is_wanted: &dyn Fn(&Path) -> bool,
) -> io::Result<()> {
    fs::create_dir_all(to.join(folder))?;
    for entry in fs::read_dir(from.join(folder))? {
        let entry = entry?;
        let path = folder.join(entry.file_name());
        let kind = entry.file_type()?;
        if !is_wanted(&path) {
            continue;
        }
        if kind.is_dir() {
            copy_folder(from, to, &path, moved, is_wanted)?;
        } else if kind.is_symlink() {
            replace_link(&moved(&fs::read_link(entry.path())?), &to.join(&path))?;
        } else {
            fs::copy(entry.path(), to.join(&path))?;
        }
    }
    Ok(())
}

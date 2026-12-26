// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::layout::replace_link;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const SYSTEM: [(&str, &str); 2] = [
    ("system32", "aarch64-windows"),
    ("syswow64", "i386-windows"),
];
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

fn share(original: &Path, path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(error) if is_absent(&error) => replace_link(original, path),
        found => found.map(drop),
    }
}

pub(crate) struct Windows<'a> {
    pub drive: PathBuf,
    pub wine: &'a Path,
    pub is_shared: bool,
}

impl Windows<'_> {
    pub fn before_boot(&self) -> io::Result<()> {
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

    fn originals(&self, folder: &str) -> io::Result<Vec<(String, PathBuf)>> {
        let mut found = Vec::new();
        visit(&self.wine.join(folder), &mut |path, _| {
            let name = path.file_name().and_then(|name| name.to_str());
            if let Some(name) = name.filter(|name| !name.ends_with("16")) {
                found.push((name.to_owned(), path.to_owned()));
            }
            Ok(())
        })?;
        Ok(found)
    }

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

pub(crate) struct Laying<'a> {
    pub from: &'a Path,
    pub to: &'a Path,
    pub home: &'a Path,
    pub is_shared: bool,
    pub is_wanted: &'a dyn Fn(&Path) -> bool,
}

impl Laying<'_> {
    pub fn lay(&self) -> io::Result<()> {
        let names = [self.from.to_owned(), fs::canonicalize(self.from)?];
        self.lay_folder(Path::new(""), &names)
    }

    fn lay_folder(&self, folder: &Path, names: &[PathBuf]) -> io::Result<()> {
        fs::create_dir_all(self.to.join(folder))?;
        for entry in fs::read_dir(self.from.join(folder))? {
            let entry = entry?;
            let path = folder.join(entry.file_name());
            let kind = entry.file_type()?;
            if !(self.is_wanted)(&path) {
                continue;
            }
            let place = self.to.join(&path);
            if kind.is_dir() {
                self.lay_folder(&path, names)?;
            } else if fs::symlink_metadata(&place).is_ok() {
                continue;
            } else if kind.is_symlink() {
                let target = fs::read_link(entry.path())?;
                let inside = names.iter().find_map(|name| target.strip_prefix(name).ok());
                let moved = inside.map(|inside| self.home.join(inside));
                replace_link(&moved.unwrap_or(target), &place)?;
            } else if self.is_shared && is_of_windows(&path) {
                replace_link(&entry.path(), &place)?;
            } else {
                fs::copy(entry.path(), &place)?;
                protect(&place, false)?;
            }
        }
        Ok(())
    }
}

fn is_of_windows(path: &Path) -> bool {
    let own = ["users", "ProgramData"];
    path.strip_prefix("drive_c")
        .is_ok_and(|path| !own.iter().any(|folder| path.starts_with(folder)))
}

#[cfg(unix)]
fn protect(path: &Path, is_sealed: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = match (fs::metadata(path)?.is_dir(), is_sealed) {
        (true, true) => 0o555,
        (true, false) => 0o755,
        (false, true) => 0o444,
        (false, false) => 0o644,
    };
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn protect(_: &Path, _: bool) -> io::Result<()> {
    Ok(())
}

pub(crate) fn seal(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            seal(&entry.path())?;
        } else if kind.is_file() {
            protect(&entry.path(), true)?;
        }
    }
    protect(folder, true)
}

pub(crate) fn remove(folder: &Path) -> io::Result<()> {
    fn open(folder: &Path) -> io::Result<()> {
        protect(folder, false)?;
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                open(&entry.path())?;
            }
        }
        Ok(())
    }
    if !folder.exists() {
        return Ok(());
    }
    open(folder)?;
    fs::remove_dir_all(folder)
}

fn is_of_wine(path: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let mut word = [0; 5];
    let mut read = || {
        let mut file = fs::File::open(path)?;
        file.seek(SeekFrom::Start(0x40))?;
        file.read_exact(&mut word)
    };
    read().is_ok() && word == *b"Wine "
}

pub(crate) fn leave(
    drive: &Path,
    former: Option<&Path>,
    shared: &[&Path],
    is_kept: &dyn Fn(&Path) -> bool,
) -> io::Result<()> {
    visit(drive, &mut |path, kind| {
        let inside = path.strip_prefix(drive).unwrap_or(path);
        if is_kept(inside) {
            return Ok(());
        }
        let is_left = if kind.is_symlink() {
            let target = fs::read_link(path)?;
            shared.iter().any(|folder| target.starts_with(folder))
        } else {
            let original = former.map(|former| former.join("drive_c").join(inside));
            original.is_some_and(|original| is_same(&original, path))
                || (inside.starts_with("windows") && is_of_wine(path))
        };
        if is_left {
            fs::remove_file(path)?;
        }
        Ok(())
    })
}

fn is_same(one: &Path, other: &Path) -> bool {
    let size = |path: &Path| fs::metadata(path).ok().map(|found| found.len());
    size(one).is_some()
        && size(one) == size(other)
        && matches!((fs::read(one), fs::read(other)), (Ok(one), Ok(other)) if one == other)
}

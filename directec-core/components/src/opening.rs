// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::archive::{extract, Limits};
use crate::{authors, modules, Error, InstallRequest, Kind, PackageInfo, Progress, Result};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const BARE_DRIVER: &str = "vulkan.so";
const LAYERS: usize = 6;
const STEP: u64 = 4 << 20;

pub(crate) struct Opened {
    pub folder: PathBuf,
    pub info: PackageInfo,
    pub bytes: u64,
}

#[derive(PartialEq, Eq)]
enum Format {
    Library,
    Program,
    Archive,
    Other,
}

impl Format {
    fn of(path: &Path) -> Result<Self> {
        let mut start = Vec::new();
        fs::File::open(path)?.take(4).read_to_end(&mut start)?;
        Ok(match start.as_slice() {
            b"\x7fELF" => Self::Library,
            [b'M', b'Z', ..] | b"MSCF" => Self::Program,
            b"PK\x03\x04" | [0x28, 0xB5, 0x2F, 0xFD] | b"\xFD7zX" | b"7z\xBC\xAF" => Self::Archive,
            [0x1F, 0x8B, ..] => Self::Archive,
            _ => Self::Other,
        })
    }
}

pub(crate) fn open(
    request: &InstallRequest<'_>,
    sha256: &str,
    work: &Path,
    mut limits: Limits,
    progress: &mut dyn FnMut(Progress) -> bool,
) -> Result<Opened> {
    let mut file = request.archive.to_path_buf();
    let mut name = request.name.map_or_else(String::new, stem);
    let mut folder = None;
    let mut bytes = 0;
    for layer in 0..LAYERS {
        let folder_now = match folder.take() {
            Some(folder) => folder,
            None => {
                let target = work.join(layer.to_string());
                fs::create_dir(&target)?;
                let known = unpack(&file, &target, &name, sha256, limits, &mut bytes, progress)?;
                limits.max_unpacked = limits.max_unpacked.saturating_sub(bytes);
                if let Some(info) = known {
                    let folder = target;
                    return Ok(Opened {
                        folder,
                        info,
                        bytes,
                    });
                }
                target
            }
        };
        if let Some(info) = read_metadata(&folder_now, request.kind_hint, &name)? {
            let folder = folder_now;
            return Ok(Opened {
                folder,
                info,
                bytes,
            });
        }
        if matches!(request.kind_hint, None | Some(Kind::WindowsModules)) {
            let chosen = work.join("modules");
            fs::create_dir_all(&chosen)?;
            if let Some(info) = modules::gather(&folder_now, &chosen)? {
                let bytes = kept(&chosen, &info)?;
                return Ok(Opened {
                    folder: chosen,
                    info,
                    bytes,
                });
            }
        }
        let Some(inside) = only_content(&folder_now)? else {
            break;
        };
        let inner = stem(&inside.file_name().unwrap_or_default().to_string_lossy());
        if name.is_empty() || inner.contains(|c: char| c.is_ascii_digit()) {
            name = inner;
        }
        if inside.is_dir() {
            folder = Some(inside);
        } else {
            file = inside;
        }
    }
    Err(Error::BadMetadata(
        "neither metadata nor a layout known to DirectEC".into(),
    ))
}

fn kept(folder: &Path, info: &PackageInfo) -> Result<u64> {
    info.files.iter().try_fold(0, |sum, file| {
        Ok(sum + fs::metadata(folder.join(&file.source))?.len())
    })
}

fn unpack(
    file: &Path,
    target: &Path,
    name: &str,
    sha256: &str,
    limits: Limits,
    bytes: &mut u64,
    progress: &mut dyn FnMut(Progress) -> bool,
) -> Result<Option<PackageInfo>> {
    let mut reported = 0;
    let mut on_bytes = |total| {
        *bytes = total;
        if total - reported < STEP {
            return true;
        }
        reported = total;
        progress(Progress::Unpacking { bytes: total })
    };
    match Format::of(file)? {
        Format::Library => {
            let driver = target.join(BARE_DRIVER);
            *bytes = fs::copy(file, &driver)?;
            bare_driver(&driver, name, sha256).map(Some)
        }
        Format::Program => {
            let info = modules::unpack(file, target, limits, &mut on_bytes)?;
            *bytes = kept(target, &info)?;
            Ok(Some(info))
        }
        Format::Archive | Format::Other => {
            extract(file, target, limits, &mut on_bytes)?;
            Ok(None)
        }
    }
}

fn stem(name: &str) -> String {
    const ENDINGS: [&str; 12] = [
        ".zip", ".wcp", ".7z", ".so", ".exe", ".tzst", ".txz", ".tgz", ".zst", ".xz", ".gz", ".tar",
    ];
    let mut name = name;
    while let Some(shorter) = ENDINGS.iter().find_map(|ending| {
        let at = name.len().checked_sub(ending.len())?;
        let is_there = name.is_char_boundary(at) && name[at..].eq_ignore_ascii_case(ending);
        is_there.then(|| &name[..at])
    }) {
        name = shorter;
    }
    name.to_owned()
}

fn only_content(folder: &Path) -> Result<Option<PathBuf>> {
    let mut found = None;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        if name.starts_with('.') || name == "__MACOSX" {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type()?;
        let is_content = if kind.is_dir() {
            true
        } else if kind.is_file() {
            match Format::of(&path)? {
                Format::Library | Format::Archive => true,
                Format::Program => name.to_ascii_lowercase().ends_with(".exe"),
                Format::Other => false,
            }
        } else {
            false
        };
        if is_content && found.replace(path).is_some() {
            return Ok(None);
        }
    }
    Ok(found)
}

fn bare_driver(library: &Path, name: &str, sha256: &str) -> Result<PackageInfo> {
    const HEADER: [u8; 6] = *b"\x7fELF\x02\x01";
    const AARCH64: [u8; 2] = 183u16.to_le_bytes();
    let bytes = fs::read(library)?;
    let is_arm64 = bytes.starts_with(&HEADER) && bytes.get(18..20) == Some(&AARCH64[..]);
    let has = |name: &[u8]| bytes.windows(name.len()).any(|part| part == name);
    if !is_arm64 || !has(b"\0HMI\0") || !has(b"vulkan") {
        return Err(Error::UnsupportedKind("shared library".into()));
    }
    Ok(PackageInfo {
        kind: Kind::GpuDriver,
        version: if name.is_empty() {
            format!("driver-{}", &sha256[..8])
        } else {
            name.to_owned()
        },
        description: String::new(),
        files: Vec::new(),
        wine: None,
        library: Some(BARE_DRIVER.into()),
        min_api: None,
    })
}

fn read_metadata(folder: &Path, hint: Option<Kind>, name: &str) -> Result<Option<PackageInfo>> {
    let read = |name: &str| -> Result<Option<String>> {
        match fs::read(folder.join(name)) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    };
    if let Some(json) = read("profile.json")? {
        return PackageInfo::from_wcp_profile(&json).map(Some);
    }
    if let Some(json) = read("meta.json")? {
        return PackageInfo::from_driver_meta(&json).map(Some);
    }
    if hint == Some(Kind::RuntimeLibs) {
        return Ok(Some(PackageInfo {
            kind: Kind::RuntimeLibs,
            version: "runtime-libs".into(),
            description: String::new(),
            files: Vec::new(),
            wine: None,
            library: None,
            min_api: None,
        }));
    }
    authors::read(folder, name)
}

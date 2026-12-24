// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::profile::{FileMapping, Target};
use crate::{Kind, PackageInfo, Result};
use std::fs;
use std::path::Path;

const FOLDERS: [(&str, Target); 5] = [
    ("x64", Target::System32),
    ("system32", Target::System32),
    ("x32", Target::Syswow64),
    ("x86", Target::Syswow64),
    ("syswow64", Target::Syswow64),
];

const SIGNATURES: [(&str, Kind); 3] = [
    ("d3d12.dll", Kind::Vkd3d),
    ("d3d11.dll", Kind::Dxvk),
    ("ddraw.dll", Kind::D7vk),
];

const TRANSLATORS: [(&str, Kind); 4] = [
    ("libarm64ecfex.dll", Kind::Fex),
    ("libwow64fex.dll", Kind::Fex),
    ("wowbox64.dll", Kind::Wowbox64),
    ("box64ec.dll", Kind::Box64ec),
];

const MONO: [&str; 2] = ["bin/libmono-2.0-x86_64.dll", "support/winemono-support.msi"];

const OPTISCALER: [&str; 3] = [
    "OptiScaler.dll",
    "amd_fidelityfx_dx12.dll",
    "amd_fidelityfx_upscaler_dx12.dll",
];

fn names(folder: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder)? {
        names.extend(entry?.file_name().into_string());
    }
    names.sort();
    Ok(names)
}

pub(crate) fn read(directory: &Path, name: &str) -> Result<Option<PackageInfo>> {
    let info = |kind, files, library: Option<&str>| PackageInfo {
        kind,
        version: name.to_owned(),
        description: String::new(),
        files,
        wine: None,
        library: library.map(str::to_owned),
        min_api: None,
    };
    let has_all = |files: &[&str]| files.iter().all(|file| directory.join(file).is_file());
    if has_all(&OPTISCALER) {
        return Ok(Some(info(Kind::Upscaler, Vec::new(), Some(OPTISCALER[0]))));
    }
    if has_all(&MONO) {
        return Ok(Some(info(Kind::Mono, Vec::new(), Some(MONO[0]))));
    }
    let mut files = Vec::new();
    let mut add = |folder: &str, target, is_wanted: &dyn Fn(&str) -> bool| -> Result<()> {
        let path = directory.join(folder);
        if !path.is_dir() {
            return Ok(());
        }
        for found in names(&path)? {
            let name = found.to_ascii_lowercase();
            if name.ends_with(".dll") && is_wanted(&name) {
                let source = format!("{folder}/{found}");
                files.push(FileMapping {
                    source: source.trim_start_matches('/').to_owned(),
                    target,
                    name,
                });
            }
        }
        Ok(())
    };
    for (folder, target) in FOLDERS {
        add(folder, target, &|_| true)?;
    }
    add("", Target::System32, &|name| {
        TRANSLATORS.iter().any(|(one, _)| *one == name)
    })?;
    let has = |library: &str| files.iter().any(|file| file.name == library);
    let mut known = SIGNATURES.into_iter().chain(TRANSLATORS);
    let kind = known
        .find(|(library, _)| has(library))
        .map(|(_, kind)| kind);
    Ok(kind.map(|kind| info(kind, files, None)))
}

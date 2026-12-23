// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Archives as the authors of DXVK, VKD3D-Proton and D7VK publish them: a folder named
//! after the version, with one folder of DLLs for each architecture and no metadata. The
//! one of Wine Mono is a folder named after the version too. OptiScaler comes as files.

use crate::profile::{FileMapping, Target};
use crate::{Kind, PackageInfo, Result};
use std::fs;
use std::path::Path;

const ARCHITECTURES: [(&str, Target); 3] = [
    ("x64", Target::System32),
    ("x32", Target::Syswow64),
    ("x86", Target::Syswow64),
];

/// The DLL that tells what an archive is.
const SIGNATURES: [(&str, Kind); 3] = [
    ("d3d12.dll", Kind::Vkd3d),
    ("d3d11.dll", Kind::Dxvk),
    ("ddraw.dll", Kind::D7vk),
];

/// What Wine loads from Mono, and what it installs in each environment.
const MONO: [&str; 2] = ["bin/libmono-2.0-x86_64.dll", "support/winemono-support.msi"];

/// OptiScaler, and the FSR of AMD it comes with.
const OPTISCALER: [&str; 3] = [
    "OptiScaler.dll",
    "amd_fidelityfx_dx12.dll",
    "amd_fidelityfx_upscaler_dx12.dll",
];

/// Names in a folder, in a stable order. Those that are not Unicode are none of ours.
fn names(folder: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder)? {
        names.extend(entry?.file_name().into_string());
    }
    names.sort();
    Ok(names)
}

/// `None` if the archive does not look like one of these.
pub(crate) fn read(directory: &Path) -> Result<Option<PackageInfo>> {
    if OPTISCALER.iter().all(|f| directory.join(f).is_file()) {
        return Ok(Some(PackageInfo {
            kind: Kind::Upscaler,
            version: "optiscaler".into(),
            description: String::new(),
            files: Vec::new(),
            wine: None,
            library: Some(OPTISCALER[0].into()),
            min_api: None,
        }));
    }
    let top = names(directory)?;
    let [version] = top.as_slice() else {
        return Ok(None);
    };
    let has = |file: &&str| directory.join(version).join(file).is_file();
    if MONO.iter().all(has) {
        return Ok(Some(PackageInfo {
            kind: Kind::Mono,
            version: version.clone(),
            description: String::new(),
            files: Vec::new(),
            wine: None,
            library: Some(format!("{version}/{}", MONO[0])),
            min_api: None,
        }));
    }
    let mut files = Vec::new();
    for (folder, target) in ARCHITECTURES {
        let path = directory.join(version).join(folder);
        if !path.is_dir() {
            continue;
        }
        let libraries = names(&path)?.into_iter().filter(|n| n.ends_with(".dll"));
        files.extend(libraries.map(|name| FileMapping {
            source: format!("{version}/{folder}/{name}"),
            target,
            name,
        }));
    }
    let has = |library: &str| files.iter().any(|file| file.name == library);
    let known = SIGNATURES.into_iter().find(|(library, _)| has(library));
    Ok(known.map(|(_, kind)| PackageInfo {
        kind,
        version: version.clone(),
        description: String::new(),
        files,
        wine: None,
        library: None,
        min_api: None,
    }))
}

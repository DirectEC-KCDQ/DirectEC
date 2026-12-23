// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Libraries of Microsoft that some games expect, taken out of its own installers.
//!
//! The installers are downloaded from Microsoft by the phone and never run: their files
//! are the same for every game, and take effect without waiting.

use crate::archive::Limits;
use crate::cabinet::{walk, Budget};
use crate::{Error, FileMapping, Kind, PackageInfo, Result, Target};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::OnceLock;

/// Something a game may need, as it is shown to the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub id: String,
    pub name: String,
    /// When it helps, in French.
    pub note: String,
    /// Entries of the catalogue its files come from.
    pub packages: Vec<String>,
    /// Beginnings of the redistributables of a game report.
    pub detect: Vec<String>,
    pub files: Vec<String>,
}

impl Module {
    /// Whether a file of a package is one of this module.
    pub fn holds(&self, file: &FileMapping) -> bool {
        let name = file.library();
        if file.target == Target::WinSxs && name.ends_with(MANIFEST) {
            let assemblies = self
                .files
                .iter()
                .filter_map(|library| Assembly::of(library));
            return assemblies.map(|a| a.name()).any(|own| name.contains(&own));
        }
        self.files.iter().any(|library| library == name)
    }
}

impl FileMapping {
    /// Its name, without the folder it may be in.
    pub fn library(&self) -> &str {
        self.name
            .rsplit_once('/')
            .map_or(&self.name, |(_, name)| name)
    }
}

const MANIFEST: &str = ".manifest";

/// Where the libraries of Visual C++ 2005 and 2008 live. They show the error R6034 instead
/// of starting when Windows found them anywhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Assembly {
    /// As `80`.
    compiler: &'static str,
    version: &'static str,
    part: &'static str,
}

impl Assembly {
    fn of(library: &str) -> Option<Self> {
        let stem = library.strip_suffix(".dll")?;
        [("80", "8.0.50727.6195"), ("90", "9.0.30729.6161")]
            .into_iter()
            .find_map(|(compiler, version)| {
                let (family, rest) = stem.split_once(compiler)?;
                let part = match (family, rest) {
                    ("atl", "") => "atl",
                    ("mfc", "" | "u") => "mfc",
                    // The texts of each language.
                    ("mfc", _) => "mfcloc",
                    _ => return None,
                };
                Some(Self {
                    compiler,
                    version,
                    part,
                })
            })
    }

    fn name(self) -> String {
        format!("microsoft.vc{}.{}_", self.compiler, self.part)
    }

    /// Its folder, by the rules of Windows. The last word tells who made it.
    fn folder(self, arch: &str) -> String {
        format!(
            "{arch}_{}{TOKEN}_{}_none_directec",
            self.name(),
            self.version
        )
    }

    fn manifest(self, arch: &str, libraries: &[String]) -> String {
        let name = format!("Microsoft.VC{}.{}", self.compiler, self.part.to_uppercase());
        let files: String = (libraries.iter())
            .map(|library| format!("  <file name=\"{library}\"/>\n"))
            .collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <assembly xmlns=\"urn:schemas-microsoft-com:asm.v1\" manifestVersion=\"1.0\">\n  \
             <assemblyIdentity type=\"win32\" name=\"{name}\" version=\"{}\" \
             processorArchitecture=\"{arch}\" publicKeyToken=\"{TOKEN}\"/>\n{files}</assembly>\n",
            self.version
        )
    }
}

/// Names Microsoft in the assemblies of Visual C++.
const TOKEN: &str = "1fc8b3b9a1e18e3b";

#[derive(Deserialize)]
struct Manifest {
    schema: u32,
    modules: Vec<Module>,
}

pub fn modules() -> &'static [Module] {
    static MODULES: OnceLock<Vec<Module>> = OnceLock::new();
    MODULES.get_or_init(|| {
        let text = include_str!("../../../third_party/manifests/windows-modules.json");
        // A test reads it: an application cannot be built with a wrong one.
        serde_json::from_str::<Manifest>(text)
            .ok()
            .filter(|manifest| manifest.schema == 1)
            .map(|manifest| manifest.modules)
            .unwrap_or_default()
    })
}

/// The library an entry of an installer becomes. Installers write `F_CENTRAL_mfc100_x86`,
/// `mfc140.dll_amd64` or `mfc90.dll.30729.6161.Microsoft_VC90_MFC_x86.QFE`.
fn library_name(entry: &str) -> Option<String> {
    let entry = entry.to_ascii_lowercase();
    let name = entry.rsplit(['\\', '/']).next()?;
    if let Some(central) = name.strip_prefix("f_central_") {
        let (stem, arch) = central.rsplit_once('_')?;
        return matches!(arch, "x86" | "x64").then(|| format!("{stem}.dll"));
    }
    let (stem, rest) = name.split_once(".dll")?;
    // Wine has its own for the programs of the phone.
    (rest != "_arm64").then(|| format!("{stem}.dll"))
}

/// Where Windows keeps a library, and when it was made. `None` if this is not one.
fn placed(file: &[u8]) -> Option<(Target, u32)> {
    let word = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
    if !file.starts_with(b"MZ") {
        return None;
    }
    let header = usize::try_from(word(0x3C)?).ok()?;
    if word(header)? != u32::from_le_bytes(*b"PE\0\0") {
        return None;
    }
    let made = word(header.checked_add(8)?)?;
    match word(header + 4)? & 0xFFFF {
        0x014C => Some((Target::Syswow64, made)),
        0x8664 => Some((Target::System32, made)),
        _ => None,
    }
}

/// Takes the known libraries of `installer` out to `destination`.
pub fn unpack(
    installer: &Path,
    destination: &Path,
    limits: Limits,
    on_bytes: &mut dyn FnMut(u64) -> bool,
) -> Result<PackageInfo> {
    let known: BTreeSet<&str> = (modules().iter())
        .flat_map(|module| module.files.iter().map(String::as_str))
        .collect();
    let mut found: BTreeMap<(&str, String), u32> = BTreeMap::new();
    let mut budget = Budget {
        left: limits.max_unpacked,
        read: 0,
        on_bytes,
    };
    walk(&fs::read(installer)?, &mut budget, &mut |entry, file| {
        let library = library_name(entry).filter(|name| known.contains(name.as_str()));
        let Some((name, (target, made))) = library.zip(placed(file)) else {
            return Ok(ControlFlow::Continue(()));
        };
        let folder = match target {
            Target::System32 => "system32",
            _ => "syswow64",
        };
        // The same name comes in several versions: the last one replaces the others.
        let key = (folder, name);
        if found.get(&key).is_none_or(|other| *other < made) {
            fs::create_dir_all(destination.join(folder))?;
            fs::write(destination.join(folder).join(&key.1), file)?;
            found.insert(key, made);
        }
        Ok(ControlFlow::Break(()))
    })?;
    if found.is_empty() {
        return Err(Error::UnsupportedKind("program".into()));
    }
    let is_held = |module: &&Module| found.keys().any(|(_, name)| module.files.contains(name));
    let held: Vec<_> = modules().iter().filter(is_held).collect();
    let names: Vec<_> = held.iter().map(|module| module.name.as_str()).collect();
    // The name of the catalogue: installers for 32 and 64 bits are told apart, and the
    // player may bring one.
    let suffix = match found.keys().next() {
        Some((folder, _)) if *folder == "system32" => "-x64",
        _ => "-x86",
    };
    let packages: Vec<_> = held.iter().flat_map(|module| &module.packages).collect();
    let package = (packages.iter())
        .find(|package| package.ends_with(suffix))
        .or(packages.first());
    let mut files = Vec::new();
    let mut assemblies: BTreeMap<(&str, Assembly), Vec<String>> = BTreeMap::new();
    for (folder, name) in found.keys() {
        let (target, arch) = match *folder {
            "system32" => (Target::System32, "amd64"),
            _ => (Target::Syswow64, "x86"),
        };
        let source = format!("{folder}/{name}");
        let assembly = Assembly::of(name);
        files.push(match assembly {
            Some(assembly) => FileMapping {
                source,
                target: Target::WinSxs,
                name: format!("{}/{name}", assembly.folder(arch)),
            },
            None => FileMapping {
                source,
                target,
                name: name.clone(),
            },
        });
        if let Some(assembly) = assembly {
            let libraries = assemblies.entry((arch, assembly)).or_default();
            libraries.push(name.clone());
        }
    }
    for ((arch, assembly), libraries) in assemblies {
        let source = assembly.folder(arch) + MANIFEST;
        fs::write(
            destination.join(&source),
            assembly.manifest(arch, &libraries),
        )?;
        files.push(FileMapping {
            name: format!("manifests/{source}"),
            source,
            target: Target::WinSxs,
        });
    }
    Ok(PackageInfo {
        kind: Kind::WindowsModules,
        version: package.map_or_else(|| names.join(" "), ToString::to_string),
        description: names.join(", "),
        files,
        wine: None,
        library: None,
        min_api: None,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::cabinet::tests::cabinet;

    /// The least that looks like a library.
    pub fn library(machine: u16, made: u32, content: &str) -> Vec<u8> {
        let mut file = vec![0; 0x40];
        file[..2].copy_from_slice(b"MZ");
        file[0x3C] = 0x40;
        file.extend(b"PE\0\0");
        file.extend(machine.to_le_bytes());
        file.extend([1, 0]);
        file.extend(made.to_le_bytes());
        file.extend(content.bytes());
        file
    }

    #[test]
    fn the_shipped_manifest_is_valid() {
        let modules = modules();
        assert!(modules.len() >= 13);
        let ids: BTreeSet<_> = modules.iter().map(|m| &m.id).collect();
        assert_eq!(ids.len(), modules.len());
        let mut files = BTreeSet::new();
        for module in modules {
            assert!(!module.packages.is_empty() && !module.detect.is_empty());
            for file in &module.files {
                assert!(files.insert(file), "{file} is in two modules");
                assert_eq!(library_name(file).as_ref(), Some(file));
                // The controllers of the phone go through that of Wine.
                assert!(!file.starts_with("xinput"));
            }
        }
    }

    #[test]
    fn names_of_all_installers_are_understood() {
        for (entry, name) in [
            ("F_CENTRAL_mfc100u_x64", Some("mfc100u.dll")),
            ("msvcp140_1.dll_amd64", Some("msvcp140_1.dll")),
            ("vcruntime140_1.dll_arm64", None),
            ("ATL80.dll.8.0.50727.6195.97F81AF1_0E47", Some("atl80.dll")),
            ("nosxs_mfc90.dll", Some("nosxs_mfc90.dll")),
            ("vcredist.msi", None),
            ("..\\..\\d3dx9_43.dll", Some("d3dx9_43.dll")),
        ] {
            assert_eq!(library_name(entry).as_deref(), name, "{entry}");
        }
    }

    #[test]
    fn only_known_libraries_are_kept_and_the_last_version_wins() {
        let folder = tempfile::tempdir().unwrap();
        let old = library(0x14C, 10, "old");
        let new = library(0x14C, 20, "new");
        let wide = library(0x8664, 5, "wide");
        let inner = cabinet(&[
            ("X3DAudio1_2.dll", &old),
            ("evil.dll", &new),
            ("F_CENTRAL_mfc100_x64", &wide),
            // A difference between two versions, in the installers of 2010.
            ("F_CENTRAL_mfc100u_x64", b"PA30"),
        ]);
        let again = cabinet(&[("x3daudio1_2.dll", &new)]);
        let older = cabinet(&[("x3daudio1_2.dll", &old)]);
        let mut installer = b"MZ".to_vec();
        installer.extend(cabinet(&[("1", &inner), ("2", &again), ("3", &older)]));
        let path = folder.path().join("setup.exe");
        fs::write(&path, &installer).unwrap();
        let info = unpack(&path, folder.path(), Limits::default(), &mut |_| true).unwrap();
        let sources: Vec<_> = info.files.iter().map(|f| f.source.as_str()).collect();
        assert_eq!(sources, ["system32/mfc100.dll", "syswow64/x3daudio1_2.dll"]);
        assert!(fs::read(folder.path().join(sources[1])).unwrap() == new);
        assert_eq!(info.kind, Kind::WindowsModules);
        assert!(info.description.contains("Visual C++ 2010"));

        // Those for 32 and 64 bits do not replace each other.
        for (machine, name) in [(0x14C, "vcrun2010-x86"), (0x8664, "vcrun2010-x64")] {
            let library = library(machine, 1, "library");
            let mut installer = b"MZ".to_vec();
            installer.extend(cabinet(&[("F_CENTRAL_mfc100_x86", &library)]));
            fs::write(&path, installer).unwrap();
            let info = unpack(&path, folder.path(), Limits::default(), &mut |_| true).unwrap();
            assert_eq!(info.version, name);
        }

        fs::write(&path, b"MZ a game").unwrap();
        let refused = unpack(&path, folder.path(), Limits::default(), &mut |_| true);
        assert!(matches!(refused, Err(Error::UnsupportedKind(_))));
    }

    #[test]
    fn libraries_of_2005_and_2008_come_side_by_side() {
        let folder = tempfile::tempdir().unwrap();
        let library = library(0x14C, 1, "library");
        let names = ["mfc80.dll", "mfc80u.dll", "mfc80fra.dll"];
        let entries = names.map(|name| (name, library.as_slice()));
        let mut installer = b"MZ".to_vec();
        installer.extend(cabinet(&entries));
        let path = folder.path().join("setup.exe");
        fs::write(&path, installer).unwrap();
        let info = unpack(&path, folder.path(), Limits::default(), &mut |_| true).unwrap();
        assert!(info.files.iter().all(|file| file.target == Target::WinSxs));
        let main = "x86_microsoft.vc80.mfc_1fc8b3b9a1e18e3b_8.0.50727.6195_none_directec";
        let find = |name: String| info.files.iter().find(|file| file.name == name).unwrap();
        assert_eq!(
            find(format!("{main}/mfc80u.dll")).source,
            "syswow64/mfc80u.dll"
        );
        let manifest = find(format!("manifests/{main}.manifest"));
        let text = fs::read_to_string(folder.path().join(&manifest.source)).unwrap();
        assert!(text.contains(r#"name="Microsoft.VC80.MFC" version="8.0.50727.6195""#));
        assert!(text.contains(r#"<file name="mfc80u.dll"/>"#) && !text.contains("fra"));
        let holders = |file| {
            let holders = modules().iter().filter(|module| module.holds(file));
            holders.map(|module| module.id.as_str()).collect::<Vec<_>>()
        };
        assert!(info.files.iter().all(|file| holders(file) == ["vcrun2005"]));
    }

    /// `DIRECTEC_INSTALLERS` names a folder with the packages of the catalogue, each under
    /// its identifier.
    #[test]
    #[ignore = "needs the installers of Microsoft"]
    fn the_installers_hold_what_the_manifest_says() {
        let folder = std::env::var("DIRECTEC_INSTALLERS").unwrap();
        let mut held: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for package in modules().iter().flat_map(|module| &module.packages) {
            if held.contains_key(package) {
                continue;
            }
            let to = tempfile::tempdir().unwrap();
            let start = std::time::Instant::now();
            let path = Path::new(&folder).join(package);
            let info = unpack(&path, to.path(), Limits::default(), &mut |_| true).unwrap();
            println!(
                "{package}: {} files, {:?}",
                info.files.len(),
                start.elapsed()
            );
            let sources = info.files.iter().map(|file| file.source.clone());
            held.insert(package.clone(), sources.collect());
        }
        for module in modules() {
            for file in &module.files {
                let is_held = module.packages.iter().any(|package| {
                    held[package]
                        .iter()
                        .any(|source| source.ends_with(&format!("/{file}")))
                });
                assert!(is_held, "{}: {file} is nowhere", module.id);
            }
        }
    }
}

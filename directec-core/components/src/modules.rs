// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::archive::Limits;
use crate::cabinet::{walk, Budget};
use crate::registrations::{place_of, registrations};
use crate::{Error, FileMapping, Kind, PackageInfo, Result, Target};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub id: String,
    pub category: Category,
    pub name: String,
    pub note: String,
    pub packages: Vec<String>,
    pub detect: Vec<String>,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    VisualCpp,
    Direct3d,
    Shaders,
    Sound,
    Video,
    Input,
    Network,
    Display,
    System,
    Games,
}

impl Module {
    pub fn holds(&self, file: &FileMapping) -> bool {
        if file.target == Target::Drive {
            let mut own = registrations().iter().filter(|one| one.module == self.id);
            return own.any(|one| one.places.values().any(|place| *place == file.name));
        }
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
    pub fn library(&self) -> &str {
        self.name
            .rsplit_once('/')
            .map_or(&self.name, |(_, name)| name)
    }
}

const MANIFEST: &str = ".manifest";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Assembly {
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
        serde_json::from_str::<Manifest>(text)
            .ok()
            .filter(|manifest| manifest.schema == 1)
            .map(|manifest| manifest.modules)
            .unwrap_or_default()
    })
}

const OTHER_ENDINGS: [&str; 2] = [".ax", ".qts"];

fn library_name(entry: &str) -> Option<String> {
    let entry = entry.to_ascii_lowercase();
    let (folder, name) = entry.rsplit_once(['\\', '/']).unwrap_or(("", &entry));
    let name = match name.strip_prefix('w') {
        Some(name) if folder.ends_with("wow") => name,
        _ => name,
    };
    if OTHER_ENDINGS.iter().any(|ending| name.ends_with(ending)) {
        return Some(name.to_owned());
    }
    if let Some(central) = name.strip_prefix("f_central_") {
        let (stem, arch) = central.rsplit_once('_')?;
        return matches!(arch, "x86" | "x64").then(|| format!("{stem}.dll"));
    }
    let (stem, rest) = name.split_once(".dll")?;
    (rest != "_arm64").then(|| format!("{stem}.dll"))
}

fn own_name(file: &[u8]) -> Option<String> {
    let word = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
    let half = |at: usize| Some(u16::from_le_bytes(file.get(at..at + 2)?.try_into().ok()?));
    let place = |value: u32| usize::try_from(value).ok();
    let header = place(word(0x3C)?)?;
    let options = header.checked_add(24)?;
    let table = options + if half(options)? == 0x20B { 112 } else { 96 };
    let sections = options + usize::from(half(header + 20)?);
    let on_disk = |address: u32| {
        (0..usize::from(half(header + 6)?)).find_map(|index| {
            let section = sections + index * 40;
            let (start, size) = (word(section + 12)?, word(section + 16)?);
            let inside = address.checked_sub(start).filter(|inside| *inside < size)?;
            place(word(section + 20)?.checked_add(inside)?)
        })
    };
    let exports = on_disk(word(table)?)?;
    let name = file.get(on_disk(word(exports.checked_add(12)?)?)?..)?;
    let length = name.iter().take(64).position(|byte| *byte == 0)?;
    library_name(std::str::from_utf8(&name[..length]).ok()?)
}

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

type Found = BTreeMap<(&'static str, String), u32>;

struct Picker<'a> {
    known: BTreeSet<&'static str>,
    destination: &'a Path,
    found: Found,
}

impl<'a> Picker<'a> {
    fn new(destination: &'a Path) -> Self {
        let offered = modules().iter().filter(|m| !m.packages.is_empty());
        Self {
            known: offered
                .flat_map(|module| module.files.iter().map(String::as_str))
                .collect(),
            destination,
            found: Found::new(),
        }
    }

    fn take(&mut self, entry: &str, file: &[u8]) -> Result<bool> {
        if let Some(place) = place_of(entry) {
            let target = (self.destination.join("drive")).join(place.to_ascii_lowercase());
            fs::create_dir_all(target.parent().unwrap_or(self.destination))?;
            fs::write(target, file)?;
            self.found.insert(("drive", place.to_owned()), 0);
            return Ok(true);
        }
        let Some((target, made)) = placed(file) else {
            return Ok(false);
        };
        let library = library_name(entry).or_else(|| own_name(file));
        let Some(name) = library.filter(|name| self.known.contains(name.as_str())) else {
            return Ok(false);
        };
        let folder = match target {
            Target::System32 => "system32",
            _ => "syswow64",
        };
        let key = (folder, name);
        if self.found.get(&key).is_none_or(|other| *other < made) {
            fs::create_dir_all(self.destination.join(folder))?;
            fs::write(self.destination.join(folder).join(&key.1), file)?;
            self.found.insert(key, made);
        }
        Ok(true)
    }
}

pub fn unpack(
    installer: &Path,
    destination: &Path,
    limits: Limits,
    on_bytes: &mut dyn FnMut(u64) -> bool,
) -> Result<PackageInfo> {
    let mut picker = Picker::new(destination);
    let mut budget = Budget {
        left: limits.max_unpacked,
        read: 0,
        on_bytes,
    };
    let bytes = fs::read(installer)?;
    if !picker.take("", &bytes)? {
        walk(&bytes, &mut budget, &mut |entry, file| {
            Ok(if picker.take(entry, file)? {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            })
        })?;
    }
    describe(&picker.found, destination)?.ok_or_else(|| Error::UnsupportedKind("program".into()))
}

pub fn gather(folder: &Path, destination: &Path) -> Result<Option<PackageInfo>> {
    const LARGEST: u64 = 256 << 20;
    let mut picker = Picker::new(destination);
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if kind.is_dir() && name != "debug" {
                folders.push(entry.path());
            } else if kind.is_file()
                && (name.ends_with(".dll") || name.ends_with(".ax"))
                && entry.metadata()?.len() <= LARGEST
            {
                picker.take(&name, &fs::read(entry.path())?)?;
            }
        }
    }
    describe(&picker.found, destination)
}

fn describe(found: &Found, destination: &Path) -> Result<Option<PackageInfo>> {
    if found.is_empty() {
        return Ok(None);
    }
    let is_held = |module: &&Module| {
        found.keys().any(|(folder, name)| match *folder {
            "drive" => module.holds(&FileMapping {
                source: String::new(),
                target: Target::Drive,
                name: name.clone(),
            }),
            _ => module.files.contains(name),
        })
    };
    let held: Vec<_> = modules().iter().filter(is_held).collect();
    let names: Vec<_> = held.iter().map(|module| module.name.as_str()).collect();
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
        if *folder == "drive" {
            files.push(FileMapping {
                source: format!("drive/{}", name.to_ascii_lowercase()),
                target: Target::Drive,
                name: name.clone(),
            });
            continue;
        }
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
    Ok(Some(PackageInfo {
        kind: Kind::WindowsModules,
        version: package.map_or_else(|| names.join(" "), ToString::to_string),
        description: names.join(", "),
        files,
        wine: None,
        library: None,
        min_api: None,
    }))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::cabinet::tests::cabinet;
    use crate::opening::open;
    use crate::InstallRequest;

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

    fn exporting(name: &str, is_wide: bool) -> Vec<u8> {
        const RAW: usize = 0x200;
        let (machine, magic, table) = if is_wide {
            (0x8664u16, 0x20Bu16, 112)
        } else {
            (0x14C, 0x10B, 96)
        };
        let mut file = vec![0; RAW + 64];
        let mut put = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
        put(0, b"MZ");
        put(0x3C, &0x40u32.to_le_bytes());
        put(0x40, b"PE\0\0");
        put(0x44, &machine.to_le_bytes());
        put(0x46, &1u16.to_le_bytes());
        put(0x48, &7u32.to_le_bytes());
        let options = 0x40 + 24;
        let size = table + 16;
        put(0x54, &u16::try_from(size).unwrap().to_le_bytes());
        put(options, &magic.to_le_bytes());
        put(options + table, &0x1000u32.to_le_bytes());
        let section = options + size;
        for (at, value) in [(12, 0x1000u32), (16, 64), (20, 0x200)] {
            put(section + at, &value.to_le_bytes());
        }
        put(RAW + 12, &0x1010u32.to_le_bytes());
        put(RAW + 16, name.as_bytes());
        file
    }

    #[test]
    fn the_shipped_manifest_is_valid() {
        let modules = modules();
        assert!(modules.len() >= 70);
        let ids: BTreeSet<_> = modules.iter().map(|m| &m.id).collect();
        assert_eq!(ids.len(), modules.len());
        let mut files = BTreeSet::new();
        for module in modules {
            assert!(!module.files.is_empty(), "{}", module.id);
            let is_offered = !module.packages.is_empty();
            assert!(!is_offered || !module.detect.is_empty(), "{}", module.id);
            for file in &module.files {
                assert!(files.insert(file), "{file} is in two modules");
                let is_codec = file.ends_with(".acm") && !is_offered;
                assert!(
                    is_codec || library_name(file).as_ref() == Some(file),
                    "{file}"
                );
                assert!(!is_offered || !file.starts_with("xinput"));
            }
        }
        assert!(modules.is_sorted_by_key(|module| module.category));
        for asked in [
            "sdl2.dll",
            "xgameruntime.dll",
            "wininet.dll",
            "amstream.dll",
        ] {
            assert!(files.contains(&asked.to_owned()), "{asked}");
        }
    }

    #[test]
    #[ignore = "needs the package of Wine"]
    fn wine_has_what_is_said_to_be_included() {
        let wine = std::env::var("DIRECTEC_WINE").unwrap();
        for module in modules().iter().filter(|m| m.packages.is_empty()) {
            for file in &module.files {
                for folder in ["aarch64-windows", "i386-windows"] {
                    let path = Path::new(&wine).join(folder).join(file);
                    assert!(path.is_file(), "{}: {}", module.id, path.display());
                }
            }
        }
    }

    #[test]
    fn libraries_without_a_name_say_it_themselves() {
        let folder = tempfile::tempdir().unwrap();
        for (is_wide, target) in [(false, "syswow64"), (true, "system32")] {
            let library = exporting("D3DCOMPILER_47.dll", is_wide);
            let mut kit = cabinet(&[("fila319f706acfa16d6707473ebf29bdc7f", &library)]);
            let path = folder.path().join("kit.cab");
            fs::write(&path, &kit).unwrap();
            let to = tempfile::tempdir().unwrap();
            let info = unpack(&path, to.path(), Limits::default(), &mut |_| true).unwrap();
            let sources: Vec<_> = info.files.iter().map(|f| f.source.as_str()).collect();
            assert_eq!(sources, [format!("{target}/d3dcompiler_47.dll")]);
            let bits = if is_wide { "x64" } else { "x86" };
            assert_eq!(info.version, format!("d3dcompiler-47-{bits}"));
            for at in 0..library.len() {
                let mut damaged = library.clone();
                damaged[at] ^= 0xFF;
                own_name(&damaged);
                own_name(&library[..at]);
            }
            kit.clear();
        }
    }

    #[test]
    fn libraries_of_an_archive_are_gathered() {
        let folder = tempfile::tempdir().unwrap();
        let put = |path: &str, content: &[u8]| {
            let path = folder.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        };
        let to = tempfile::tempdir().unwrap();
        put("README.txt", b"MZ");
        put("bin/x64/d3d9.dll", &library(0x8664, 1, "of Wine"));
        assert!(gather(folder.path(), to.path()).unwrap().is_none());
        put("native/x64/SDL2.dll", &library(0x8664, 1, "wide"));
        put("native/x86/SDL2.dll", &library(0x14C, 1, "narrow"));
        put("native/arm64/SDL2.dll", &library(0xAA64, 9, "phone"));
        put("debug/bin/x86/SDL2.dll", &library(0x14C, 9, "debug"));
        put("optional/libwebp-7.dll", &library(0x14C, 1, "webp"));
        let info = gather(folder.path(), to.path()).unwrap().unwrap();
        let sources: Vec<_> = info.files.iter().map(|f| f.source.as_str()).collect();
        assert_eq!(
            sources,
            [
                "system32/sdl2.dll",
                "syswow64/libwebp-7.dll",
                "syswow64/sdl2.dll"
            ]
        );
        let kept = fs::read(to.path().join("syswow64/sdl2.dll")).unwrap();
        assert!(kept.ends_with(b"narrow"));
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
    fn the_updates_of_windows_tell_32_bit_libraries_apart() {
        for (entry, name) in [
            ("SP1QFE\\wow\\wriched20.dll", "riched20.dll"),
            ("SP1QFE/riched20.dll", "riched20.dll"),
            ("SP1QFE\\wmvcore.dll", "wmvcore.dll"),
            ("LAVVideo.ax", "lavvideo.ax"),
        ] {
            assert_eq!(library_name(entry).as_deref(), Some(name), "{entry}");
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
            let request = InstallRequest {
                archive: &Path::new(&folder).join(package),
                expected_sha256: None,
                name: None,
                label: None,
                kind_hint: Some(Kind::WindowsModules),
            };
            let limits = Limits::default();
            let opened = open(&request, "", to.path(), limits, &mut |_| true).unwrap();
            let info = opened.info;
            assert_eq!(&info.version, package);
            println!(
                "{package}: {} files, {:?}",
                info.files.len(),
                start.elapsed()
            );
            let sources = info.files.iter().map(|file| file.source.clone());
            held.insert(package.clone(), sources.collect());
        }
        for module in modules().iter().filter(|m| !m.packages.is_empty()) {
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

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::clients::ClientOptions;
use crate::layout::{replace_link, Layout};
use crate::plan::{LaunchPlan, Stack};
use crate::registry::{RegistryFile, Value};
use crate::second;
use crate::windows::{self, Laying, Windows};
use directec_auto_profiler::{AudioBackend, Settings};
use directec_components::archive::extract_mapped;
use directec_components::{
    modules, registrations, Component, Data, Kind, Limits, Target as FileTarget,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) const HOME: &str = "home";
const HOME_FOLDERS: [&str; 6] = [
    "Desktop",
    "Documents",
    "Downloads",
    "Music",
    "Pictures",
    "Videos",
];

const STAMP: &str = "directec-prefix.json";

const CLASSES: [(&str, &str); 7] = [
    ("xactengine2_1.dll", "1f1b577e-5e5a-4e8a-ba73-c657ea8e8598"),
    ("xactengine2_2.dll", "c60fae90-4183-4a3f-b2f7-ac1dc49b0e5c"),
    ("xactengine2_3.dll", "1138472b-d187-44e9-81f2-ae1b0e7785f1"),
    ("xactengine2_5.dll", "54b68bc7-3a45-416b-a8c9-19bf19ec1df5"),
    ("xactengine2_6.dll", "3a2495ce-31d0-435b-8ccf-e9f0843fd960"),
    ("xactengine2_8.dll", "77c56bf4-18a1-42b0-88af-5072ce814949"),
    ("xactengine2_10.dll", "65d822a4-4799-42c6-9b18-d26cf66dd320"),
];

const PATIENT: [&str; 5] = [
    "EventLog",
    "edgeupdate",
    "gupdate",
    "GoogleUpdater",
    "AdobeARMservice",
];

#[derive(Debug)]
pub enum PrefixError {
    Io(io::Error),
    Archive(directec_components::Error),
}

impl std::fmt::Display for PrefixError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "prefix I/O error: {e}"),
            Self::Archive(e) => write!(f, "prefix template: {e}"),
        }
    }
}

impl std::error::Error for PrefixError {}

impl From<io::Error> for PrefixError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<directec_components::Error> for PrefixError {
    fn from(e: directec_components::Error) -> Self {
        Self::Archive(e)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    wine: String,
    #[serde(default)]
    mono: String,
    #[serde(default)]
    is_over_base: bool,
    #[serde(default)]
    registered: BTreeSet<String>,
    files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefixUpdate {
    pub files_copied: usize,
    pub needs_boot: bool,
    pub is_new: bool,
}

pub struct Prefix {
    path: PathBuf,
}

impl Prefix {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn exists(&self) -> bool {
        self.path.join("system.reg").exists()
    }

    pub fn follows(&self, stack: &Stack) -> bool {
        self.read_stamp().is_over_base && self.has_windows_of(stack)
    }

    fn has_windows_of(&self, stack: &Stack) -> bool {
        let stamp = self.read_stamp();
        let has_mono = |mono: &Component| mono.id == stamp.mono;
        self.exists() && stamp.wine == stack.wine.id && stack.mono.as_ref().is_none_or(has_mono)
    }

    pub fn follow(&self, stack: &Stack, layout: &Layout) -> Result<bool, PrefixError> {
        let base = base_of(stack, layout);
        if self.create(&stack.wine, &base)? {
            return Ok(true);
        }
        let stamp = self.read_stamp();
        let former = layout.base(&stamp.wine, &stamp.mono);
        let former = [former, layout.base(&stamp.wine, "")]
            .into_iter()
            .find(|former| former.join("system.reg").exists());
        let is_placed = |path: &Path| {
            let name = Path::new("drive_c").join(path);
            stamp
                .files
                .contains_key(&*name.to_string_lossy().replace('\\', "/"))
        };
        let (components, bases) = (layout.components(), layout.bases());
        let drive = self.path.join("drive_c");
        windows::leave(
            &drive,
            former.as_deref(),
            &[&components, &bases],
            &is_placed,
        )?;
        let hives = ["system.reg", "user.reg", "userdef.reg"];
        for entry in fs::read_dir(&base)?.flatten() {
            let is_own = hives.iter().any(|hive| entry.file_name() == *hive);
            if entry.file_type()?.is_file() && !is_own && entry.file_name() != STAMP {
                remove_if_present(&self.path.join(entry.file_name()))?;
            }
        }
        Laying {
            from: &base,
            to: &self.path,
            home: &self.path,
            is_shared: shares(&stack.wine),
            is_wanted: &|_| true,
        }
        .lay()?;
        for hive in hives {
            let load = |folder: &Path| {
                let path = folder.join(hive);
                path.exists().then(|| RegistryFile::load(&path)).transpose()
            };
            let (Some(new), Some(mine)) = (load(&base)?, load(&self.path)?) else {
                continue;
            };
            let former = former.as_deref().map(load).transpose()?.flatten();
            let is_mine = hive != "system.reg";
            let moved = RegistryFile::moved(&new, former.as_ref(), &mine, is_mine);
            moved.save(&self.path.join(hive))?;
        }
        let new = Self::new(&base).read_stamp();
        self.write_stamp(&Stamp {
            wine: new.wine,
            mono: new.mono,
            is_over_base: true,
            registered: stamp.registered,
            files: stamp.files,
        })?;
        Ok(false)
    }

    pub fn create(&self, wine: &Component, base: &Path) -> Result<bool, PrefixError> {
        if self.exists() {
            return Ok(false);
        }
        let staging = self.path.with_extension("new");
        if staging.exists() {
            fs::remove_dir_all(&staging)?;
        }
        fs::create_dir_all(&staging)?;
        let template = wine
            .info
            .wine
            .as_ref()
            .and_then(|layout| layout.prefix_pack.as_ref());
        if base.join("system.reg").exists() {
            Laying {
                from: base,
                to: &staging,
                home: &self.path,
                is_shared: shares(wine),
                is_wanted: &|_| true,
            }
            .lay()?;
        } else if let Some(pack) = template {
            extract_mapped(
                &wine.path.join(pack),
                &staging,
                Limits::default(),
                &template_entry,
                &mut |_| true,
            )?;
        }
        fs::create_dir_all(staging.join("drive_c"))?;
        fs::create_dir_all(staging.join("dosdevices"))?;
        for folder in HOME_FOLDERS {
            fs::create_dir_all(staging.join(HOME).join(folder))?;
        }
        if self.path.exists() {
            fs::remove_dir_all(&self.path)?;
        }
        fs::rename(&staging, &self.path)?;
        Ok(true)
    }

    pub fn remove(&self) -> io::Result<()> {
        windows::remove(&self.path)
    }

    fn drive(&self, letter: char) -> PathBuf {
        const SUFFIX: &str = if cfg!(windows) { "_" } else { ":" };
        let name = format!("{}{SUFFIX}", letter.to_ascii_lowercase());
        self.path.join("dosdevices").join(name)
    }

    pub fn locate(&self, path: &str) -> Option<PathBuf> {
        let (drive, path) = path.split_once(':')?;
        let mut letters = drive.chars();
        let mut found = match (letters.next()?, letters.next()) {
            ('c' | 'C', None) => self.path.join("drive_c"),
            (letter, None) if letter.is_ascii_alphabetic() => {
                fs::canonicalize(self.drive(letter)).ok()?
            }
            _ => return None,
        };
        for part in path.split(['\\', '/']).filter(|part| !part.is_empty()) {
            if part == "." || part == ".." {
                return None;
            }
            let exact = found.join(part);
            found = if exact.exists() {
                exact
            } else {
                let entries = fs::read_dir(&found).ok()?.flatten();
                let mut names = entries.map(|entry| entry.file_name());
                found.join(names.find(|name| name.eq_ignore_ascii_case(part))?)
            };
        }
        found.exists().then_some(found)
    }

    pub fn map_drives(&self, game: Option<&Path>) -> io::Result<()> {
        fs::create_dir_all(self.path.join("dosdevices"))?;
        replace_link(Path::new("../drive_c"), &self.drive('c'))?;
        replace_link(Path::new("/"), &self.drive('z'))?;
        match game {
            Some(folder) => replace_link(folder, &self.drive('g')),
            None => Ok(()),
        }
    }

    pub fn update(
        &self,
        stack: &Stack,
        settings: &Settings,
        plan: &LaunchPlan,
    ) -> Result<PrefixUpdate, PrefixError> {
        let stamp = self.read_stamp();
        let mut wanted: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
        let mono = stack.mono.as_ref().map(|mono| &mono.id);
        let needs_boot =
            stamp.wine != stack.wine.id || mono.is_some_and(|mono| *mono != stamp.mono);
        let is_ready =
            |component: &&Component| !needs_boot || component.info.kind != Kind::WindowsModules;
        for component in stack.overlays(settings).into_iter().filter(is_ready) {
            for file in &component.info.files {
                let directory = match file.target {
                    FileTarget::System32 => "drive_c/windows/system32",
                    FileTarget::Syswow64 => "drive_c/windows/syswow64",
                    FileTarget::WinSxs => "drive_c/windows/winsxs",
                    FileTarget::Drive => "drive_c",
                    FileTarget::WineUnix => continue,
                };
                let source = component.path.join(&file.source);
                let entry = (source, component.sha256.clone());
                let mut is_replaced = false;
                for (loaded, chosen) in [
                    ("libwow64fex.dll", &plan.translator32),
                    ("libarm64ecfex.dll", &plan.translator64),
                ] {
                    if chosen == loaded {
                        continue;
                    }
                    if file.name == *chosen {
                        wanted.insert(format!("{directory}/{loaded}"), entry.clone());
                    }
                    is_replaced |= file.name == loaded;
                }
                if !is_replaced {
                    wanted.insert(format!("{directory}/{}", file.name), entry);
                }
            }
        }

        let windows = self.windows(&stack.wine);
        let mut copied = 0;
        for (destination, (source, digest)) in &wanted {
            let path = self.path.join(destination);
            if stamp.files.get(destination) == Some(digest) && path.exists() {
                continue;
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            if windows.is_shared {
                replace_link(source, &path)?;
            } else {
                remove_if_present(&path)?;
                fs::copy(source, &path)?;
            }
            copied += 1;
        }
        for obsolete in stamp.files.keys().filter(|f| !wanted.contains_key(*f)) {
            remove_if_present(&self.path.join(obsolete))?;
            if let Ok(path) = Path::new(obsolete).strip_prefix("drive_c") {
                windows.restore(path)?;
            }
        }

        self.write_registry(stack, settings)?;
        ClientOptions::write(plan.client_options.as_ref(), &self.path)?;
        if second::linux_of(&stack.wine).is_some() {
            second::prepare_meeting(&self.path.join(HOME))?;
        }
        let is_new = stamp.wine.is_empty();
        self.write_stamp(&Stamp {
            wine: stamp.wine,
            mono: stamp.mono,
            is_over_base: stamp.is_over_base,
            registered: stamp.registered,
            files: wanted
                .into_iter()
                .map(|(k, (_, digest))| (k, digest))
                .collect(),
        })?;
        Ok(PrefixUpdate {
            files_copied: copied,
            needs_boot,
            is_new,
        })
    }

    pub fn register_modules(&self, stack: &Stack) -> io::Result<()> {
        let files = stack.modules.iter().flat_map(|package| &package.info.files);
        let classes: Vec<_> = files
            .filter_map(|file| {
                let (_, class) = CLASSES.iter().find(|(name, _)| *name == file.name)?;
                Some((file, class))
            })
            .collect();
        if classes.is_empty() {
            return Ok(());
        }
        let path = self.path.join("system.reg");
        let mut registry = RegistryFile::load(&path)?;
        let before = registry.to_text();
        for (file, class) in classes {
            let view = match file.target {
                FileTarget::Syswow64 => "Wow6432Node\\",
                _ => "",
            };
            let key = format!("Software\\Classes\\{view}CLSID\\{{{class}}}\\InprocServer32");
            let library = format!("C:\\windows\\system32\\{}", file.name);
            registry.set(&key, "", &Value::String(library));
            registry.set(&key, "ThreadingModel", &Value::String("Both".into()));
        }
        if registry.to_text() != before {
            registry.save(&path)?;
        }
        Ok(())
    }

    pub fn register(&self, stack: &Stack, base: &Path) -> io::Result<()> {
        let mut stamp = self.read_stamp();
        let files = || stack.modules.iter().flat_map(|package| &package.info.files);
        let mut wanted = BTreeSet::new();
        for one in registrations() {
            let Some(module) = modules().iter().find(|module| module.id == one.module) else {
                continue;
            };
            for file in files().filter(|file| module.holds(file)) {
                let seen = match file.target {
                    FileTarget::System32 => "64",
                    _ => "32",
                };
                wanted.insert(format!("{}/{seen}", one.module));
            }
        }
        if wanted == stamp.registered {
            return Ok(());
        }
        let path = self.path.join("system.reg");
        let mut registry = RegistryFile::load(&path)?;
        let base = RegistryFile::load(&base.join("system.reg")).ok();
        for name in stamp.registered.difference(&wanted) {
            for (key, values) in keys_of(name) {
                for (name, value) in values {
                    let mine = registry.raw(&key, name);
                    if mine.is_none_or(|mine| mine != value.encode()) {
                        continue;
                    }
                    match base.as_ref().and_then(|base| base.raw(&key, name)) {
                        Some(former) => registry.set_raw(&key, name, &former),
                        None => {
                            registry.remove(&key, name);
                        }
                    }
                }
                registry.remove_empty(&key);
            }
        }
        for (key, values) in wanted.iter().flat_map(|name| keys_of(name)) {
            for (name, value) in values {
                registry.set(&key, name, &value);
            }
        }
        registry.save(&path)?;
        stamp.registered = wanted;
        self.write_stamp(&stamp)
    }

    pub fn calm(&self) -> io::Result<()> {
        const SERVICES: &str = "System\\ControlSet001\\Services";
        const ON_DEMAND: Value = Value::Dword(3);
        let path = self.path.join("system.reg");
        let mut registry = RegistryFile::load(&path)?;
        let by_itself = Value::Dword(2).encode();
        let mut is_changed = false;
        for name in registry.below(SERVICES) {
            let is_patient = |start: &str| {
                name.get(..start.len())
                    .is_some_and(|s| s.eq_ignore_ascii_case(start))
            };
            let key = format!("{SERVICES}\\{name}");
            if PATIENT.iter().any(|start| is_patient(start))
                && registry.raw(&key, "Start").as_deref() == Some(&*by_itself)
            {
                registry.set(&key, "Start", &ON_DEMAND);
                is_changed = true;
            }
        }
        if is_changed {
            registry.save(&path)?;
        }
        Ok(())
    }

    fn windows<'a>(&self, wine: &'a Component) -> Windows<'a> {
        Windows {
            drive: self.path.join("drive_c"),
            wine: &wine.path,
            is_shared: shares(wine),
        }
    }

    pub fn before_boot(&self, wine: &Component) -> io::Result<()> {
        self.windows(wine).before_boot()
    }

    pub fn after_boot(&self, stack: &Stack, base: &Path) -> io::Result<bool> {
        let registry = fs::metadata(self.path.join("system.reg"));
        if registry.map_or(true, |found| found.len() == 0) {
            return Ok(false);
        }
        let wine = &stack.wine;
        let windows = self.windows(wine);
        windows.after_boot()?;
        let mut stamp = self.read_stamp();
        stamp.wine.clone_from(&wine.id);
        if let Some(mono) = &stack.mono {
            stamp.mono.clone_from(&mono.id);
        }
        self.keep(wine, &stamp, base)?;
        self.write_stamp(&stamp)?;
        Ok(true)
    }

    pub fn promote(stack: &Stack, layout: &Layout) -> io::Result<bool> {
        let former = Self::new(layout.base(&stack.wine.id, ""));
        let base = base_of(stack, layout);
        if former.path == base || !former.has_windows_of(stack) {
            return Ok(false);
        }
        former.keep(&stack.wine, &former.read_stamp(), &base)?;
        windows::remove(&former.path)?;
        Ok(true)
    }

    pub fn forget_bases(stack: &Stack, layout: &Layout) -> io::Result<()> {
        let folders = |folder: PathBuf| {
            let entries = fs::read_dir(folder).into_iter().flatten().flatten();
            entries.map(|entry| Self::new(entry.path()))
        };
        let used: Vec<Stamp> = (folders(layout.prefixes()))
            .map(|prefix| prefix.read_stamp())
            .collect();
        let packages = stack.wine.path.parent();
        let current = base_of(stack, layout);
        for base in folders(layout.bases()) {
            let stamp = base.read_stamp();
            let is_used =
                (used.iter()).any(|other| other.wine == stamp.wine && other.mono == stamp.mono);
            let is_installed = packages.is_some_and(|p| p.join(&stamp.wine).exists());
            let is_former = stamp.wine == stack.wine.id && base.path != current;
            if !is_used && base.path != current && (!is_installed || is_former) {
                windows::remove(&base.path)?;
            }
        }
        Ok(())
    }

    fn keep(&self, wine: &Component, stamp: &Stamp, base: &Path) -> io::Result<()> {
        let Some(bases) = base.parent() else {
            return Ok(());
        };
        let staging = bases.join(".new");
        windows::remove(&staging)?;
        let chosen: HashSet<&Path> = stamp.files.keys().map(Path::new).collect();
        let own = ["dosdevices", STAMP, ".wineserver"].map(Path::new);
        Laying {
            from: &self.path,
            to: &staging,
            home: base,
            is_shared: false,
            is_wanted: &|path| !own.contains(&path) && !chosen.contains(path),
        }
        .lay()?;
        let copy = Self::new(&staging);
        for path in &chosen {
            if let Ok(path) = path.strip_prefix("drive_c") {
                copy.windows(wine).restore(path)?;
            }
        }
        copy.write_stamp(&Stamp {
            wine: stamp.wine.clone(),
            mono: stamp.mono.clone(),
            is_over_base: true,
            registered: BTreeSet::new(),
            files: BTreeMap::new(),
        })?;
        windows::seal(&staging)?;
        windows::remove(base)?;
        fs::rename(staging, base)
    }

    fn write_registry(&self, stack: &Stack, settings: &Settings) -> io::Result<()> {
        let path = self.path.join("user.reg");
        let mut registry = RegistryFile::load(&path)?;
        let before = registry.to_text();
        let audio = match settings.audio {
            AudioBackend::Auto | AudioBackend::AlsaBridge | AudioBackend::OpenSl => "alsa",
            AudioBackend::DirectAudio => "directaudio",
            AudioBackend::Disabled => "",
        };
        let drivers = "Software\\Wine\\Drivers";
        registry.set(drivers, "Graphics", &Value::String("wayland".into()));
        registry.set(drivers, "Audio", &Value::String(audio.into()));
        registry.set(
            "Software\\Wine\\WineDbg",
            "ShowCrashDialog",
            &Value::Dword(0),
        );
        registry.set("Software\\Wine\\Explorer", "ShowSystray", &Value::Dword(0));
        if let Some(folder) = stack.mono_folder() {
            registry.set(
                "Software\\Wine\\Mono",
                "RuntimePath",
                &Value::String(folder),
            );
        }
        if registry.to_text() != before {
            registry.save(&path)?;
        }
        Ok(())
    }

    fn read_stamp(&self) -> Stamp {
        fs::read(self.path.join(STAMP))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn write_stamp(&self, stamp: &Stamp) -> io::Result<()> {
        fs::write(self.path.join(STAMP), serde_json::to_vec_pretty(stamp)?)
    }
}

fn keys_of(name: &str) -> Vec<(String, Vec<(&'static str, Value)>)> {
    let Some((module, seen)) = name.rsplit_once('/') else {
        return Vec::new();
    };
    let one = registrations().iter().filter(|one| one.module == module);
    one.flat_map(|one| &one.keys)
        .map(|(key, values)| {
            let key = match seen {
                "32" => seen_by_32_bits(key),
                _ => key.clone(),
            };
            let values = values.iter().map(|(name, data)| {
                let value = match data {
                    Data::Text(text) => Value::String(text.clone()),
                    Data::Number(number) => Value::Dword(*number),
                    Data::Bytes { hex } => Value::Binary(
                        hex.split(',')
                            .filter_map(|byte| u8::from_str_radix(byte, 16).ok())
                            .collect(),
                    ),
                };
                (name.as_str(), value)
            });
            (key, values.collect())
        })
        .collect()
}

fn seen_by_32_bits(key: &str) -> String {
    const CLASSES: &str = "Software\\Classes\\";
    const OWN: [&str; 4] = ["CLSID", "Interface", "Media Type", "DirectShow"];
    let (start, rest) = match key.strip_prefix(CLASSES) {
        Some(rest) if OWN.contains(&rest.split('\\').next().unwrap_or_default()) => (CLASSES, rest),
        Some(_) => return key.to_owned(),
        None => match key.strip_prefix("Software\\") {
            Some(rest) => ("Software\\", rest),
            None => return key.to_owned(),
        },
    };
    format!("{start}Wow6432Node\\{rest}")
}

pub fn base_of(stack: &Stack, layout: &Layout) -> PathBuf {
    let mono = stack.mono.as_ref().map_or("", |mono| &mono.id);
    layout.base(&stack.wine.id, mono)
}

fn shares(wine: &Component) -> bool {
    wine.info.wine.as_ref().is_some_and(|w| w.shares_files)
}

fn template_entry(path: &Path) -> Option<PathBuf> {
    let inner = path
        .strip_prefix(".wine")
        .or_else(|_| path.strip_prefix("wine"))
        .unwrap_or(path);
    let metadata = inner
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with("._"));
    (!inner.as_os_str().is_empty() && !inner.starts_with("dosdevices") && !metadata)
        .then(|| inner.to_path_buf())
}

pub(crate) fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{plan, Layout, Target};
    use directec_auto_profiler::{GpuFamily, Translator};
    use directec_components::{FileMapping, InstallRequest, Store};
    use std::io::Write;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    fn package(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join(name);
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (file, content) in files {
            zip.start_file(*file, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    fn install(store: &Store, archive: &Path) -> Component {
        store
            .install(
                &InstallRequest {
                    archive,
                    expected_sha256: None,
                    name: None,
                    label: None,
                    kind_hint: None,
                },
                &mut |_| true,
            )
            .unwrap()
    }

    struct Fixture {
        _dir: tempfile::TempDir,
        layout: Layout,
        stack: Stack,
        prefix: Prefix,
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let store = Store::open(root.join("components")).unwrap();
        let template = fs::read(package(
            root,
            "template.zip",
            &[
                (".wine/system.reg", b"WINE REGISTRY Version 2\n"),
                (".wine/user.reg", b"WINE REGISTRY Version 2\n"),
                (".wine/drive_c/windows/system32/c_1252.nls", b"nls"),
                (".wine/dosdevices/._z:", b"junk"),
            ],
        ))
        .unwrap();
        let wine = package(
            root,
            "wine.zip",
            &[
                (
                    "profile.json",
                    br#"{"type":"Proton","versionName":"11","files":[],
                        "wine":{"binPath":"bin","libPath":"lib","prefixPack":"p.zip"}}"#,
                ),
                ("bin/wineserver", b""),
                ("lib/wine/aarch64-unix/winewayland.so", b""),
                ("lib/wine/i386-windows/d3d9.dll", b"wined3d"),
                ("p.zip", &template),
            ],
        );
        let dxvk = package(
            root,
            "dxvk.zip",
            &[
                (
                    "profile.json",
                    br#"{"type":"DXVK","versionName":"3","files":[
                        {"source":"system32/d3d9.dll","target":"${system32}/d3d9.dll"},
                        {"source":"syswow64/d3d9.dll","target":"${syswow64}/d3d9.dll"}]}"#,
                ),
                ("system32/d3d9.dll", b"64"),
                ("syswow64/d3d9.dll", b"32"),
            ],
        );
        let box64ec = package(
            root,
            "b.zip",
            &[
                (
                    "profile.json",
                    br#"{"type":"Box64EC","versionName":"0.4","files":[
                        {"source":"system32/box64ec.dll","target":"${system32}/box64ec.dll"}]}"#,
                ),
                ("system32/box64ec.dll", b"box"),
            ],
        );
        let fex = package(
            root,
            "f.zip",
            &[
                (
                    "profile.json",
                    br#"{"type":"FEXCore","versionName":"2612","files":[
                        {"source":"system32/libarm64ecfex.dll","target":"${system32}/libarm64ecfex.dll"},
                        {"source":"system32/libwow64fex.dll","target":"${system32}/libwow64fex.dll"}]}"#,
                ),
                ("system32/libarm64ecfex.dll", b"fex"),
                ("system32/libwow64fex.dll", b"fex 32"),
            ],
        );
        let wowbox64 = package(
            root,
            "w.zip",
            &[
                (
                    "profile.json",
                    br#"{"type":"WOWBox64","versionName":"0.4","files":[
                        {"source":"system32/wowbox64.dll","target":"${system32}/wowbox64.dll"}]}"#,
                ),
                ("system32/wowbox64.dll", b"box 32"),
            ],
        );
        let stack = Stack {
            wine: install(&store, &wine),
            dxvk: Some(install(&store, &dxvk)),
            vkd3d: None,
            d7vk: None,
            fex: Some(install(&store, &fex)),
            wowbox64: Some(install(&store, &wowbox64)),
            box64ec: Some(install(&store, &box64ec)),
            gpu_driver: None,
            gpu: GpuFamily::Adreno8xx,
            runtime_libs: None,
            modules: Vec::new(),
            mono: None,
            upscaler: None,
            dlss: directec_auto_profiler::Dlss::Off,
            identity: None,
            opengl: None,
            compilers: None,
        };
        Fixture {
            layout: Layout::new(root, root.join("lib")),
            prefix: Prefix::new(root.join("prefixes/game")),
            stack,
            _dir: dir,
        }
    }

    fn create(f: &Fixture) -> bool {
        fs::create_dir_all(f.layout.prefixes()).unwrap();
        let base = f.layout.base(&f.stack.wine.id, "");
        f.prefix.create(&f.stack.wine, &base).unwrap()
    }

    fn update(f: &Fixture, settings: &Settings) -> PrefixUpdate {
        let launch = plan(
            &f.layout,
            &f.stack,
            settings,
            f.prefix.path(),
            "id",
            &Target::Boot,
        );
        f.prefix.update(&f.stack, settings, &launch).unwrap()
    }

    #[test]
    fn a_prefix_is_created_from_the_template_without_foreign_links() {
        let f = fixture();
        create(&f);
        assert!(f.prefix.exists());
        assert!(f
            .prefix
            .path()
            .join("drive_c/windows/system32/c_1252.nls")
            .exists());
        assert_eq!(
            fs::read_dir(f.prefix.path().join("dosdevices"))
                .unwrap()
                .count(),
            0
        );
        f.prefix.map_drives(Some(Path::new("/games/dmc4"))).unwrap();
        let drives = fs::read_dir(f.prefix.path().join("dosdevices")).unwrap();
        assert_eq!(drives.count(), 3);
        assert!(!create(&f));
    }

    #[test]
    fn each_game_has_its_own_home() {
        let f = fixture();
        assert!(create(&f));
        let home = |prefix: &Path| {
            let settings = Settings::default();
            let plan = plan(&f.layout, &f.stack, &settings, prefix, "id", &Target::Boot);
            PathBuf::from(&plan.environment["HOME"])
        };
        assert!(home(f.prefix.path()).join("Documents").is_dir());
        assert_ne!(home(f.prefix.path()), home(Path::new("/other")));
    }

    #[test]
    fn paths_of_windows_are_found_whatever_their_case() {
        let dir = tempfile::tempdir().unwrap();
        let prefix = Prefix::new(dir.path());
        let steam = dir.path().join("drive_c/Program Files (x86)/Steam");
        fs::create_dir_all(&steam).unwrap();
        for path in [
            "C:\\Program Files (x86)\\Steam",
            "c:/program files (X86)//steam/",
        ] {
            let found = prefix.locate(path).expect(path);
            assert_eq!(
                fs::canonicalize(found).unwrap(),
                fs::canonicalize(&steam).unwrap()
            );
        }
        for path in ["C:\\gone", "C:\\..", "D:\\Games", "1:\\x", "steam", ":", ""] {
            assert_eq!(prefix.locate(path), None, "{path}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn drives_are_links_and_follow_the_game_folder() {
        let dir = tempfile::tempdir().unwrap();
        let prefix = Prefix::new(dir.path());
        prefix.map_drives(Some(Path::new("/games/a"))).unwrap();
        prefix.map_drives(Some(Path::new("/games/b"))).unwrap();
        let read = |name: &str| fs::read_link(dir.path().join("dosdevices").join(name)).unwrap();
        assert_eq!(read("c:"), Path::new("../drive_c"));
        assert_eq!(read("g:"), Path::new("/games/b"));
        assert_eq!(read("z:"), Path::new("/"));
    }

    #[test]
    fn components_are_copied_once_and_removed_when_unselected() {
        let f = fixture();
        create(&f);
        let first = update(&f, &Settings::default());
        assert_eq!(first.files_copied, 6);
        assert!(first.needs_boot && first.is_new);
        f.prefix
            .after_boot(&f.stack, &base_of(&f.stack, &f.layout))
            .unwrap();
        let second = update(&f, &Settings::default());
        assert_eq!(
            second,
            PrefixUpdate {
                files_copied: 0,
                needs_boot: false,
                is_new: false,
            }
        );

        let d3d9 = f.prefix.path().join("drive_c/windows/syswow64/d3d9.dll");
        assert_eq!(fs::read(&d3d9).unwrap(), b"32");
        update(
            &f,
            &Settings {
                use_wined3d: true,
                ..Default::default()
            },
        );
        assert_eq!(fs::read(&d3d9).unwrap(), b"wined3d");
        let only_ours = f.prefix.path().join("drive_c/windows/system32/d3d9.dll");
        assert!(!only_ours.exists());
    }

    #[test]
    fn modules_are_placed_preferred_and_registered() {
        let mut f = fixture();
        create(&f);
        let mut package = f.stack.dxvk.clone().unwrap();
        package.info.kind = Kind::WindowsModules;
        package.path = f.layout.files.join("package");
        package.info.files = [FileTarget::System32, FileTarget::Syswow64]
            .map(|target| FileMapping {
                source: "file".into(),
                target,
                name: "xactengine2_10.dll".into(),
            })
            .into();
        fs::create_dir_all(&package.path).unwrap();
        fs::write(package.path.join("file"), b"microsoft").unwrap();
        f.stack.modules.push(package);
        let settings = Settings::default();
        let path = f.prefix.path();
        let libraries = ["system32", "syswow64"].map(|folder| {
            let folder = path.join("drive_c/windows").join(folder);
            folder.join("xactengine2_10.dll")
        });
        assert!(update(&f, &settings).needs_boot);
        assert!(libraries.iter().all(|library| !library.exists()));
        f.prefix
            .after_boot(&f.stack, &base_of(&f.stack, &f.layout))
            .unwrap();
        update(&f, &settings);
        for library in &libraries {
            assert_eq!(fs::read(library).unwrap(), b"microsoft");
        }
        let steam = Target::Steam {
            app_id: None,
            big_picture: true,
            page: None,
            safe_mode: None,
        };
        for (target, is_preferred) in [(Target::Boot, false), (steam, true)] {
            let launch = plan(&f.layout, &f.stack, &settings, path, "id", &target);
            let overrides = &launch.environment["WINEDLLOVERRIDES"];
            assert_eq!(overrides.contains("xactengine2_10=n,b"), is_preferred);
        }

        f.prefix.register_modules(&f.stack).unwrap();
        let system = fs::read_to_string(path.join("system.reg")).unwrap();
        let class = "CLSID\\\\{65d822a4-4799-42c6-9b18-d26cf66dd320}\\\\InprocServer32]";
        for view in ["", "Wow6432Node\\\\"] {
            assert!(system.contains(&format!("[Software\\\\Classes\\\\{view}{class}")));
        }
        assert!(system.contains(r#"@="C:\\windows\\system32\\xactengine2_10.dll""#));

        f.stack.modules.clear();
        update(&f, &settings);
        assert!(!libraries[0].exists());
        fs::remove_file(path.join("system.reg")).unwrap();
        f.prefix.register_modules(&f.stack).unwrap();
        assert!(!path.join("system.reg").exists());
    }

    #[test]
    fn the_translators_are_installed_under_the_names_wine_loads() {
        let f = fixture();
        create(&f);
        let system32 = f.prefix.path().join("drive_c/windows/system32");
        let loaded = |translator32, translator64| {
            let settings = Settings {
                translator32,
                translator64,
                ..Default::default()
            };
            update(&f, &settings);
            ["libwow64fex.dll", "libarm64ecfex.dll"]
                .map(|name| fs::read_to_string(system32.join(name)).unwrap())
        };
        assert_eq!(loaded(Translator::Fex, Translator::Fex), ["fex 32", "fex"]);
        assert_eq!(
            loaded(Translator::Box64, Translator::Fex),
            ["box 32", "fex"]
        );
        assert_eq!(
            loaded(Translator::Fex, Translator::Box64),
            ["fex 32", "box"]
        );
        assert_eq!(
            loaded(Translator::Box64, Translator::Box64),
            ["box 32", "box"]
        );
        assert_eq!(loaded(Translator::Fex, Translator::Fex), ["fex 32", "fex"]);
    }

    #[test]
    fn the_registry_selects_our_drivers() {
        let f = fixture();
        create(&f);
        update(
            &f,
            &Settings {
                audio: AudioBackend::DirectAudio,
                ..Default::default()
            },
        );
        let text = fs::read_to_string(f.prefix.path().join("user.reg")).unwrap();
        assert!(text.contains("\"Graphics\"=\"wayland\""));
        assert!(text.contains("\"ShowSystray\"=dword:00000000"));
        assert!(text.contains("\"Audio\"=\"directaudio\""));
    }

    #[cfg(unix)]
    fn sharing_wine(f: &Fixture, version: &str) -> Component {
        let profile = format!(
            r#"{{"type":"Proton","versionName":"{version}",
                "wine":{{"binPath":"bin","libPath":"lib","sharesFiles":true}}}}"#
        );
        let kernel = format!("kernel of {version}");
        let setup = "[Fonts]\n11,,kernel32.dll\n[FakeDllsWin64]\n10,,hh.exe\n; 11,,gone.dll\n\
                     12,,*.sys\n11,,*\n[Other]\n";
        let archive = package(
            &f.layout.files,
            "sharing.zip",
            &[
                ("profile.json", profile.as_bytes()),
                ("bin/wineserver", b""),
                ("lib/wine/aarch64-unix/winewayland.so", b""),
                ("lib/wine/aarch64-windows/kernel32.dll", kernel.as_bytes()),
                ("lib/wine/aarch64-windows/d3d9.dll", b"wined3d"),
                ("lib/wine/aarch64-windows/hh.exe", b"help"),
                ("lib/wine/aarch64-windows/cng.sys", b"driver"),
                ("lib/wine/aarch64-windows/comctl32_v6.dll", b"controls"),
                (
                    &format!("lib/wine/aarch64-windows/only{version}.dll"),
                    b"new",
                ),
                ("lib/wine/i386-windows/kernel32.dll", b"kernel 32"),
                ("lib/wine/i386-windows/krnl386.exe16", b"kernel 16"),
                ("share/wine/wine.inf", setup.as_bytes()),
                ("share/wine/nls/c_1252.nls", b"letters"),
                ("share/wine/fonts/arial.ttf", b"font"),
            ],
        );
        let store = Store::open(f.layout.components()).unwrap();
        install(&store, &archive)
    }

    #[cfg(unix)]
    fn write(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn games_share_the_files_of_windows() {
        let mut f = fixture();
        f.stack.wine = sharing_wine(&f, "12");
        let wine = f.stack.wine.clone();
        let base = f.layout.base(&wine.id, "");
        assert!(create(&f));
        assert!(update(&f, &Settings::default()).is_new);
        f.prefix.before_boot(&wine).unwrap();

        let drive = f.prefix.path().join("drive_c");
        let system = drive.join("windows/system32");
        let link = |path: &Path| fs::read_link(path).unwrap();
        let of_wine = |name: &str| wine.path.join("lib/wine").join(name);
        let kernel = system.join("kernel32.dll");
        assert_eq!(link(&kernel), of_wine("aarch64-windows/kernel32.dll"));
        for name in ["hh.exe", "cng.sys"] {
            assert!(!system.join(name).exists(), "{name}");
        }
        let old = drive.join("windows/syswow64/krnl386.exe");
        assert!(fs::symlink_metadata(&old).is_err());
        assert_eq!(fs::read(system.join("d3d9.dll")).unwrap(), b"64");

        write(
            &f.prefix.path().join("system.reg"),
            "WINE REGISTRY Version 2\n",
        );
        write(&f.prefix.path().join(".wineserver/lock"), "");
        write(&drive.join("windows/hh.exe"), "help");
        write(&system.join("drivers/cng.sys"), "driver");
        write(&system.join("c_1252.nls"), "letters");
        write(&drive.join("windows/winsxs/v6/comctl32.dll"), "controls");
        write(&system.join("cng.sys"), "of the game");
        let documents = drive.join("users/steamuser/Documents");
        fs::create_dir_all(documents.parent().unwrap()).unwrap();
        let home = f.prefix.path().join("home/Documents");
        std::os::unix::fs::symlink(&home, &documents).unwrap();
        f.prefix.map_drives(Some(Path::new("/games/a"))).unwrap();
        f.prefix.after_boot(&f.stack, &base).unwrap();

        for (path, original) in [
            ("windows/hh.exe", "lib/wine/aarch64-windows/hh.exe"),
            (
                "windows/system32/drivers/cng.sys",
                "lib/wine/aarch64-windows/cng.sys",
            ),
            ("windows/system32/c_1252.nls", "share/wine/nls/c_1252.nls"),
            (
                "windows/winsxs/v6/comctl32.dll",
                "lib/wine/aarch64-windows/comctl32_v6.dll",
            ),
            ("windows/Fonts/arial.ttf", "share/wine/fonts/arial.ttf"),
        ] {
            assert_eq!(link(&drive.join(path)), wine.path.join(original), "{path}");
        }
        assert_eq!(fs::read(system.join("cng.sys")).unwrap(), b"of the game");

        let second = Prefix::new(f.layout.prefixes().join("second"));
        assert!(second.follow(&f.stack, &f.layout).unwrap());
        assert!(second.follows(&f.stack));
        let drive = second.path().join("drive_c");
        assert_eq!(
            link(&drive.join("windows/hh.exe")),
            of_wine("aarch64-windows/hh.exe")
        );
        let only = base.join("drive_c/windows/system32/cng.sys");
        assert_eq!(link(&drive.join("windows/system32/cng.sys")), only);
        for sealed in [&*only, only.parent().unwrap(), &base] {
            let permissions = fs::metadata(sealed).unwrap().permissions();
            assert!(permissions.readonly(), "{}", sealed.display());
        }
        let registry = fs::symlink_metadata(second.path().join("system.reg")).unwrap();
        assert!(registry.is_file() && !registry.permissions().readonly());
        assert!(!second.path().join(".wineserver").exists());
        let documents = link(&drive.join("users/steamuser/Documents"));
        assert_eq!(documents, second.path().join("home/Documents"));
        assert!(documents.is_dir());
        assert_eq!(
            fs::read_dir(second.path().join("dosdevices"))
                .unwrap()
                .count(),
            0
        );
        let d3d9 = drive.join("windows/system32/d3d9.dll");
        assert_eq!(fs::read(&d3d9).unwrap(), b"wined3d");
        f.prefix = second;
        let now = update(&f, &Settings::default());
        assert!(!now.needs_boot && !now.is_new && now.files_copied > 0);
        assert_eq!(fs::read(&d3d9).unwrap(), b"64");
        let settings = Settings {
            use_wined3d: true,
            ..Default::default()
        };
        update(&f, &settings);
        assert_eq!(link(&d3d9), of_wine("aarch64-windows/d3d9.dll"));
        assert_eq!(
            fs::read(of_wine("aarch64-windows/d3d9.dll")).unwrap(),
            b"wined3d"
        );
    }

    #[cfg(unix)]
    fn make_base(f: &Fixture, registry: &str) -> PathBuf {
        let base = base_of(&f.stack, &f.layout);
        let workshop = Prefix::new(f.layout.workshop());
        workshop.remove().unwrap();
        workshop.create(&f.stack.wine, &base).unwrap();
        let settings = Settings::default();
        let place = workshop.path();
        let boot = plan(&f.layout, &f.stack, &settings, place, "id", &Target::Boot);
        let now = workshop.update(&f.stack, &settings, &boot).unwrap();
        assert!(now.needs_boot && now.is_new);
        workshop.before_boot(&f.stack.wine).unwrap();
        if !workshop.exists() {
            assert!(!workshop.after_boot(&f.stack, &base).unwrap());
            assert!(!base.exists());
        }
        let text = format!("WINE REGISTRY Version 2\n\n{registry}");
        write(&workshop.path().join("system.reg"), &text);
        write(&workshop.path().join(".update-timestamp"), registry);
        let made = format!("Wine builtin of {}", f.stack.wine.id);
        let tool = workshop.path().join("drive_c/windows/tool.exe");
        write(&tool, &format!("{:64}{made}", "MZ"));
        assert!(workshop.after_boot(&f.stack, &base).unwrap());
        workshop.remove().unwrap();
        base
    }

    #[cfg(unix)]
    #[test]
    fn another_mono_is_another_base_and_games_go_to_it() {
        let mut f = fixture();
        f.stack.wine = sharing_wine(&f, "12");
        let former = make_base(&f, "");
        assert!(f.prefix.follow(&f.stack, &f.layout).unwrap());
        assert!(!update(&f, &Settings::default()).needs_boot);
        let user = |f: &Fixture| fs::read_to_string(f.prefix.path().join("user.reg")).unwrap();
        assert!(!user(&f).contains("RuntimePath"));

        let archive = package(
            f.layout.files.as_path(),
            "mono.zip",
            &[
                ("wine-mono-10/bin/libmono-2.0-x86_64.dll", b"mono"),
                ("wine-mono-10/support/winemono-support.msi", b"msi"),
            ],
        );
        let store = Store::open(f.layout.components()).unwrap();
        f.stack.mono = Some(install(&store, &archive));
        assert!(!f.prefix.follows(&f.stack));
        let base = make_base(&f, "[Software\\\\Mono] 1\n@=\"here\"\n");
        assert_ne!(base, former);
        let registry = fs::read_to_string(base.join("user.reg")).unwrap();
        let (_, folder) = registry.split_once("\"RuntimePath\"=\"Z:").unwrap();
        let folder = folder.split_once('"').unwrap().0.replace("\\\\", "/");
        assert!(folder.contains("/mono/wine-mono-10"), "{folder}");
        let mono = Path::new(&folder).join("bin/libmono-2.0-x86_64.dll");
        assert_eq!(fs::read(mono).unwrap(), b"mono");

        assert!(!f.prefix.follow(&f.stack, &f.layout).unwrap());
        assert!(f.prefix.follows(&f.stack));
        assert!(!update(&f, &Settings::default()).needs_boot);
        let system = fs::read_to_string(f.prefix.path().join("system.reg")).unwrap();
        assert!(system.contains("[Software\\\\Mono]"));
        Prefix::forget_bases(&f.stack, &f.layout).unwrap();
        assert!(!former.exists() && base.exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_game_takes_what_is_its_own_to_another_wine() {
        let mut f = fixture();
        f.stack.wine = sharing_wine(&f, "12");
        let settings = Settings::default();
        let old = make_base(&f, "[Software\\\\Of 12] 1\n@=\"12\"\n");
        assert!(f.prefix.follow(&f.stack, &f.layout).unwrap());
        update(&f, &settings);
        let drive = f.prefix.path().join("drive_c");
        let system = drive.join("windows/system32");
        assert!(system.join("only12.dll").exists());

        write(&drive.join("Program Files/Game/game.exe"), "game");
        write(&drive.join("users/steamuser/save.dat"), "save");
        let own = |name: &str, text: &str| {
            fs::remove_file(system.join(name)).unwrap();
            write(&system.join(name), text);
        };
        own("comctl32_v6.dll", "of the game");
        own("kernel32.dll", "kernel of 12");
        let hive = f.prefix.path().join("system.reg");
        let mut registry = RegistryFile::load(&hive).unwrap();
        registry.set("Software\\Game", "Path", &Value::String("C:\\Game".into()));
        registry.save(&hive).unwrap();

        let next = sharing_wine(&f, "13");
        let former = std::mem::replace(&mut f.stack.wine, next);
        assert!(!f.prefix.follows(&f.stack));
        let base = make_base(&f, "[Software\\\\Of 13] 1\n@=\"13\"\n");
        for _ in 0..2 {
            assert!(!f.prefix.follow(&f.stack, &f.layout).unwrap());
        }
        assert!(!update(&f, &settings).needs_boot);
        let read = |path: PathBuf| fs::read_to_string(path).unwrap();
        assert_eq!(read(system.join("kernel32.dll")), "kernel of 13");
        assert!(system.join("only13.dll").exists());
        assert!(fs::symlink_metadata(system.join("only12.dll")).is_err());
        assert_eq!(read(system.join("comctl32_v6.dll")), "of the game");
        assert_eq!(read(system.join("d3d9.dll")), "64");
        assert_eq!(read(drive.join("Program Files/Game/game.exe")), "game");
        assert_eq!(read(drive.join("users/steamuser/save.dat")), "save");
        assert!(read(drive.join("windows/tool.exe")).ends_with(&f.stack.wine.id));
        let text = read(hive);
        assert!(text.contains("[Software\\\\Of 13]") && !text.contains("Of 12"));
        assert!(text.contains("\"Path\"=\"C:\\\\Game\""));
        let date = read(f.prefix.path().join(".update-timestamp"));
        assert_eq!(date, read(base.join(".update-timestamp")));

        Prefix::forget_bases(&f.stack, &f.layout).unwrap();
        assert!(old.exists());
        fs::remove_dir_all(&former.path).unwrap();
        Prefix::forget_bases(&f.stack, &f.layout).unwrap();
        assert!(!old.exists() && base.exists());

        f.stack.wine = fixture().stack.wine;
        f.stack.wine.path = f.layout.components().join("wine/11");
        make_base(&f, "");
        f.prefix.follow(&f.stack, &f.layout).unwrap();
        for name in ["kernel32.dll", "only13.dll"] {
            assert!(fs::symlink_metadata(system.join(name)).is_err(), "{name}");
        }
        let tool = fs::symlink_metadata(drive.join("windows/tool.exe")).unwrap();
        assert!(tool.is_file());
        assert_eq!(read(system.join("comctl32_v6.dll")), "of the game");
    }

    #[cfg(unix)]
    #[test]
    fn the_windows_of_an_older_directec_becomes_a_base() {
        let mut f = fixture();
        f.stack.wine = sharing_wine(&f, "12");
        let archive = package(
            f.layout.files.as_path(),
            "mono.zip",
            &[
                ("wine-mono-10/bin/libmono-2.0-x86_64.dll", b"mono"),
                ("wine-mono-10/support/winemono-support.msi", b"msi"),
            ],
        );
        let store = Store::open(f.layout.components()).unwrap();
        f.stack.mono = Some(install(&store, &archive));
        let base = make_base(&f, "[Software\\\\Old] 1\n@=\"a\"\n");
        let older = f.layout.base(&f.stack.wine.id, "");
        let stamp = Prefix::new(&base).read_stamp();
        Prefix::new(&base)
            .keep(&f.stack.wine, &stamp, &older)
            .unwrap();
        windows::remove(&base).unwrap();
        let home = older.join("home/Documents");
        let users = older.join("drive_c/users");
        fs::set_permissions(older.join("drive_c"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::create_dir_all(&users).unwrap();
        std::os::unix::fs::symlink(home, users.join("Documents")).unwrap();

        let settings = Settings::default();
        let game = Prefix::new(f.layout.prefixes().join("older"));
        Laying {
            from: &older,
            to: game.path(),
            home: game.path(),
            is_shared: false,
            is_wanted: &|_| true,
        }
        .lay()
        .unwrap();
        let launch = plan(
            &f.layout,
            &f.stack,
            &settings,
            game.path(),
            "id",
            &Target::Boot,
        );
        game.update(&f.stack, &settings, &launch).unwrap();
        for prefix in [&Prefix::new(&older), &game] {
            let kept = prefix.path().join(STAMP);
            fs::set_permissions(prefix.path(), fs::Permissions::from_mode(0o755)).unwrap();
            fs::set_permissions(&kept, fs::Permissions::from_mode(0o644)).unwrap();
            let mut stamp = prefix.read_stamp();
            stamp.is_over_base = false;
            prefix.write_stamp(&stamp).unwrap();
        }
        let hive = game.path().join("system.reg");
        let mut registry = RegistryFile::load(&hive).unwrap();
        registry.set("Software\\Old", "", &Value::String("of the game".into()));
        registry.save(&hive).unwrap();
        write(&game.path().join("drive_c/users/save.dat"), "save");
        assert!(game.has_windows_of(&f.stack) && !game.follows(&f.stack));

        assert!(Prefix::promote(&f.stack, &f.layout).unwrap());
        assert!(base.exists() && !older.exists());
        assert!(!Prefix::promote(&f.stack, &f.layout).unwrap());
        assert!(f.prefix.follow(&f.stack, &f.layout).unwrap());
        let documents = f.prefix.path().join("drive_c/users/Documents");
        let expected = f.prefix.path().join("home/Documents");
        assert_eq!(fs::read_link(documents).unwrap(), expected);

        assert!(!game.follow(&f.stack, &f.layout).unwrap());
        assert!(game.follows(&f.stack));
        let read = |path: &str| fs::read_to_string(game.path().join(path)).unwrap();
        assert!(read("system.reg").contains("@=\"of the game\""));
        assert_eq!(read("drive_c/users/save.dat"), "save");
        assert_eq!(read("drive_c/windows/system32/d3d9.dll"), "64");
        let tool = fs::read_link(game.path().join("drive_c/windows/tool.exe")).unwrap();
        assert_eq!(tool, base.join("drive_c/windows/tool.exe"));
    }

    #[cfg(unix)]
    #[test]
    fn only_the_services_that_no_game_waits_for_are_put_off() {
        let f = fixture();
        let hive = f.prefix.path().join("system.reg");
        let service = |name: &str, start: u32| {
            format!("[System\\\\ControlSet001\\\\Services\\\\{name}] 1\n\"Start\"=dword:{start:08x}\n\n")
        };
        let names = [
            ("EventLog", 2),
            ("edgeupdatem", 2),
            ("PlugPlay", 2),
            ("EasyAntiCheat", 2),
            ("gupdate", 4),
            ("winebus", 3),
        ];
        let text: String = names
            .iter()
            .map(|(name, start)| service(name, *start))
            .collect();
        write(&hive, &format!("WINE REGISTRY Version 2\n\n{text}"));
        f.prefix.calm().unwrap();
        let registry = RegistryFile::load(&hive).unwrap();
        let start = |name: &str| {
            let key = format!("System\\ControlSet001\\Services\\{name}");
            registry.raw(&key, "Start").unwrap()
        };
        let after =
            names.map(|(name, _)| start(name).trim_start_matches("dword:0000000").to_owned());
        assert_eq!(after, ["3", "3", "2", "2", "4", "3"]);
        let date = |path: &Path| fs::metadata(path).unwrap().modified().unwrap();
        let before = date(&hive);
        f.prefix.calm().unwrap();
        assert_eq!(date(&hive), before);
    }

    #[cfg(unix)]
    #[test]
    fn windows_is_told_about_a_module_and_forgets_it() {
        let mut f = fixture();
        let base = f.layout.base("base", "");
        let shared = "[Software\\\\Classes\\\\Wow6432Node\\\\CLSID\\\\{EE30215D-164F-4A92-A4EB-9D4C13390F9F}] 1\n@=\"former\"\n";
        let text = format!("WINE REGISTRY Version 2\n\n{shared}\n[Software\\\\Wine] 1\n@=\"w\"\n");
        write(&base.join("system.reg"), &text);
        let hive = f.prefix.path().join("system.reg");
        write(&hive, &text);
        let mut package = f.stack.wine.clone();
        package.info.kind = Kind::WindowsModules;
        let file = |target, name: &str| FileMapping {
            source: name.into(),
            target,
            name: name.into(),
        };
        package.info.files = vec![
            file(FileTarget::Syswow64, "lavvideo.ax"),
            file(FileTarget::Drive, "windows/syswow64/QuickTime.qts"),
        ];
        f.stack.modules = vec![package];
        f.prefix.register(&f.stack, &base).unwrap();
        let read = |key: &str, name: &str| RegistryFile::load(&hive).unwrap().raw(key, name);
        let video = "Software\\Classes\\Wow6432Node\\CLSID\\{EE30215D-164F-4A92-A4EB-9D4C13390F9F}";
        let library = format!("{video}\\InprocServer32");
        assert_eq!(read(video, "").as_deref(), Some("\"LAV Video Decoder\""));
        assert_eq!(
            read(&library, "").as_deref(),
            Some("\"C:\\\\windows\\\\system32\\\\LAVVideo.ax\"")
        );
        let quicktime = "Software\\Wow6432Node\\Apple Computer, Inc.\\QuickTime";
        assert!(read(quicktime, "QTSysDir").is_some());
        assert!(read(&library.replace("Wow6432Node\\", ""), "").is_none());

        f.stack.modules.clear();
        f.prefix.register(&f.stack, &base).unwrap();
        let registry = RegistryFile::load(&hive).unwrap();
        assert_eq!(registry.to_text().trim_end(), text.trim_end());
    }
}

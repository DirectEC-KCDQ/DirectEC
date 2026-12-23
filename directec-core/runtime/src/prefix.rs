// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! One Windows environment per game, created and updated without user action.

use crate::layout::replace_link;
use crate::plan::{LaunchPlan, Stack};
use crate::registry::{RegistryFile, Value};
use crate::windows::{self, Windows};
use directec_auto_profiler::{AudioBackend, Settings};
use directec_components::archive::extract_mapped;
use directec_components::{Component, Kind, Limits, Target as FileTarget};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Windows links the folders of the player to those of the system. Each game has
/// its own, otherwise the saves of all games would be mixed.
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

/// Versions of XACT that Wine does not have, and the classes games ask Windows for. Their
/// installer would register them.
const CLASSES: [(&str, &str); 7] = [
    ("xactengine2_1.dll", "1f1b577e-5e5a-4e8a-ba73-c657ea8e8598"),
    ("xactengine2_2.dll", "c60fae90-4183-4a3f-b2f7-ac1dc49b0e5c"),
    ("xactengine2_3.dll", "1138472b-d187-44e9-81f2-ae1b0e7785f1"),
    ("xactengine2_5.dll", "54b68bc7-3a45-416b-a8c9-19bf19ec1df5"),
    ("xactengine2_6.dll", "3a2495ce-31d0-435b-8ccf-e9f0843fd960"),
    ("xactengine2_8.dll", "77c56bf4-18a1-42b0-88af-5072ce814949"),
    ("xactengine2_10.dll", "65d822a4-4799-42c6-9b18-d26cf66dd320"),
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

/// Remembers what was applied, so that an unchanged launch copies nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    /// Wine build that last ran `wineboot` here.
    wine: String,
    /// Mono at that time, which Wine then declared to Windows.
    #[serde(default)]
    mono: String,
    /// Destination relative to the prefix -> digest of the source archive.
    files: BTreeMap<String, String>,
}

/// What [`Prefix::update`] did, and what remains to be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefixUpdate {
    pub files_copied: usize,
    /// The prefix is new, comes from another Wine build, or has to know Mono: run
    /// `wineboot -u`.
    pub needs_boot: bool,
    /// Windows never started here.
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

    /// Creates the prefix from `model`, see [`Self::after_boot`], or from the template
    /// of the Wine package. False if it was already there.
    pub fn create(&self, wine: &Component, model: &Path) -> Result<bool, PrefixError> {
        if self.exists() {
            return Ok(false);
        }
        // Built aside, then renamed: an interrupted creation starts over.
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
        if model.join("system.reg").exists() {
            windows::copy(model, &staging, &self.path, &|_| true)?;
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

    fn drive(&self, letter: char) -> PathBuf {
        // On a Windows host, `join("c:")` would replace the whole path.
        const SUFFIX: &str = if cfg!(windows) { "_" } else { ":" };
        let name = format!("{}{SUFFIX}", letter.to_ascii_lowercase());
        self.path.join("dosdevices").join(name)
    }

    /// Where a path of Windows really is, whatever its case.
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

    /// Maps the drives: `C:` is the prefix, `G:` the game, `Z:` the file system.
    pub fn map_drives(&self, game: Option<&Path>) -> io::Result<()> {
        fs::create_dir_all(self.path.join("dosdevices"))?;
        replace_link(Path::new("../drive_c"), &self.drive('c'))?;
        replace_link(Path::new("/"), &self.drive('z'))?;
        match game {
            Some(folder) => replace_link(folder, &self.drive('g')),
            None => Ok(()),
        }
    }

    /// Brings files and registry in line with the stack and the settings.
    ///
    /// The Windows modules only come once Windows was started: Wine would copy them, and
    /// not register its own classes, whose names they share. To call again after a boot.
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
                    FileTarget::WineUnix => continue,
                };
                let source = component.path.join(&file.source);
                let entry = (source, component.sha256.clone());
                let mut is_replaced = false;
                // Wine always loads these names, whatever the player chose.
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
                // Removed first: writing through a link would change what it leads to.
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
        let is_new = stamp.wine.is_empty();
        self.write_stamp(&Stamp {
            wine: stamp.wine,
            mono: stamp.mono,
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

    /// Makes the classes of the modules known to Windows. To call once it has started, and
    /// while nothing runs.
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
            // 32-bit programs see their own folder under this name.
            let library = format!("C:\\windows\\system32\\{}", file.name);
            registry.set(&key, "", &Value::String(library));
            registry.set(&key, "ThreadingModel", &Value::String("Both".into()));
        }
        if registry.to_text() != before {
            registry.save(&path)?;
        }
        Ok(())
    }

    fn windows<'a>(&self, wine: &'a Component) -> Windows<'a> {
        Windows {
            drive: self.path.join("drive_c"),
            wine: &wine.path,
            is_shared: wine.info.wine.as_ref().is_some_and(|w| w.shares_files),
        }
    }

    /// To call before `wineboot -u`.
    pub fn before_boot(&self, wine: &Component) -> io::Result<()> {
        self.windows(wine).before_boot()
    }

    /// Records that `wineboot -u` succeeded with this Wine build, once the server has
    /// written the registry. The result is kept in `model` for the next games: they need
    /// no boot.
    pub fn after_boot(&self, stack: &Stack, model: Option<&Path>) -> io::Result<()> {
        let wine = &stack.wine;
        let windows = self.windows(wine);
        windows.after_boot()?;
        let mut stamp = self.read_stamp();
        stamp.wine.clone_from(&wine.id);
        if let Some(mono) = &stack.mono {
            stamp.mono.clone_from(&mono.id);
        }
        // A model without this Mono would start Windows again for each game.
        let is_current =
            |model: &Path| model.exists() && Self::new(model).read_stamp().mono == stamp.mono;
        if let Some(model) = model.filter(|model| windows.is_shared && !is_current(model)) {
            self.keep(wine, &stamp, model)?;
        }
        // Last: an interruption starts Windows again.
        self.write_stamp(&stamp)
    }

    /// Without the components, which are those that this game chose.
    fn keep(&self, wine: &Component, stamp: &Stamp, model: &Path) -> io::Result<()> {
        let Some(models) = model.parent() else {
            return Ok(());
        };
        let staging = models.join(".new");
        if staging.exists() {
            fs::remove_dir_all(&staging)?;
        }
        let chosen: HashSet<&Path> = stamp.files.keys().map(Path::new).collect();
        // The last one is where its server listens, which nobody else may enter.
        let own = ["dosdevices", STAMP, ".wineserver"].map(Path::new);
        windows::copy(&self.path, &staging, model, &|path| {
            !own.contains(&path) && !chosen.contains(path)
        })?;
        let copy = Self::new(&staging);
        for path in &chosen {
            if let Ok(path) = path.strip_prefix("drive_c") {
                copy.windows(wine).restore(path)?;
            }
        }
        copy.write_stamp(&Stamp {
            wine: stamp.wine.clone(),
            mono: stamp.mono.clone(),
            files: BTreeMap::new(),
        })?;
        // Those of the packages that were removed.
        let packages = wine.path.parent();
        for entry in fs::read_dir(models)?.flatten() {
            let is_known = packages.is_some_and(|p| p.join(entry.file_name()).exists());
            if !is_known && entry.path() != staging {
                fs::remove_dir_all(entry.path())?;
            }
        }
        if model.exists() {
            fs::remove_dir_all(model)?;
        }
        fs::rename(staging, model)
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
        // Crash dialogs hide the game and wait for a mouse that may not exist.
        registry.set(
            "Software\\Wine\\WineDbg",
            "ShowCrashDialog",
            &Value::Dword(0),
        );
        // The icons that launchers put beside the clock: without a taskbar, Wine shows them
        // in a window of their own, over the others.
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

/// Templates are packed as `.wine/…` and carry links to the packager's own
/// phone in `dosdevices`, plus macOS metadata files.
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

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{plan, Layout, Target};
    use directec_auto_profiler::Translator;
    use directec_components::{FileMapping, InstallRequest, Store};
    use std::io::Write;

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
            runtime_libs: None,
            modules: Vec::new(),
            mono: None,
            upscaler: None,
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
        let model = f.layout.model(&f.stack.wine.id);
        f.prefix.create(&f.stack.wine, &model).unwrap()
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
        // Where Windows links the folder "Documents" of the player.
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
        f.prefix.after_boot(&f.stack, None).unwrap();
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
        // Games do not start without a file there.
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
        // Wine starts Windows without them.
        assert!(update(&f, &settings).needs_boot);
        assert!(libraries.iter().all(|library| !library.exists()));
        f.prefix.after_boot(&f.stack, None).unwrap();
        update(&f, &settings);
        for library in &libraries {
            assert_eq!(fs::read(library).unwrap(), b"microsoft");
        }
        let steam = Target::Steam {
            app_id: None,
            big_picture: true,
            page: None,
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
        // Nothing to register: the registry is not even read.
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

    /// A Wine that protects its files, with the given version.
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
        let model = f.layout.model(&wine.id);
        assert!(create(&f));
        assert!(update(&f, &Settings::default()).is_new);
        f.prefix.before_boot(&wine).unwrap();

        let drive = f.prefix.path().join("drive_c");
        let system = drive.join("windows/system32");
        let link = |path: &Path| fs::read_link(path).unwrap();
        let of_wine = |name: &str| wine.path.join("lib/wine").join(name);
        let kernel = system.join("kernel32.dll");
        assert_eq!(link(&kernel), of_wine("aarch64-windows/kernel32.dll"));
        // Left to the setup of Wine, or chosen by the player.
        for name in ["hh.exe", "cng.sys"] {
            assert!(!system.join(name).exists(), "{name}");
        }
        let old = drive.join("windows/syswow64/krnl386.exe");
        assert!(fs::symlink_metadata(&old).is_err());
        assert_eq!(fs::read(system.join("d3d9.dll")).unwrap(), b"64");

        // What wineboot does.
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
        f.prefix.after_boot(&f.stack, Some(&model)).unwrap();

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
        // Same name, other content.
        assert_eq!(fs::read(system.join("cng.sys")).unwrap(), b"of the game");

        // The next game starts at once, with its own folders and its own components.
        let second = Prefix::new(f.layout.prefixes().join("second"));
        assert!(second.create(&wine, &model).unwrap());
        let drive = second.path().join("drive_c");
        assert_eq!(
            link(&drive.join("windows/hh.exe")),
            of_wine("aarch64-windows/hh.exe")
        );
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
        // Nothing was written through the links.
        assert_eq!(
            fs::read(of_wine("aarch64-windows/d3d9.dll")).unwrap(),
            b"wined3d"
        );
    }

    #[cfg(unix)]
    #[test]
    fn windows_starts_again_once_to_know_mono() {
        let mut f = fixture();
        f.stack.wine = sharing_wine(&f, "12");
        let model = f.layout.model(&f.stack.wine.id);
        let boot = |f: &Fixture| {
            f.prefix.before_boot(&f.stack.wine).unwrap();
            let system = f.prefix.path().join("system.reg");
            write(&system, "WINE REGISTRY Version 2\n");
            f.prefix.after_boot(&f.stack, Some(&model)).unwrap();
        };
        let user = |f: &Fixture| fs::read_to_string(f.prefix.path().join("user.reg")).unwrap();
        create(&f);
        assert!(update(&f, &Settings::default()).needs_boot);
        boot(&f);
        assert!(!update(&f, &Settings::default()).needs_boot);
        assert!(!user(&f).contains("RuntimePath"));

        let archive = package(
            f.layout.prefixes().as_path(),
            "mono.zip",
            &[
                ("wine-mono-10/bin/libmono-2.0-x86_64.dll", b"mono"),
                ("wine-mono-10/support/winemono-support.msi", b"msi"),
            ],
        );
        let store = Store::open(f.layout.components()).unwrap();
        f.stack.mono = Some(install(&store, &archive));
        let now = update(&f, &Settings::default());
        assert!(now.needs_boot && !now.is_new);
        // Wine looks for it while it starts.
        assert!(user(&f).contains(r"\\mono\\wine-mono-10\\wine-mono-10"));
        boot(&f);
        assert!(!update(&f, &Settings::default()).needs_boot);

        // The next games find it in the model.
        f.prefix = Prefix::new(f.layout.prefixes().join("second"));
        assert!(create(&f));
        assert!(!update(&f, &Settings::default()).needs_boot);
    }

    #[cfg(unix)]
    #[test]
    fn an_environment_follows_another_wine() {
        let mut f = fixture();
        f.stack.wine = sharing_wine(&f, "12");
        create(&f);
        update(&f, &Settings::default());
        f.prefix.before_boot(&f.stack.wine).unwrap();
        write(
            &f.prefix.path().join("system.reg"),
            "WINE REGISTRY Version 2\n",
        );
        let model = f.layout.model(&f.stack.wine.id);
        f.prefix.after_boot(&f.stack, Some(&model)).unwrap();
        let system = f.prefix.path().join("drive_c/windows/system32");
        assert!(system.join("only12.dll").exists());

        let next = sharing_wine(&f, "13");
        let old = std::mem::replace(&mut f.stack.wine, next);
        let settings = Settings::default();
        let now = update(&f, &settings);
        assert!(now.needs_boot && !now.is_new);
        f.prefix.before_boot(&f.stack.wine).unwrap();
        assert_eq!(
            fs::read(system.join("kernel32.dll")).unwrap(),
            b"kernel of 13"
        );
        assert!(system.join("only13.dll").exists());
        assert!(fs::symlink_metadata(system.join("only12.dll")).is_err());

        // A model lives as long as its package.
        let next = f.layout.model(&f.stack.wine.id);
        f.prefix.after_boot(&f.stack, Some(&next)).unwrap();
        assert!(next.join("system.reg").exists() && model.exists());
        fs::remove_dir_all(&next).unwrap();
        fs::remove_dir_all(&old.path).unwrap();
        f.prefix.after_boot(&f.stack, Some(&next)).unwrap();
        assert!(next.join("system.reg").exists() && !model.exists());

        // One that would write through the links.
        f.stack.wine = fixture().stack.wine;
        f.stack.wine.path = f.layout.components().join("wine/11");
        assert!(update(&f, &settings).needs_boot);
        f.prefix.before_boot(&f.stack.wine).unwrap();
        for name in ["kernel32.dll", "only13.dll"] {
            assert!(fs::symlink_metadata(system.join(name)).is_err(), "{name}");
        }
        assert!(fs::read_dir(f.prefix.path().join("drive_c/windows/Fonts"))
            .unwrap()
            .next()
            .is_none());
    }
}

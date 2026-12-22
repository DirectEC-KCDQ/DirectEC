// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! One Windows environment per game, created and updated without user action.

use crate::layout::replace_link;
use crate::plan::{LaunchPlan, Stack};
use crate::registry::{RegistryFile, Value};
use directec_auto_profiler::{AudioBackend, Settings};
use directec_components::archive::extract_mapped;
use directec_components::{Component, Limits, Target as FileTarget};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
    /// Destination relative to the prefix -> digest of the source archive.
    files: BTreeMap<String, String>,
}

/// What [`Prefix::update`] did, and what remains to be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefixUpdate {
    pub files_copied: usize,
    /// The prefix is new or comes from another Wine build: run `wineboot -u`.
    pub needs_boot: bool,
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

    /// Creates the prefix from the template of the Wine package. False if it was
    /// already there.
    pub fn create(&self, wine: &Component) -> Result<bool, PrefixError> {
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
        if let Some(pack) = template {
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
    pub fn update(
        &self,
        stack: &Stack,
        settings: &Settings,
        plan: &LaunchPlan,
    ) -> Result<PrefixUpdate, PrefixError> {
        let stamp = self.read_stamp();
        let mut wanted: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
        for component in stack.overlays(settings) {
            for file in &component.info.files {
                let directory = match file.target {
                    FileTarget::System32 => "drive_c/windows/system32",
                    FileTarget::Syswow64 => "drive_c/windows/syswow64",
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

        let mut copied = 0;
        for (destination, (source, digest)) in &wanted {
            let path = self.path.join(destination);
            if stamp.files.get(destination) == Some(digest) && path.exists() {
                continue;
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            // Removed first: the previous file may be a link created by Wine.
            remove_if_present(&path)?;
            fs::copy(source, &path)?;
            copied += 1;
        }
        for obsolete in stamp.files.keys().filter(|f| !wanted.contains_key(*f)) {
            // Without the file, Wine falls back to its built-in module.
            remove_if_present(&self.path.join(obsolete))?;
        }

        self.write_registry(settings)?;
        let needs_boot = stamp.wine != stack.wine.id;
        self.write_stamp(&Stamp {
            wine: stamp.wine,
            files: wanted
                .into_iter()
                .map(|(k, (_, digest))| (k, digest))
                .collect(),
        })?;
        Ok(PrefixUpdate {
            files_copied: copied,
            needs_boot,
        })
    }

    /// Records that `wineboot -u` succeeded with this Wine build.
    pub fn mark_booted(&self, wine: &Component) -> io::Result<()> {
        let stamp = Stamp {
            wine: wine.id.clone(),
            ..self.read_stamp()
        };
        self.write_stamp(&stamp)
    }

    fn write_registry(&self, settings: &Settings) -> io::Result<()> {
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
    use directec_components::{InstallRequest, Store};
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
        };
        Fixture {
            layout: Layout::new(root, root.join("lib")),
            prefix: Prefix::new(root.join("prefixes/game")),
            stack,
            _dir: dir,
        }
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
        fs::create_dir_all(f.layout.prefixes()).unwrap();
        f.prefix.create(&f.stack.wine).unwrap();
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
        assert!(!f.prefix.create(&f.stack.wine).unwrap());
    }

    #[test]
    fn each_game_has_its_own_home() {
        let f = fixture();
        fs::create_dir_all(f.layout.prefixes()).unwrap();
        assert!(f.prefix.create(&f.stack.wine).unwrap());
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
        fs::create_dir_all(f.layout.prefixes()).unwrap();
        f.prefix.create(&f.stack.wine).unwrap();
        let first = update(&f, &Settings::default());
        assert_eq!(first.files_copied, 6);
        assert!(first.needs_boot);
        f.prefix.mark_booted(&f.stack.wine).unwrap();
        let second = update(&f, &Settings::default());
        assert_eq!(
            second,
            PrefixUpdate {
                files_copied: 0,
                needs_boot: false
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
        assert!(!d3d9.exists());
    }

    #[test]
    fn the_translators_are_installed_under_the_names_wine_loads() {
        let f = fixture();
        fs::create_dir_all(f.layout.prefixes()).unwrap();
        f.prefix.create(&f.stack.wine).unwrap();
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
        fs::create_dir_all(f.layout.prefixes()).unwrap();
        f.prefix.create(&f.stack.wine).unwrap();
        update(
            &f,
            &Settings {
                audio: AudioBackend::DirectAudio,
                ..Default::default()
            },
        );
        let text = fs::read_to_string(f.prefix.path().join("user.reg")).unwrap();
        assert!(text.contains("\"Graphics\"=\"wayland\""));
        assert!(text.contains("\"Audio\"=\"directaudio\""));
    }
}

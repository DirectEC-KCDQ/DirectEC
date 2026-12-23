// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Answers a game that asks for DLSS with the FSR of AMD.
//!
//! DLSS only runs on the cards of NVIDIA, so a game hides it on any other. OptiScaler, a
//! program of its own that the player downloads from its authors, is loaded by the game in
//! the place of a library of Windows. It names the card "GeForce RTX 2060", and gives FSR
//! what the game meant for DLSS. The memory of the card stays the one of the phone.
//!
//! Its hooks are x86 code. They break the libraries built for ARM64EC, whose code they take
//! for their own: DXVK and VKD3D-Proton have to be those for x86-64, see `Stack::select`,
//! and the `amdxc64.dll` of Wine is hidden.

use crate::layout::replace_link;
use crate::plan::{Stack, Target};
use directec_auto_profiler::{anti_cheats_in, inspect, Arch, Dlss, GameReport, Settings};
use directec_components::Component;
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Libraries of Windows it can stand for.
const PLACES: [&str; 6] = ["dxgi", "winmm", "version", "dbghelp", "wininet", "winhttp"];
/// The file of NVIDIA in a game that offers DLSS. It also holds what a game asks first.
const OF_THE_GAME: &str = "nvngx_dlss.dll";
const LIBRARY: &str = "OptiScaler.dll";
const SETTINGS: &str = "OptiScaler.ini";
/// Everything else it needs stays out of the folder of the game.
const COMPANIONS: &str = "drive_c/directec/upscaler";
/// What was added to the folder of a game, to be taken back.
const RECORD: &str = "directec-upscaler.json";
/// Not less than what `anti_cheats_in` reads, which comes first and refuses larger folders.
const MAX_DEPTH: usize = 32;
const MAX_ENTRIES: usize = 200_000;

/// Why a game keeps its own way of drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// It would take the added library for a cheat, and the player could be banned.
    AntiCheat,
    /// The folder is too large to know, or a part of it cannot be read.
    Unsure,
    NotOffered,
    /// OptiScaler only exists for x86-64.
    Not64Bit,
    /// The player already added OptiScaler, or a library with each of the possible names.
    Occupied,
    /// Something is not installed, or the player chose a version that cannot be hooked.
    Components,
    /// Started by the client of a store: nothing tells which program it will be.
    OfAStore,
    Unreadable,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::AntiCheat => "DLSS not replaced: the game has an anti-cheat",
            Self::Unsure => {
                "DLSS not replaced: the folder of the game cannot be searched for an anti-cheat"
            }
            Self::NotOffered => "DLSS not replaced: the game does not offer it",
            Self::Not64Bit => "DLSS not replaced: the game is not a 64-bit one",
            Self::Occupied => "DLSS not replaced: the game already holds such a library",
            Self::Components => {
                "DLSS not replaced: it needs OptiScaler, and DXVK and VKD3D-Proton for x86-64"
            }
            Self::OfAStore => "DLSS not replaced: the game is started by its store",
            Self::Unreadable => "DLSS not replaced: the program cannot be read",
        })
    }
}

/// What a game receives for the time of a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    /// Where OptiScaler is installed.
    component: PathBuf,
    /// Folder of the executable.
    folder: PathBuf,
    /// Library it stands for, without extension.
    place: &'static str,
    settings: String,
}

impl Stack {
    /// Prepares what answers for DLSS in this game, `None` if it was not asked for. The
    /// components and the settings only change when it can be done.
    pub fn replace_dlss(
        &mut self,
        installed: &[Component],
        settings: &mut Settings,
        target: &Target,
        prefix: &Path,
    ) -> Result<Option<Replacement>, Refusal> {
        if settings.dlss == Dlss::Off {
            return Ok(None);
        }
        let Target::Program { folder, executable } = target else {
            return Err(Refusal::OfAStore);
        };
        let program = folder.join(executable.replace('\\', "/"));
        let report = inspect(&program).map_err(|_| Refusal::Unreadable)?;
        let mut hooked = self.clone();
        let component = hooked.allow_hooks(installed, settings)?;
        let chosen = settings.dlss;
        let ours = recorded(prefix).unwrap_or_default();
        let replacement = Replacement::new(&component, chosen, &report, folder, executable, &ours)?;
        replacement.complete(settings);
        hooked.upscaler = Some(component);
        *self = hooked;
        Ok(Some(replacement))
    }
}

impl Replacement {
    /// `root` is drive `G:`, and `executable` a path in it. `ours` are files of the last
    /// session, still there if it was killed.
    fn new(
        component: &Component,
        chosen: Dlss,
        report: &GameReport,
        root: &Path,
        executable: &str,
        ours: &[PathBuf],
    ) -> Result<Self, Refusal> {
        // The report only looks around the executable, and an anti-cheat is often elsewhere.
        let elsewhere = anti_cheats_in(root).ok_or(Refusal::Unsure)?;
        if !report.anti_cheats.is_empty() || !elsewhere.is_empty() {
            return Err(Refusal::AntiCheat);
        }
        if report.pe.arch != Arch::X64 {
            return Err(Refusal::Not64Bit);
        }
        let model = find(root).ok_or(Refusal::NotOffered)?;
        let path = root.join(executable.replace('\\', "/"));
        let folder = path.parent().unwrap_or(root).to_path_buf();
        let present: BTreeSet<String> = fs::read_dir(&folder)
            .map(|entries| {
                let theirs = entries.flatten().filter(|e| !ours.contains(&e.path()));
                theirs
                    .map(|e| e.file_name().to_string_lossy().to_ascii_lowercase())
                    .collect()
            })
            .unwrap_or_default();
        if present.contains(&SETTINGS.to_ascii_lowercase()) {
            return Err(Refusal::Occupied);
        }
        Ok(Self {
            component: component.path.clone(),
            folder,
            place: place(&report.pe.imports, &present).ok_or(Refusal::Occupied)?,
            settings: settings_text(chosen, &model),
        })
    }

    /// Windows has to prefer the library of the game to its own.
    fn complete(&self, settings: &mut Settings) {
        let orders = [(self.place, "n,b"), ("amdxc64", "")];
        for (library, order) in orders {
            (settings.dll_overrides).insert(library.into(), order.into());
        }
    }

    /// Adds the files, none of which may exist.
    pub fn place(&self, prefix: &Path) -> io::Result<()> {
        take_back(prefix)?;
        let library = self.folder.join(format!("{}.dll", self.place));
        let settings = self.folder.join(SETTINGS);
        let mut original = File::open(self.component.join(LIBRARY))?;
        for path in [&library, &settings] {
            if path.symlink_metadata().is_ok() {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    path.display().to_string(),
                ));
            }
        }
        let companions = prefix.join(COMPANIONS);
        if let Some(parent) = companions.parent() {
            fs::create_dir_all(parent)?;
        }
        replace_link(&self.component, &companions)?;
        // Written first: the game gets its folder back even if the phone is switched off.
        let mut files = recorded(prefix)?;
        files.extend([library.clone(), settings.clone()]);
        record(prefix, &files)?;
        let result = create(&settings)
            .and_then(|mut file| file.write_all(self.settings.as_bytes()))
            .and_then(|()| io::copy(&mut original, &mut create(&library)?));
        if result.is_err() {
            take_back(prefix)?;
        }
        result.map(drop)
    }
}

fn create(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

/// Files the last session added and that were not taken back.
fn recorded(prefix: &Path) -> io::Result<Vec<PathBuf>> {
    match fs::read(prefix.join(RECORD)) {
        // A record cut short was written before any file was added.
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Removes what the last session added to the folder of its game. To be called before
/// `prefix` is deleted: nothing else knows of these files. Those of a card that is not
/// there are kept in mind for another time.
pub fn take_back(prefix: &Path) -> io::Result<()> {
    let mut away = Vec::new();
    for file in recorded(prefix)? {
        match fs::remove_file(&file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            Err(_) if !file.parent().is_some_and(Path::exists) => away.push(file),
            _ => {}
        }
    }
    if !away.is_empty() {
        return record(prefix, &away);
    }
    match fs::remove_file(prefix.join(RECORD)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// On the storage when it returns: a phone may be switched off right after.
fn record(prefix: &Path, files: &[PathBuf]) -> io::Result<()> {
    let mut file = File::create(prefix.join(RECORD))?;
    file.write_all(&serde_json::to_vec(files)?)?;
    file.sync_all()
}

/// The library to stand for: one the game loads by itself, and that it does not bring.
fn place(imports: &[String], present: &BTreeSet<String>) -> Option<&'static str> {
    let is_free = |name: &&&str| !present.contains(&format!("{name}.dll"));
    let is_loaded = |name: &&&str| {
        imports
            .iter()
            .any(|import| *import == format!("{name}.dll"))
    };
    let mut free = PLACES.iter().filter(is_free);
    // Whatever draws with DirectX ends up loading this one.
    let common = (!present.contains("dxgi.dll")).then_some("dxgi");
    free.find(is_loaded).copied().or(common)
}

/// Path of the file of NVIDIA from `root`, with the separators of Windows.
fn find(root: &Path) -> Option<String> {
    let mut left = MAX_ENTRIES;
    let mut level = vec![(root.to_path_buf(), String::new())];
    for _ in 0..MAX_DEPTH {
        let mut next = Vec::new();
        for (folder, prefix) in level {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                left = left.checked_sub(1)?;
                let name = entry.file_name().to_string_lossy().into_owned();
                // Links are not followed, which rules out cycles.
                match entry.file_type() {
                    Ok(kind) if kind.is_file() && name.eq_ignore_ascii_case(OF_THE_GAME) => {
                        return Some(prefix + &name);
                    }
                    Ok(kind) if kind.is_dir() => {
                        next.push((entry.path(), format!("{prefix}{name}\\")));
                    }
                    _ => {}
                }
            }
        }
        level = next;
    }
    None
}

/// Whatever is not said keeps the value of its authors.
fn settings_text(chosen: Dlss, model: &str) -> String {
    // The model of FSR 4 made for the graphics chips that have no unit for it.
    let (index, update, int8) = match chosen {
        Dlss::Fsr4 => (0, true, 3),
        Dlss::Off | Dlss::Fsr31 => (1, false, 0),
    };
    format!(
        "[Upscalers]\r\nDx12Upscaler=fsr31\r\n\
         [FSR]\r\nUpscalerIndex={index}\r\nFsr4Update={update}\r\nFsr4ForceEnableInt8={int8}\r\n\
         [Libraries]\r\nOptiDllPath=C:\\directec\\upscaler\r\nNvngxPath=G:\\{model}\r\n\
         [Spoofing]\r\nSpoofedVendorId=0x10de\r\nSpoofedDeviceId=0x1f08\r\n\
         SpoofedGPUName=NVIDIA GeForce RTX 2060\r\n\
         [Menu]\r\nOverlayMenu=false\r\n\
         [Hotfix]\r\nCheckForUpdate=false\r\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use directec_auto_profiler::{AntiCheat, GpuFamily};
    use directec_components::{FileMapping, Kind, PackageInfo};
    use tempfile::TempDir;

    /// A game with DLSS as Unreal arranges it, OptiScaler, and a Windows environment.
    struct Fixture {
        directory: TempDir,
        component: Component,
        report: GameReport,
    }

    const EXECUTABLE: &str = "Game\\Binaries\\Win64\\Game.exe";

    /// The smallest image that is read: x86-64, one section, no imports.
    fn image(section: &[u8; 8]) -> Vec<u8> {
        let mut bytes = vec![0u8; 64 + 24 + 240 + 40];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3C] = 64;
        bytes[64..68].copy_from_slice(b"PE\0\0");
        bytes[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
        bytes[70] = 1;
        bytes[84..86].copy_from_slice(&240u16.to_le_bytes());
        bytes[88..90].copy_from_slice(&0x20Bu16.to_le_bytes());
        bytes[328..336].copy_from_slice(section);
        bytes
    }

    fn fixture() -> Fixture {
        let directory = tempfile::tempdir().unwrap();
        let at = |path: &str| directory.path().join(path);
        for folder in ["game/Game/Binaries/Win64", "game/Engine/NVIDIA/Win64"] {
            fs::create_dir_all(at(folder)).unwrap();
        }
        fs::create_dir_all(at("opti")).unwrap();
        fs::create_dir_all(at("prefix")).unwrap();
        let program = image(b".text\0\0\0");
        fs::write(at("game/Game/Binaries/Win64/Game.exe"), program).unwrap();
        fs::write(at("game/Engine/NVIDIA/Win64/NVNGX_dlss.dll"), b"dlss").unwrap();
        fs::write(at("opti/OptiScaler.dll"), b"optiscaler").unwrap();
        let info = PackageInfo {
            kind: Kind::Upscaler,
            version: "optiscaler".into(),
            description: String::new(),
            files: Vec::new(),
            wine: None,
            library: Some(LIBRARY.into()),
            min_api: None,
        };
        let component = Component {
            id: "optiscaler".into(),
            info,
            sha256: String::new(),
            unpacked_bytes: 0,
            imported: false,
            path: at("opti"),
        };
        let report = inspect(&at("game/Game/Binaries/Win64/Game.exe")).unwrap();
        Fixture {
            directory,
            component,
            report,
        }
    }

    impl Fixture {
        fn at(&self, path: &str) -> PathBuf {
            self.directory.path().join(path)
        }

        fn replacement(&self) -> Result<Replacement, Refusal> {
            let root = self.at("game");
            let ours = recorded(&self.at("prefix")).unwrap();
            let chosen = Dlss::Fsr31;
            Replacement::new(
                &self.component,
                chosen,
                &self.report,
                &root,
                EXECUTABLE,
                &ours,
            )
        }

        #[cfg(unix)]
        fn names(&self) -> Vec<String> {
            let folder = fs::read_dir(self.at("game/Game/Binaries/Win64")).unwrap();
            let names = folder.map(|e| e.unwrap().file_name().into_string().unwrap());
            let mut names: Vec<_> = names.collect();
            names.sort();
            names
        }
    }

    #[test]
    #[cfg(unix)]
    fn the_folder_of_the_game_is_given_back() {
        let f = fixture();
        let replacement = f.replacement().unwrap();
        let mut settings = Settings::default();
        replacement.complete(&mut settings);
        assert_eq!(settings.dll_overrides["dxgi"], "n,b");
        assert_eq!(settings.dll_overrides["amdxc64"], "");

        replacement.place(&f.at("prefix")).unwrap();
        // The session was killed: its files are not taken for those of the player.
        assert_eq!(f.replacement().as_ref(), Ok(&replacement));
        replacement.place(&f.at("prefix")).unwrap();
        assert_eq!(f.names(), ["Game.exe", "OptiScaler.ini", "dxgi.dll"]);
        let folder = f.at("game/Game/Binaries/Win64");
        assert_eq!(fs::read(folder.join("dxgi.dll")).unwrap(), b"optiscaler");
        let text = fs::read_to_string(folder.join("OptiScaler.ini")).unwrap();
        assert!(text.contains("NvngxPath=G:\\Engine\\NVIDIA\\Win64\\NVNGX_dlss.dll\r\n"));
        assert!(text.contains("CheckForUpdate=false"));
        let companions = f.at("prefix").join(COMPANIONS);
        assert_eq!(fs::read_link(companions).unwrap(), f.at("opti"));

        take_back(&f.at("prefix")).unwrap();
        assert_eq!(f.names(), ["Game.exe"]);
        take_back(&f.at("prefix")).unwrap();
    }

    #[test]
    fn files_on_a_card_that_is_away_are_not_forgotten() {
        let f = fixture();
        let files = [f.at("card/dxgi.dll")];
        record(&f.at("prefix"), &files).unwrap();
        take_back(&f.at("prefix")).unwrap();
        assert_eq!(recorded(&f.at("prefix")).unwrap(), files);

        fs::create_dir(f.at("card")).unwrap();
        fs::write(&files[0], b"optiscaler").unwrap();
        take_back(&f.at("prefix")).unwrap();
        assert!(!files[0].exists() && recorded(&f.at("prefix")).unwrap().is_empty());
    }

    #[test]
    #[cfg(unix)]
    fn a_file_of_the_player_is_never_replaced_nor_removed() {
        let f = fixture();
        let replacement = f.replacement().unwrap();
        let theirs = f.at("game/Game/Binaries/Win64/dxgi.dll");
        fs::write(&theirs, b"a mod").unwrap();
        let error = replacement.place(&f.at("prefix")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert!(!f.at("prefix").join(COMPANIONS).exists());
        take_back(&f.at("prefix")).unwrap();
        assert_eq!(fs::read(&theirs).unwrap(), b"a mod");
        assert_eq!(f.names(), ["Game.exe", "dxgi.dll"]);
        // Nothing else would surely be loaded by this game.
        assert_eq!(f.replacement(), Err(Refusal::Occupied));
    }

    #[test]
    fn it_is_refused_where_it_cannot_or_must_not_work() {
        let mut f = fixture();
        f.report.anti_cheats.insert(AntiCheat::EasyAntiCheat);
        assert_eq!(f.replacement(), Err(Refusal::AntiCheat));
        f.report.anti_cheats.clear();
        // At the root, far from an executable that only knows of its own folder.
        let service = f.at("game/EasyAntiCheat");
        fs::create_dir(&service).unwrap();
        fs::write(service.join("EasyAntiCheat_EOS_Setup.exe"), b"").unwrap();
        assert!(f.report.anti_cheats.is_empty());
        assert_eq!(f.replacement(), Err(Refusal::AntiCheat));
        fs::remove_dir_all(service).unwrap();
        f.report.pe.arch = Arch::X86;
        assert_eq!(f.replacement(), Err(Refusal::Not64Bit));
        f.report.pe.arch = Arch::X64;
        fs::remove_file(f.at("game/Engine/NVIDIA/Win64/NVNGX_dlss.dll")).unwrap();
        assert_eq!(f.replacement(), Err(Refusal::NotOffered));
    }

    #[test]
    fn versions_that_can_be_hooked_are_used_for_this_only() {
        let f = fixture();
        let library = |kind, id: &str, section| {
            fs::create_dir_all(f.at(id)).unwrap();
            fs::write(f.at(id).join("a.dll"), image(section)).unwrap();
            let mut component = f.component.clone();
            component.info.kind = kind;
            component.info.files = vec![FileMapping {
                source: "a.dll".into(),
                target: directec_components::Target::System32,
                name: "a.dll".into(),
            }];
            component.id = id.into();
            component.path = f.at(id);
            component
        };
        let mut installed = vec![f.component.clone()];
        for (kind, native, translated) in [
            (Kind::Dxvk, "dxvk-3.2.1-arm64ec", "dxvk-3.2.1"),
            (Kind::Vkd3d, "vkd3d-3.2-arm64ec", "vkd3d-3.2"),
        ] {
            installed.push(library(kind, native, b".a64xrm\0"));
            installed.push(library(kind, translated, b".text\0\0\0"));
        }
        let mut wine = f.component.clone();
        wine.info.kind = Kind::Wine;
        installed.push(wine);
        let target = Target::Program {
            folder: f.at("game"),
            executable: EXECUTABLE.into(),
        };
        let replace = |installed: &[Component], settings: &mut Settings| {
            let family = GpuFamily::Adreno8xx;
            let mut stack = Stack::select(installed, settings, family).unwrap();
            let result = stack.replace_dlss(installed, settings, &target, &f.at("prefix"));
            let id = |c: &Option<Component>| c.as_ref().unwrap().id.clone();
            (
                result.map(|r| r.is_some()),
                id(&stack.dxvk),
                id(&stack.vkd3d),
            )
        };
        let native = (
            "dxvk-3.2.1-arm64ec".to_owned(),
            "vkd3d-3.2-arm64ec".to_owned(),
        );
        let translated = ("dxvk-3.2.1".to_owned(), "vkd3d-3.2".to_owned());

        let mut settings = Settings::default();
        let (result, dxvk, vkd3d) = replace(&installed, &mut settings);
        assert_eq!((result, (dxvk, vkd3d)), (Ok(false), native.clone()));

        settings.dlss = Dlss::Fsr31;
        let (result, dxvk, vkd3d) = replace(&installed, &mut settings.clone());
        assert_eq!((result, (dxvk, vkd3d)), (Ok(true), translated));

        // A version the player chose stays, and so does everything else.
        settings.dxvk = "dxvk-3.2.1-arm64ec".into();
        let mut asked = settings.clone();
        let (result, dxvk, vkd3d) = replace(&installed, &mut asked);
        assert_eq!((result, (dxvk, vkd3d)), (Err(Refusal::Components), native));
        assert_eq!(asked, settings);

        settings.dxvk.clear();
        let without = &installed[1..];
        assert_eq!(replace(without, &mut settings).0, Err(Refusal::Components));
    }

    #[test]
    fn it_stands_for_a_library_the_game_loads() {
        let imports = |names: &[&str]| -> Vec<String> {
            names.iter().map(|name| format!("{name}.dll")).collect()
        };
        let present = |names: &[&str]| -> BTreeSet<String> { imports(names).into_iter().collect() };
        assert_eq!(
            place(&imports(&["version", "winmm"]), &present(&[])),
            Some("winmm")
        );
        assert_eq!(
            place(&imports(&["dxgi", "version"]), &present(&["dxgi"])),
            Some("version")
        );
        assert_eq!(place(&imports(&["kernel32"]), &present(&[])), Some("dxgi"));
        assert_eq!(place(&imports(&["kernel32"]), &present(&["dxgi"])), None);
    }

    #[test]
    fn the_player_chooses_the_version() {
        let text = settings_text(Dlss::Fsr31, "nvngx_dlss.dll");
        assert!(text.contains("UpscalerIndex=1\r\nFsr4Update=false\r\nFsr4ForceEnableInt8=0"));
        let text = settings_text(Dlss::Fsr4, "nvngx_dlss.dll");
        assert!(text.contains("UpscalerIndex=0\r\nFsr4Update=true\r\nFsr4ForceEnableInt8=3"));
        assert!(text.contains("SpoofedDeviceId=0x1f08"));
    }
}

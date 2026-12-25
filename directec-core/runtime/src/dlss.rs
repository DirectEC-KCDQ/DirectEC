// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::identity::Identity;
use crate::layout::replace_link;
use crate::plan::{Stack, Target};
use crate::prefix::remove_if_present;
use crate::registry::{RegistryFile, Value};
use crate::select::newest;
use directec_auto_profiler::{anti_cheats_in, inspect, Arch, Dlss, GameReport, Settings};
use directec_components::{Component, Kind};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const OF_THE_GAME: &str = "nvngx_dlss.dll";
const LIBRARY: &str = "libdirectec_ngx.so";
const NAMES: [&str; 2] = ["nvngx.dll", "_nvngx.dll"];
const SYSTEM: &str = "drive_c/windows/system32";
const FSR: &str = "amd_fidelityfx_upscaler_dx12.dll";
const COMPANIONS: &str = "drive_c/directec/upscaler";
const WANTED: &str = "drive_c/directec/upscaler-choice";
const ANSWERED: &str = "drive_c/directec/upscaler-state";
const RECORD: &str = "directec-upscaler.json";
const MAX_DEPTH: usize = 32;
const MAX_ENTRIES: usize = 200_000;

const CORE: (&str, &str) = ("Software\\NVIDIA Corporation\\Global\\NGXCore", "FullPath");
const UNSIGNED: &str = "{41FCC608-8496-4DEF-B43E-7D9BD675A6FF}";
const UNSIGNED_KEYS: [&str; 2] = [
    "Software\\NVIDIA Corporation\\Global",
    "System\\ControlSet001\\Services\\nvlddmkm",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    AntiCheat,
    Unsure,
    NotOffered,
    Not64Bit,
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
            Self::OfAStore => "DLSS not replaced: the game is started by its store",
            Self::Unreadable => "DLSS not replaced: the program cannot be read",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    library: PathBuf,
    dlss: Dlss,
    fsr: Option<PathBuf>,
}

impl Stack {
    pub fn replace_dlss(
        &mut self,
        installed: &[Component],
        settings: &Settings,
        target: &Target,
        libraries: &Path,
    ) -> Result<Option<Replacement>, Refusal> {
        if settings.dlss == Dlss::Off {
            return Ok(None);
        }
        let Target::Program { folder, executable } = target else {
            return Err(Refusal::OfAStore);
        };
        let program = folder.join(executable.replace('\\', "/"));
        let report = inspect(&program).map_err(|_| Refusal::Unreadable)?;
        check(&report, folder)?;
        let holds_it = |component: &&Component| {
            let info = &component.info;
            info.kind == Kind::Upscaler && info.library.as_deref() == Some(FSR)
        };
        let fsr = newest(installed.iter().filter(holds_it));
        let replacement = Replacement {
            library: libraries.join(LIBRARY),
            dlss: settings.dlss,
            fsr: fsr.map(|component| component.path.clone()),
        };
        self.upscaler = fsr.filter(|_| settings.dlss != Dlss::Sgsr2).cloned();
        self.dlss = settings.dlss;
        self.identity = Some(Identity::Nvidia);
        Ok(Some(replacement))
    }
}

fn check(report: &GameReport, root: &Path) -> Result<(), Refusal> {
    let elsewhere = anti_cheats_in(root).ok_or(Refusal::Unsure)?;
    if !report.anti_cheats.is_empty() || !elsewhere.is_empty() {
        return Err(Refusal::AntiCheat);
    }
    if report.pe.arch != Arch::X64 {
        return Err(Refusal::Not64Bit);
    }
    is_offered(root).then_some(()).ok_or(Refusal::NotOffered)
}

pub(crate) const CHOICE: &str = "DIRECTEC_UPSCALER";
pub(crate) const MODULES: [&str; 2] = ["nvngx", "_nvngx"];

pub(crate) fn name(dlss: Dlss) -> Option<&'static str> {
    match dlss {
        Dlss::Off => None,
        Dlss::Sgsr2 => Some("sgsr2"),
        Dlss::Fsr31 => Some("fsr31"),
        Dlss::Fsr4 => Some("fsr4"),
    }
}

impl Replacement {
    pub fn place(&self, prefix: &Path) -> io::Result<()> {
        let system = prefix.join(SYSTEM);
        fs::create_dir_all(&system)?;
        for name in NAMES {
            let path = system.join(name);
            remove_if_present(&path)?;
            fs::copy(&self.library, &path)?;
        }
        if let Some(fsr) = &self.fsr {
            let companions = prefix.join(COMPANIONS);
            if let Some(parent) = companions.parent() {
                fs::create_dir_all(parent)?;
            }
            replace_link(fsr, &companions)?;
        }
        remove_if_present(&prefix.join(ANSWERED))?;
        choose(prefix, self.dlss)?;
        change_registry(prefix, |registry| {
            let folder = Value::String("C:\\windows\\system32".into());
            registry.set(CORE.0, CORE.1, &folder);
            for key in UNSIGNED_KEYS {
                registry.set(key, UNSIGNED, &Value::Binary(vec![1]));
            }
        })
    }

    pub fn withdraw(prefix: &Path) -> io::Result<()> {
        let system = prefix.join(SYSTEM);
        if !NAMES.iter().any(|name| system.join(name).exists()) {
            return Ok(());
        }
        change_registry(prefix, |registry| {
            registry.remove(CORE.0, CORE.1);
            for key in UNSIGNED_KEYS {
                registry.remove(key, UNSIGNED);
            }
        })?;
        for name in NAMES {
            remove_if_present(&system.join(name))?;
        }
        Ok(())
    }
}

pub fn choose(prefix: &Path, dlss: Dlss) -> io::Result<()> {
    let Some(name) = name(dlss) else {
        return Ok(());
    };
    let path = prefix.join(WANTED);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let new = path.with_extension("new");
    fs::write(&new, name)?;
    fs::rename(new, path)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Answered {
    pub choice: String,
    pub model: String,
    pub direct3d: u32,
}

pub fn answered(prefix: &Path) -> Option<Answered> {
    let text = fs::read_to_string(prefix.join(ANSWERED)).ok()?;
    let mut words = text.split_whitespace();
    let mut word = || words.next().map(str::to_owned);
    Some(Answered {
        choice: word()?,
        model: word()?,
        direct3d: word()?.parse().ok()?,
    })
}

fn change_registry(prefix: &Path, change: impl FnOnce(&mut RegistryFile)) -> io::Result<()> {
    let path = prefix.join("system.reg");
    let mut registry = RegistryFile::load(&path)?;
    let before = registry.to_text();
    change(&mut registry);
    if registry.to_text() == before {
        return Ok(());
    }
    registry.save(&path)
}

fn recorded(prefix: &Path) -> io::Result<Vec<PathBuf>> {
    match fs::read(prefix.join(RECORD)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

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

fn record(prefix: &Path, files: &[PathBuf]) -> io::Result<()> {
    let mut file = File::create(prefix.join(RECORD))?;
    file.write_all(&serde_json::to_vec(files)?)?;
    file.sync_all()
}

fn is_offered(root: &Path) -> bool {
    let mut left = MAX_ENTRIES;
    let mut level = vec![root.to_path_buf()];
    for _ in 0..MAX_DEPTH {
        let mut next = Vec::new();
        for folder in level {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                if left == 0 {
                    return false;
                }
                left -= 1;
                match entry.file_type() {
                    Ok(kind)
                        if kind.is_file()
                            && entry.file_name().eq_ignore_ascii_case(OF_THE_GAME) =>
                    {
                        return true;
                    }
                    Ok(kind) if kind.is_dir() => next.push(entry.path()),
                    _ => {}
                }
            }
        }
        level = next;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::select::tests::component;
    use directec_auto_profiler::{AntiCheat, GpuFamily};
    use tempfile::TempDir;

    struct Fixture {
        directory: TempDir,
        installed: Vec<Component>,
        settings: Settings,
    }

    const EXECUTABLE: &str = "Game\\Binaries\\Win64\\Game.exe";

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
        for folder in [
            "game/Game/Binaries/Win64",
            "game/Engine/NVIDIA/Win64",
            "fsr",
            "lib",
            "prefix",
        ] {
            fs::create_dir_all(at(folder)).unwrap();
        }
        let program = image(b".text\0\0\0");
        fs::write(at("game/Game/Binaries/Win64/Game.exe"), program).unwrap();
        fs::write(at("game/Engine/NVIDIA/Win64/NVNGX_dlss.dll"), b"dlss").unwrap();
        fs::write(at("lib").join(LIBRARY), b"ours").unwrap();
        let mut fsr = component(Kind::Upscaler, "fsr-2.4.0", false);
        fsr.info.library = Some(FSR.into());
        fsr.path = at("fsr");
        let mut optiscaler = component(Kind::Upscaler, "optiscaler-9", false);
        optiscaler.info.library = Some("OptiScaler.dll".into());
        let wine = component(Kind::Wine, "wine", false);
        Fixture {
            directory,
            installed: vec![wine, optiscaler, fsr],
            settings: Settings {
                dlss: Dlss::Fsr31,
                ..Settings::default()
            },
        }
    }

    impl Fixture {
        fn at(&self, path: &str) -> PathBuf {
            self.directory.path().join(path)
        }

        fn replace(&self) -> (Result<Option<Replacement>, Refusal>, Stack) {
            let family = GpuFamily::Adreno8xx;
            let mut stack = Stack::select(&self.installed, &self.settings, family).unwrap();
            let target = Target::Program {
                folder: self.at("game"),
                executable: EXECUTABLE.into(),
            };
            let result =
                stack.replace_dlss(&self.installed, &self.settings, &target, &self.at("lib"));
            (result, stack)
        }

        fn refusal(&self) -> Option<Refusal> {
            let (result, stack) = self.replace();
            assert!(result.is_ok() || (stack.identity.is_none() && stack.dlss == Dlss::Off));
            result.err()
        }
    }

    #[test]
    fn windows_has_it_only_as_long_as_it_is_wanted() {
        let mut f = fixture();
        f.settings.dlss = Dlss::Sgsr2;
        let (result, stack) = f.replace();
        assert_eq!(stack.identity, Some(Identity::Nvidia));
        assert!(stack.upscaler.is_none());
        let replacement = result.unwrap().unwrap();
        let prefix = f.at("prefix");
        let empty = "WINE REGISTRY Version 2\n\n#arch=win64\n\n[Software\\\\Else] 1\n\"a\"=\"b\"\n";
        fs::write(prefix.join("system.reg"), empty).unwrap();
        for _ in 0..2 {
            replacement.place(&prefix).unwrap();
        }
        for name in NAMES {
            assert_eq!(fs::read(prefix.join(SYSTEM).join(name)).unwrap(), b"ours");
        }
        let registry = || fs::read_to_string(prefix.join("system.reg")).unwrap();
        assert!(registry().contains("\"FullPath\"=\"C:\\\\windows\\\\system32\""));
        assert_eq!(
            registry()
                .matches(&format!("\"{UNSIGNED}\"=hex:01"))
                .count(),
            2
        );

        Replacement::withdraw(&prefix).unwrap();
        assert!(!registry().contains("FullPath") && !registry().contains(UNSIGNED));
        assert!(registry().contains("\"a\"=\"b\""));
        assert!(NAMES
            .iter()
            .all(|name| !prefix.join(SYSTEM).join(name).exists()));
        Replacement::withdraw(&prefix).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn the_library_of_amd_stays_in_its_package() {
        let f = fixture();
        let (result, stack) = f.replace();
        assert_eq!(stack.upscaler.unwrap().id, "fsr-2.4.0");
        result.unwrap().unwrap().place(&f.at("prefix")).unwrap();
        let companions = f.at("prefix").join(COMPANIONS);
        assert_eq!(fs::read_link(companions).unwrap(), f.at("fsr"));
        let folder = fs::read_dir(f.at("game/Game/Binaries/Win64")).unwrap();
        assert_eq!(folder.count(), 1);
    }

    #[test]
    fn fsr_is_only_the_library_of_amd() {
        let mut f = fixture();
        f.installed.pop();
        let (result, stack) = f.replace();
        assert_eq!(result.unwrap().unwrap().fsr, None);
        assert!(stack.upscaler.is_none());
        f.settings.dlss = Dlss::Sgsr2;
        assert_eq!(f.refusal(), None);
        f.settings.dlss = Dlss::Off;
        assert_eq!(f.replace().0, Ok(None));
    }

    #[test]
    fn the_model_changes_while_the_game_runs() {
        let mut f = fixture();
        f.settings.dlss = Dlss::Sgsr2;
        let prefix = f.at("prefix");
        fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
        let wanted = || fs::read_to_string(prefix.join(WANTED)).unwrap();
        let replacement = f.replace().0.unwrap().unwrap();
        assert_eq!(replacement.fsr, Some(f.at("fsr")));
        replacement.place(&prefix).unwrap();
        assert_eq!((wanted().as_str(), answered(&prefix)), ("sgsr2", None));

        choose(&prefix, Dlss::Fsr4).unwrap();
        assert_eq!(wanted(), "fsr4");
        fs::write(prefix.join(ANSWERED), "fsr4 fsr31 12").unwrap();
        let expected = Answered {
            choice: "fsr4".into(),
            model: "fsr31".into(),
            direct3d: 12,
        };
        assert_eq!(answered(&prefix), Some(expected));
        fs::write(prefix.join(ANSWERED), "fsr4 ").unwrap();
        assert_eq!(answered(&prefix), None);
        replacement.place(&prefix).unwrap();
        assert_eq!((wanted().as_str(), answered(&prefix)), ("sgsr2", None));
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
    fn it_is_refused_where_it_cannot_or_must_not_work() {
        let f = fixture();
        let program = f.at("game/Game/Binaries/Win64/Game.exe");
        let mut report = inspect(&program).unwrap();
        let root = f.at("game");
        assert_eq!(check(&report, &root), Ok(()));
        report.anti_cheats.insert(AntiCheat::EasyAntiCheat);
        assert_eq!(check(&report, &root), Err(Refusal::AntiCheat));
        report.anti_cheats.clear();
        let service = f.at("game/EasyAntiCheat");
        fs::create_dir(&service).unwrap();
        fs::write(service.join("EasyAntiCheat_EOS_Setup.exe"), b"").unwrap();
        assert!(report.anti_cheats.is_empty());
        assert_eq!(check(&report, &root), Err(Refusal::AntiCheat));
        assert_eq!(f.refusal(), Some(Refusal::AntiCheat));
        fs::remove_dir_all(service).unwrap();
        report.pe.arch = Arch::X86;
        assert_eq!(check(&report, &root), Err(Refusal::Not64Bit));
        fs::remove_file(f.at("game/Engine/NVIDIA/Win64/NVNGX_dlss.dll")).unwrap();
        assert_eq!(f.refusal(), Some(Refusal::NotOffered));
    }
}

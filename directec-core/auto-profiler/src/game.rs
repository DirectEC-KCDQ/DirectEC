// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::pe::{is_installer_package, Arch, PeError, PeInfo};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GraphicsApi {
    Ddraw,
    D3d8,
    D3d9,
    D3d10,
    D3d11,
    D3d12,
    Opengl,
    Vulkan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    Unity,
    UnrealLegacy,
    Unreal,
    Source,
    CryEngine,
    Creation,
    ReEngine,
    MtFramework,
    Godot,
    GameMaker,
    Chromium,
    Xna,
    Renpy,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AntiCheat {
    EasyAntiCheat,
    BattlEye,
    TencentAce,
    Vanguard,
    Ricochet,
    NProtect,
    XignCode,
    Denuvo,
}

impl AntiCheat {
    pub fn needs_kernel_driver(self) -> bool {
        matches!(
            self,
            Self::TencentAce | Self::Vanguard | Self::Ricochet | Self::NProtect | Self::XignCode
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameReport {
    pub executable: String,
    pub fingerprint: String,
    pub pe: PeInfo,
    pub apis: BTreeSet<GraphicsApi>,
    pub engine: Engine,
    #[serde(default)]
    pub schedule_i: bool,
    pub anti_cheats: BTreeSet<AntiCheat>,
    #[serde(default)]
    pub enabled_for_linux: BTreeSet<AntiCheat>,
    pub uses_steam: bool,
    pub uses_wmv: bool,
    pub redistributables: BTreeSet<String>,
    #[serde(default)]
    pub needed_modules: BTreeSet<String>,
    #[serde(default)]
    pub libraries: BTreeSet<String>,
}

const MAX_DEPTH: usize = 4;
const MAX_ENTRIES: usize = 6_000;
const WHOLE_DEPTH: usize = 32;
const WHOLE_ENTRIES: usize = 200_000;

struct Listing {
    files: Vec<String>,
    directories: Vec<String>,
    shipping: Option<PathBuf>,
    max_depth: usize,
    max_entries: usize,
    is_whole: bool,
}

impl Listing {
    fn scan(root: &Path, max_depth: usize, max_entries: usize) -> Self {
        let mut listing = Self {
            files: Vec::new(),
            directories: Vec::new(),
            shipping: None,
            max_depth,
            max_entries,
            is_whole: true,
        };
        listing.visit(root, "", 0);
        listing
    }

    fn visit(&mut self, directory: &Path, prefix: &str, depth: usize) {
        let Ok(entries) = fs::read_dir(directory) else {
            self.is_whole = false;
            return;
        };
        let mut children = Vec::new();
        for entry in entries {
            let Ok(entry) = entry else {
                self.is_whole = false;
                continue;
            };
            if self.files.len() + self.directories.len() >= self.max_entries {
                self.is_whole = false;
                return;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let relative = format!("{prefix}{name}");
            match entry.file_type() {
                Ok(t) if t.is_dir() => {
                    self.directories.push(relative.clone());
                    children.push((entry.path(), relative));
                }
                Ok(t) if t.is_file() => {
                    let is_shipping =
                        relative.contains("/binaries/win") && relative.ends_with("-shipping.exe");
                    if is_shipping && self.shipping.is_none() {
                        self.shipping = Some(entry.path());
                    }
                    self.files.push(relative);
                }
                _ => {}
            }
        }
        if depth + 1 >= self.max_depth {
            self.is_whole &= children.is_empty();
        } else {
            for (path, relative) in children {
                self.visit(&path, &format!("{relative}/"), depth + 1);
            }
        }
    }

    fn file(&self, name: &str) -> bool {
        self.files
            .iter()
            .any(|f| f.rsplit('/').next() == Some(name))
    }

    fn file_ending(&self, suffix: &str) -> bool {
        self.files.iter().any(|f| f.ends_with(suffix))
    }

    fn directory(&self, name: &str) -> bool {
        self.directories
            .iter()
            .any(|d| d.rsplit('/').next() == Some(name))
    }

    fn any_containing(&self, needle: &str) -> bool {
        self.files
            .iter()
            .chain(&self.directories)
            .any(|p| p.contains(needle))
    }
}

pub fn anti_cheats_in(root: &Path) -> Option<BTreeSet<AntiCheat>> {
    let listing = Listing::scan(root, WHOLE_DEPTH, WHOLE_ENTRIES);
    let found = detect_anti_cheats(&listing, &BTreeSet::new());
    (listing.is_whole || !found.is_empty()).then_some(found)
}

pub fn inspect(executable: &Path) -> Result<GameReport, PeError> {
    let pe = match PeInfo::read(executable) {
        Err(PeError::NotPe) if is_installer_package(executable)? => PeInfo::of_windows_installer(),
        other => other?,
    };
    let name = executable
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let folder = executable.parent().unwrap_or(Path::new("."));
    let dungeons = match name.as_str() {
        "dungeons-wingdk-shipping.exe" => folder.ancestors().nth(3),
        "dungeons.exe" => Some(folder),
        _ => None,
    }
    .filter(|root| {
        let shipping = root.join("Dungeons/Binaries/WinGDK/Dungeons-WinGDK-Shipping.exe");
        shipping.is_file()
            && (executable == shipping || executable == root.join("Dungeons.exe"))
            && File::open(root.join("MicrosoftGame.config")).is_ok_and(|config| {
                let mut text = String::new();
                config.take(262145).read_to_string(&mut text).is_ok()
                    && text.len() <= 262144
                    && text.contains("AppMinecraftDungeonsIIShipping")
            })
    });
    let root = match folder.to_string_lossy().to_ascii_lowercase() {
        f if f.ends_with("binaries/win64")
            || f.ends_with("binaries\\win64")
            || f.ends_with("binaries/win32")
            || f.ends_with("binaries\\win32") =>
        {
            folder.ancestors().nth(3).unwrap_or(folder)
        }
        _ => folder,
    };
    let listing = Listing::scan(root, MAX_DEPTH, MAX_ENTRIES);

    let mut modules: BTreeSet<String> = pe.imports.iter().cloned().collect();
    let real = listing.shipping.as_deref().filter(|_| folder == root);
    if let Some(game) = real.and_then(|path| PeInfo::read(path).ok()) {
        modules.extend(game.imports);
    }
    let folder = real.and_then(Path::parent).unwrap_or(folder);
    if let Ok(entries) = fs::read_dir(folder) {
        for entry in entries.flatten().take(400) {
            let path = entry.path();
            let is_dll = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("dll"));
            if is_dll {
                if let Ok(dll) = PeInfo::read(&path) {
                    if dll.arch == pe.arch {
                        modules.extend(dll.imports);
                    }
                }
            }
        }
    }

    let engine = detect_engine(&name, &pe, &listing);
    let schedule_i = engine == Engine::Unity
        && name == "schedule i.exe"
        && File::open(folder.join("Schedule I_Data/app.info")).is_ok_and(|file| {
            let mut info = String::new();
            file.take(257).read_to_string(&mut info).is_ok()
                && info.len() <= 256
                && info
                    .trim_start_matches('\u{feff}')
                    .lines()
                    .map(str::trim)
                    .eq(["TVGS", "Schedule I"])
        });
    let apis = if schedule_i {
        BTreeSet::from([GraphicsApi::D3d11])
    } else {
        detect_apis(&modules, engine, &listing)
    };
    if let Some(root) = dungeons {
        if !root
            .join("Dungeons/Binaries/WinGDK/xgameruntime.dll")
            .is_file()
        {
            modules.insert("xgameruntime.dll".to_owned());
        }
    }
    let libraries = modules.iter().filter(|module| !listing.file(module));
    Ok(GameReport {
        fingerprint: fingerprint(executable, &pe)?,
        anti_cheats: detect_anti_cheats(&listing, &modules),
        enabled_for_linux: detect_linux_modules(&listing),
        uses_steam: listing.file("steam_api.dll") || listing.file("steam_api64.dll"),
        uses_wmv: listing.file_ending(".wmv") || listing.file_ending(".asf"),
        redistributables: detect_redistributables(&modules),
        needed_modules: detect_needed_modules(&listing, &modules),
        libraries: libraries.cloned().collect(),
        executable: name,
        engine,
        schedule_i,
        apis,
        pe,
    })
}

fn fingerprint(path: &Path, pe: &PeInfo) -> Result<String, PeError> {
    let mut head = Vec::with_capacity(65_536);
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    file.take(65_536).read_to_end(&mut head)?;
    let mut hasher = Sha256::new();
    hasher.update(&head);
    hasher.update(size.to_le_bytes());
    hasher.update(pe.timestamp.to_le_bytes());
    hasher.update(pe.size_of_image.to_le_bytes());
    Ok(hasher.finalize()[..12]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn detect_engine(executable: &str, pe: &PeInfo, listing: &Listing) -> Engine {
    let stem = executable.trim_end_matches(".exe");
    if listing.file("unityplayer.dll") || listing.directory(&format!("{stem}_data")) {
        Engine::Unity
    } else if listing.any_containing("/binaries/win64") || executable.contains("-win64-shipping") {
        if listing.file_ending(".upk") || listing.directory("cookedpc") {
            Engine::UnrealLegacy
        } else {
            Engine::Unreal
        }
    } else if listing.file_ending(".upk")
        || (listing.directory("cookedpc") || listing.directory("cookedpcconsole"))
    {
        Engine::UnrealLegacy
    } else if listing.any_containing("re_chunk_000.pak") {
        Engine::ReEngine
    } else if listing.directory("nativepc") {
        Engine::MtFramework
    } else if listing.file("gameinfo.txt") || listing.file("vphysics.dll") {
        Engine::Source
    } else if listing.file("crysystem.dll") || listing.any_containing("cryaction") {
        Engine::CryEngine
    } else if listing.file_ending(".ba2") || listing.file_ending(".bsa") {
        Engine::Creation
    } else if listing.file("data.win") {
        Engine::GameMaker
    } else if listing.file_ending(".pck") && pe.imports.iter().any(|m| m == "opengl32.dll") {
        Engine::Godot
    } else if listing.file("nw.dll") || listing.file("icudtl.dat") {
        Engine::Chromium
    } else if listing.any_containing("microsoft.xna")
        || listing.file("fna.dll")
        || listing.file("monogame.framework.dll")
    {
        Engine::Xna
    } else if listing.directory("renpy") {
        Engine::Renpy
    } else {
        Engine::Unknown
    }
}

fn detect_apis(
    modules: &BTreeSet<String>,
    engine: Engine,
    listing: &Listing,
) -> BTreeSet<GraphicsApi> {
    let mut apis: BTreeSet<GraphicsApi> = modules
        .iter()
        .filter_map(|m| {
            Some(match m.as_str() {
                "ddraw.dll" => GraphicsApi::Ddraw,
                "d3d8.dll" => GraphicsApi::D3d8,
                "d3d9.dll" => GraphicsApi::D3d9,
                "d3d10.dll" | "d3d10_1.dll" | "d3d10core.dll" => GraphicsApi::D3d10,
                "d3d11.dll" => GraphicsApi::D3d11,
                "d3d12.dll" => GraphicsApi::D3d12,
                "opengl32.dll" => GraphicsApi::Opengl,
                "vulkan-1.dll" => GraphicsApi::Vulkan,
                m if m.starts_with("d3dx9_") => GraphicsApi::D3d9,
                m if m.starts_with("d3dx10_") => GraphicsApi::D3d10,
                m if m.starts_with("d3dx11_") => GraphicsApi::D3d11,
                _ => return None,
            })
        })
        .collect();
    if listing.directory("d3d12") || listing.file("d3d12core.dll") {
        apis.insert(GraphicsApi::D3d12);
    }
    if apis.is_empty() {
        match engine {
            Engine::Unity | Engine::Unreal | Engine::ReEngine => {
                apis.insert(GraphicsApi::D3d11);
            }
            Engine::MtFramework | Engine::UnrealLegacy | Engine::Source | Engine::Xna => {
                apis.insert(GraphicsApi::D3d9);
            }
            _ => {}
        }
    }
    apis
}

fn detect_anti_cheats(listing: &Listing, modules: &BTreeSet<String>) -> BTreeSet<AntiCheat> {
    let mut found = BTreeSet::new();
    let mut note = |present: bool, which| {
        if present {
            found.insert(which);
        }
    };
    note(
        listing.directory("easyanticheat")
            || listing.any_containing("easyanticheat_")
            || listing.any_containing("start_protected_game"),
        AntiCheat::EasyAntiCheat,
    );
    note(
        listing.directory("battleye") || listing.any_containing("beclient"),
        AntiCheat::BattlEye,
    );
    note(
        listing.directory("anticheatexpert")
            || listing.any_containing("ace-base")
            || listing.file("sguard64.exe"),
        AntiCheat::TencentAce,
    );
    note(
        listing.any_containing("vanguard") && listing.any_containing("riot"),
        AntiCheat::Vanguard,
    );
    note(
        listing.file("randgrid.sys") || listing.directory("ricochet"),
        AntiCheat::Ricochet,
    );
    note(
        listing.directory("gameguard") || listing.file("gameguard.des"),
        AntiCheat::NProtect,
    );
    note(
        listing.directory("xigncode") || listing.file("x3.xem"),
        AntiCheat::XignCode,
    );
    note(
        modules.iter().any(|m| m.starts_with("denuvo")) || listing.any_containing("denuvo"),
        AntiCheat::Denuvo,
    );
    found
}

fn detect_linux_modules(listing: &Listing) -> BTreeSet<AntiCheat> {
    let names = ["easyanticheat_x64.so", "easyanticheat_x86.so"];
    let is_enabled = names.into_iter().any(|name| listing.file(name));
    is_enabled
        .then_some(AntiCheat::EasyAntiCheat)
        .into_iter()
        .collect()
}

fn mfc_version(name: &str) -> Option<&str> {
    let version = name.strip_prefix("mfc")?.trim_end_matches('u');
    let is_number = !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit());
    is_number.then_some(version)
}

fn visual_cpp(version: &str) -> &'static str {
    match version {
        "60" | "42" => "vcrun6",
        "70" | "71" => "vcrun2003",
        "80" => "vcrun2005",
        "90" => "vcrun2008",
        "100" => "vcrun2010",
        "110" => "vcrun2012",
        "120" => "vcrun2013",
        _ => "vcrun2022",
    }
}

fn detect_needed_modules(listing: &Listing, modules: &BTreeSet<String>) -> BTreeSet<String> {
    let absent = modules.iter().filter(|module| !listing.file(module));
    absent
        .filter_map(|module| {
            let name = module.strip_suffix(".dll")?;
            if name.starts_with("d3dcsx_") {
                return Some("d3dx11");
            }
            let id = match name {
                "sdl" | "sdl2" | "sdl3" => Some(name),
                "sdl2_image" => Some("sdl2-image"),
                "sdl2_mixer" => Some("sdl2-mixer"),
                "sdl2_ttf" => Some("sdl2-ttf"),
                "sdl2_net" => Some("sdl2-net"),
                "openal32" | "soft_oal" => Some("openal"),
                "xgameruntime" => Some("xgameruntime"),
                "dstorage" | "dstoragecore" => Some("directstorage"),
                "dxcompiler" | "dxil" => Some("dxc"),
                "xaudio2_9redist" => Some("xaudio2-redist"),
                "msvbvm60" => Some("vb6"),
                "sqlite3" => Some("sqlite3"),
                "qtmlclient" => Some("quicktime72"),
                _ => None,
            };
            if id.is_some() {
                return id;
            }
            mfc_version(name)
                .filter(|version| !version.starts_with('7'))
                .map(visual_cpp)
        })
        .map(str::to_owned)
        .collect()
}

fn detect_redistributables(modules: &BTreeSet<String>) -> BTreeSet<String> {
    modules
        .iter()
        .filter_map(|module| {
            let name = module.trim_end_matches(".dll");
            let digits = |prefix: &str| {
                name.strip_prefix(prefix)
                    .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
            };
            if let Some(version) = digits("msvcr")
                .or_else(|| digits("msvcp"))
                .or_else(|| mfc_version(name))
            {
                return Some(visual_cpp(version).to_owned());
            }
            if name.starts_with("vcruntime14") {
                return Some("vcrun2022".to_owned());
            }
            let direct = ["d3dx9_", "d3dx10_", "d3dx11_", "d3dcsx_", "d3dcompiler_"]
                .iter()
                .any(|p| name.starts_with(p));
            if direct {
                return Some(name.to_owned());
            }
            match name {
                n if n.starts_with("xinput") => Some("xinput".to_owned()),
                n if n.starts_with("xaudio2_") || n.starts_with("x3daudio") => {
                    Some("xaudio".to_owned())
                }
                n if n.starts_with("xactengine") => Some("xact".to_owned()),
                "mfplat" | "mfreadwrite" | "mf" | "mfplay" => Some("mediafoundation".to_owned()),
                "quartz" | "wmvcore" | "amstream" | "devenum" => Some("directshow".to_owned()),
                "physxloader" => Some("physx".to_owned()),
                "openal32" => Some("openal".to_owned()),
                "msvbvm60" => Some("vb6".to_owned()),
                _ => None,
            }
        })
        .collect()
}

impl GameReport {
    pub fn is_32bit(&self) -> bool {
        self.pe.arch == Arch::X86
    }

    pub fn main_api(&self) -> Option<GraphicsApi> {
        use GraphicsApi::{D3d9, Opengl};
        let has_direct3d = self.apis.range(D3d9..Opengl).next().is_some();
        let mut likely = (self.apis.iter()).filter(|&&api| api != Opengl || !has_direct3d);
        likely.next_back().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::tests::synthetic;

    fn folder(files: &[(&str, &[u8])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, content) in files {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        dir
    }

    #[test]
    fn schedule_i_prefers_d3d11_only_for_the_identified_unity_game() {
        let exe = synthetic(Arch::X64, &["opengl32.dll"], b".idata\0\0");
        let dir = folder(&[
            ("Schedule I.exe", &exe),
            ("Schedule I_Data/app.info", b"TVGS\r\nSchedule I\r\n"),
        ]);
        let path = dir.path().join("Schedule I.exe");
        let game = inspect(&path).unwrap();
        assert_eq!(game.main_api(), Some(GraphicsApi::D3d11));
        let db = crate::ProfileDb::builtin().unwrap();
        let resolve = |game, player| {
            db.resolve(game, &crate::Hardware::default(), &player)
                .unwrap()
                .settings
        };
        let settings = resolve(&game, serde_json::Map::new());
        assert!(!settings.use_wined3d);
        assert_eq!(settings.dll_overrides["winmm"], "b");
        let native = resolve(
            &game,
            serde_json::from_str(r#"{"modules":{"local-winmm-x64":true}}"#).unwrap(),
        );
        assert!(!native.dll_overrides.contains_key("winmm"));
        assert_eq!(native.modules.get("local-winmm-x64"), Some(&true));
        assert_ne!(native.modules.get("local-dxgi-x64"), Some(&true));
        let choices =
            serde_json::from_str(r#"{"dll_overrides":{"WINMM.dll":"n,b","dinput8":"n"}}"#).unwrap();
        let explicit = resolve(&game, choices);
        assert_eq!(explicit.dll_overrides["WINMM.dll"], "n,b");
        assert_eq!(explicit.dll_overrides["dinput8"], "n");
        assert!(!explicit.dll_overrides.contains_key("winmm"));
        assert_eq!(
            settings.engine_arguments,
            "-force-d3d11 -screen-width 960 -screen-height 540 -screen-fullscreen 0"
        );
        let choices = serde_json::from_str(r#"{"arguments":"-force-vulkan -screen-width 1280 -screen-height 720 -screen-fullscreen 1","use_wined3d":true}"#).unwrap();
        let manual = resolve(&game, choices);
        assert!(manual.use_wined3d);
        assert!(manual.engine_arguments.is_empty());
        fs::write(dir.path().join("Schedule I_Data/app.info"), "Other").unwrap();
        let other = inspect(&path).unwrap();
        assert_eq!(other.main_api(), Some(GraphicsApi::Opengl));
        assert!(!resolve(&other, serde_json::Map::new())
            .dll_overrides
            .contains_key("winmm"));
        assert!(resolve(&other, serde_json::Map::new())
            .engine_arguments
            .is_empty());
    }

    #[test]
    fn dungeons_ii_uses_a_dynamic_runtime() {
        let pe = synthetic(Arch::X64, &["kernel32.dll"], b".idata\0\0");
        let game = "Dungeons/Binaries/WinGDK/Dungeons-WinGDK-Shipping.exe";
        let dir = folder(&[
            ("Dungeons.exe", &pe),
            (game, &pe),
            ("MicrosoftGame.config", b"AppMinecraftDungeonsIIShipping"),
        ]);
        for exe in [game, "Dungeons.exe"] {
            let report = inspect(&dir.path().join(exe)).unwrap();
            assert!(report.needed_modules.contains("xgameruntime"));
        }
        let path = dir.path().join(game);
        fs::write(path.with_file_name("xgameruntime.dll"), &pe).unwrap();
        assert!(!inspect(&path)
            .unwrap()
            .needed_modules
            .contains("xgameruntime"));
        fs::remove_file(path.with_file_name("xgameruntime.dll")).unwrap();
        fs::write(dir.path().join("MicrosoftGame.config"), "other").unwrap();
        assert!(!inspect(&path)
            .unwrap()
            .needed_modules
            .contains("xgameruntime"));
    }

    #[test]
    fn the_game_behind_the_launcher_of_unreal_is_read() {
        let launcher = synthetic(Arch::X64, &["kernel32.dll"], b".idata\0\0");
        let game = synthetic(
            Arch::X64,
            &["d3d11.dll", "SDL2.dll", "xgameruntime.dll", "libogg_64.dll"],
            b".idata\0\0",
        );
        let dir = folder(&[
            ("b1.exe", &launcher),
            ("b1/Binaries/Win64/b1-Win64-Shipping.exe", &game),
            ("b1/Binaries/Win64/D3D12/D3D12Core.dll", b""),
            ("Engine/Binaries/ThirdParty/libogg_64.dll", b""),
        ]);
        let report = inspect(&dir.path().join("b1.exe")).unwrap();
        assert_eq!(report.engine, Engine::Unreal);
        assert_eq!(report.main_api(), Some(GraphicsApi::D3d12));
        let needed: Vec<_> = report.needed_modules.iter().collect();
        assert_eq!(needed, ["sdl2", "xgameruntime"]);
        assert!(report.libraries.contains("sdl2.dll"));
        assert!(!report.libraries.contains("libogg_64.dll"));
    }

    #[test]
    fn opengl_is_only_the_main_api_without_a_recent_direct3d() {
        for (imports, main) in [
            (
                &["opengl32.dll", "d3d11.dll", "d3d12.dll"][..],
                GraphicsApi::D3d12,
            ),
            (&["opengl32.dll", "d3d9.dll"], GraphicsApi::D3d9),
            (&["opengl32.dll", "ddraw.dll"], GraphicsApi::Opengl),
            (&["opengl32.dll"], GraphicsApi::Opengl),
            (&["vulkan-1.dll", "d3d11.dll"], GraphicsApi::Vulkan),
        ] {
            let exe = synthetic(Arch::X64, imports, b".idata\0\0");
            let dir = folder(&[("game.exe", &exe)]);
            let report = inspect(&dir.path().join("game.exe")).unwrap();
            assert_eq!(report.main_api(), Some(main), "{imports:?}");
        }
    }

    #[test]
    fn a_package_of_windows_installer_can_be_started() {
        let mut package = vec![0; 600];
        package[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
        let dir = folder(&[
            ("EpicInstaller.msi", &package),
            ("letter.doc", &package),
            ("false.msi", b"hello"),
        ]);
        let report = inspect(&dir.path().join("EpicInstaller.msi")).unwrap();
        assert!(!report.is_32bit());
        assert_eq!(report.main_api(), None);
        assert_eq!(report.fingerprint.len(), 24);
        for name in ["letter.doc", "false.msi"] {
            let error = inspect(&dir.path().join(name)).unwrap_err();
            assert!(matches!(error, PeError::NotPe), "{name}: {error}");
        }
    }

    #[test]
    fn an_mt_framework_game_is_described_completely() {
        let exe = synthetic(
            Arch::X86,
            &[
                "d3d9.dll",
                "d3dx9_43.dll",
                "XINPUT1_3.dll",
                "MSVCR100.dll",
                "steam_api.dll",
            ],
            b".idata\0\0",
        );
        let dir = folder(&[
            ("DevilMayCry4SpecialEdition.exe", &exe),
            ("steam_api.dll", b""),
            ("nativePC/movie/op.wmv", b""),
        ]);
        let report = inspect(&dir.path().join("DevilMayCry4SpecialEdition.exe")).unwrap();
        assert!(report.is_32bit() && report.uses_steam && report.uses_wmv);
        assert_eq!(report.engine, Engine::MtFramework);
        assert_eq!(report.main_api(), Some(GraphicsApi::D3d9));
        assert_eq!(
            report.redistributables.iter().collect::<Vec<_>>(),
            ["d3dx9_43", "vcrun2010", "xinput"]
        );
        assert!(report.anti_cheats.is_empty());
    }

    #[test]
    fn libraries_that_wine_lacks_are_needed_unless_the_game_has_them() {
        let imports = [
            "mfc100u.dll",
            "mfc42.dll",
            "mfc71.dll",
            "msvcr120.dll",
            "d3dcsx_43.dll",
            "mfcgame.dll",
            "MSVBVM60.DLL",
        ];
        let exe = synthetic(Arch::X86, &imports, b".idata\0\0");
        let dir = folder(&[("game.exe", &exe), ("mfc42.dll", b"")]);
        let report = inspect(&dir.path().join("game.exe")).unwrap();
        let needed: Vec<_> = report.needed_modules.iter().collect();
        assert_eq!(needed, ["d3dx11", "vb6", "vcrun2010"]);
        for name in ["vcrun6", "vcrun2003", "vcrun2013", "d3dcsx_43", "vb6"] {
            assert!(report.redistributables.contains(name), "{name}");
        }
    }

    #[test]
    fn an_api_loaded_by_a_neighbouring_dll_is_found() {
        let exe = synthetic(Arch::X64, &["kernel32.dll"], b".idata\0\0");
        let renderer = synthetic(Arch::X64, &["d3d12.dll", "dxgi.dll"], b".idata\0\0");
        let foreign = synthetic(Arch::X86, &["ddraw.dll"], b".idata\0\0");
        let dir = folder(&[
            ("game.exe", &exe),
            ("renderer.dll", &renderer),
            ("legacy32.dll", &foreign),
        ]);
        let report = inspect(&dir.path().join("game.exe")).unwrap();
        assert_eq!(report.apis, BTreeSet::from([GraphicsApi::D3d12]));
    }

    #[test]
    fn an_unreal_game_is_scanned_from_its_real_root() {
        let exe = synthetic(Arch::X64, &["kernel32.dll"], b".idata\0\0");
        let dir = folder(&[
            ("Game/Binaries/Win64/Game-Win64-Shipping.exe", &exe),
            ("EasyAntiCheat/settings.json", b"{}"),
            ("Game/Content/Paks/a.pak", b""),
        ]);
        let report = inspect(
            &dir.path()
                .join("Game/Binaries/Win64/Game-Win64-Shipping.exe"),
        )
        .unwrap();
        assert_eq!(report.engine, Engine::Unreal);
        assert!(report.anti_cheats.contains(&AntiCheat::EasyAntiCheat));
        assert!(!AntiCheat::EasyAntiCheat.needs_kernel_driver());
        assert!(AntiCheat::Vanguard.needs_kernel_driver());
        assert!(report.enabled_for_linux.is_empty());
    }

    #[test]
    fn an_anti_cheat_far_from_the_executable_is_found_or_unknown() {
        let exe = synthetic(Arch::X64, &["kernel32.dll"], b".idata\0\0");
        let game = folder(&[
            ("bin/x64/Game.exe", &exe),
            ("EasyAntiCheat/EasyAntiCheat_EOS_Setup.exe", b""),
        ]);
        let near = inspect(&game.path().join("bin/x64/Game.exe")).unwrap();
        assert!(near.anti_cheats.is_empty());
        let expected = BTreeSet::from([AntiCheat::EasyAntiCheat]);
        assert_eq!(anti_cheats_in(game.path()), Some(expected));
        assert_eq!(
            anti_cheats_in(&game.path().join("bin")),
            Some(BTreeSet::new())
        );
        assert_eq!(anti_cheats_in(&game.path().join("missing")), None);
        assert!(!Listing::scan(game.path(), 2, 100).is_whole);
        assert!(!Listing::scan(game.path(), 9, 3).is_whole);
        assert!(Listing::scan(game.path(), 9, 100).is_whole);
    }

    #[test]
    fn a_studio_can_enable_its_anti_cheat_for_linux() {
        let exe = synthetic(Arch::X64, &["kernel32.dll"], b".idata\0\0");
        let dir = folder(&[
            ("game.exe", &exe),
            ("Plugins/EasyAntiCheat_x64.dll", b""),
            ("Plugins/easyanticheat_x64.so", b""),
        ]);
        let report = inspect(&dir.path().join("game.exe")).unwrap();
        let expected = BTreeSet::from([AntiCheat::EasyAntiCheat]);
        assert_eq!(report.anti_cheats, expected);
        assert_eq!(report.enabled_for_linux, expected);
    }

    #[test]
    fn the_fingerprint_depends_on_the_build() {
        let a = synthetic(Arch::X64, &["a.dll"], b".idata\0\0");
        let b = synthetic(Arch::X64, &["b.dll"], b".idata\0\0");
        let dir = folder(&[("a.exe", &a), ("copy.exe", &a), ("b.exe", &b)]);
        let print = |n: &str| inspect(&dir.path().join(n)).unwrap().fingerprint;
        assert_eq!(print("a.exe"), print("copy.exe"));
        assert_ne!(print("a.exe"), print("b.exe"));
        assert_eq!(print("a.exe").len(), 24);
    }
}

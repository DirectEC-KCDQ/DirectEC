// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use crate::environment::{self, Env};
use crate::layout::Layout;
use crate::prefix::HOME;
use directec_auto_profiler::{PowerMode, Settings, TranslationPreset, Translator, Tristate};
use directec_components::{Component, Kind};
use directec_direct_debug::Verbosity;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Installed components selected for a launch.
#[derive(Debug, Clone)]
pub struct Stack {
    pub wine: Component,
    pub dxvk: Option<Component>,
    pub vkd3d: Option<Component>,
    pub d7vk: Option<Component>,
    pub fex: Option<Component>,
    pub wowbox64: Option<Component>,
    pub box64ec: Option<Component>,
    /// `None` uses the driver of the phone.
    pub gpu_driver: Option<Component>,
    pub runtime_libs: Option<Component>,
    /// Only with the files of the modules that were chosen.
    pub modules: Vec<Component>,
    /// Shared by every game: Wine is told where it is.
    pub mono: Option<Component>,
    /// Answers for DLSS, once the game is known to accept it.
    pub upscaler: Option<Component>,
}

impl Stack {
    /// Components whose files are visible in `system32` / `syswow64`.
    pub fn overlays(&self, settings: &Settings) -> Vec<&Component> {
        let direct3d = [&self.dxvk, &self.vkd3d, &self.d7vk];
        let translators = [&self.fex, &self.wowbox64, &self.box64ec];
        translators
            .into_iter()
            .chain(direct3d.into_iter().filter(|_| !settings.use_wined3d))
            .flatten()
            .chain(&self.modules)
            .collect()
    }

    /// What a launch really uses, among what was selected for it.
    pub fn used(&self, settings: &Settings) -> Vec<&Component> {
        let box32 = uses_box64(settings.translator32, &self.fex, &self.wowbox64);
        let box64 = uses_box64(settings.translator64, &self.fex, &self.box64ec);
        let is_used = |component: &&Component| match component.info.kind {
            Kind::Fex => !(box32 && box64),
            Kind::Wowbox64 => box32,
            Kind::Box64ec => box64,
            _ => true,
        };
        let others = [
            &self.gpu_driver,
            &self.runtime_libs,
            &self.mono,
            &self.upscaler,
        ];
        std::iter::once(&self.wine)
            .chain(others.into_iter().flatten())
            .chain(self.overlays(settings).into_iter().filter(is_used))
            .collect()
    }

    /// The folder of Mono, as Windows sees it.
    pub(crate) fn mono_folder(&self) -> Option<String> {
        let mono = self.mono.as_ref()?;
        let library = mono.path.join(mono.info.library.as_ref()?);
        let folder = library.parent()?.parent()?;
        Some(format!("Z:{}", text(folder).replace('/', "\\")))
    }
}

/// What the Steam client shows first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SteamPage {
    Downloads,
    Store,
}

impl SteamPage {
    fn address(self) -> &'static str {
        match self {
            Self::Downloads => "steam://open/downloads",
            Self::Store => "steam://store/",
        }
    }
}

/// A game of the Epic Games launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpicGame {
    /// As the launcher calls it: three names separated by colons.
    pub id: String,
    /// Where it is for Windows.
    pub folder: String,
}

impl EpicGame {
    /// The launcher starts the game without showing itself.
    fn address(&self) -> String {
        let mut id = String::new();
        for byte in self.id.bytes() {
            if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) {
                id.push(byte.into());
            } else {
                id.push_str(&format!("%{byte:02X}"));
            }
        }
        format!("com.epicgames.launcher://apps/{id}?action=launch&silent=true")
    }
}

/// What to start inside the prefix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Target {
    /// Any program, with its folder reachable as drive `G:`.
    Program { folder: PathBuf, executable: String },
    /// An installer: `.msi` packages go through `msiexec`.
    Installer { path: PathBuf },
    /// The Windows Steam client installed in the prefix.
    Steam {
        big_picture: bool,
        app_id: Option<u32>,
        #[serde(default)]
        page: Option<SteamPage>,
    },
    /// Asks the running Steam client to finish its work, then to end.
    SteamExit,
    /// The Epic Games launcher installed in the prefix, or one of its games.
    Epic {
        #[serde(default)]
        game: Option<EpicGame>,
    },
    /// The task manager of Windows, beside the program that runs.
    TaskManager,
    /// Prefix creation and updates.
    Boot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub environment: Env,
    pub working_directory: PathBuf,
    /// File installed as `libwow64fex.dll`, for the 32-bit programs.
    pub translator32: String,
    /// File installed as `libarm64ecfex.dll`, for the 64-bit programs.
    pub translator64: String,
    pub power: PowerMode,
}

const LINKER: &str = "/system/bin/linker64";
/// The page file is used while less than this percentage of the memory is available. Before
/// that it would only cost writes, and Android starts to close applications well after.
const PAGEFILE_THRESHOLD: u32 = 25;
const STEAM: &str = "C:\\Program Files (x86)\\Steam\\steam.exe";
const EPIC: &str =
    "C:\\Program Files\\Epic Games\\Launcher\\Portal\\Binaries\\Win64\\EpicGamesLauncher.exe";

/// Splits a command line the way Windows programs do: double quotes group,
/// `\"` is a literal quote.
pub fn split_arguments(text: &str) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'"') => {
                chars.next();
                current.push('"');
                started = true;
            }
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    arguments.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        arguments.push(current);
    }
    arguments
}

/// A plan always describes the phone, including when it is computed by the
/// tests of a Windows host.
pub(crate) fn text(path: &Path) -> String {
    let path = path.to_string_lossy();
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.into_owned()
    }
}

fn join(paths: &[PathBuf]) -> String {
    paths.iter().map(|p| text(p)).collect::<Vec<_>>().join(":")
}

fn uses_box64(choice: Translator, fex: &Option<Component>, box64: &Option<Component>) -> bool {
    match choice {
        Translator::Box64 => box64.is_some(),
        Translator::Fex | Translator::Auto => fex.is_none() && box64.is_some(),
    }
}

/// Computes the complete launch command. Nothing is executed or written.
pub fn plan(
    layout: &Layout,
    stack: &Stack,
    settings: &Settings,
    prefix: &Path,
    fingerprint: &str,
    target: &Target,
) -> LaunchPlan {
    let wine_root = &stack.wine.path;
    let wine_lib = wine_root.join("lib");
    let wine_unix = wine_lib.join("wine/aarch64-unix");
    let cache = layout.cache(fingerprint);
    let mut env = Env::new();

    // Host side.
    let mut libraries = vec![layout.shims()];
    if let Some(libs) = &stack.runtime_libs {
        libraries.push(libs.path.join("lib"));
    }
    libraries.push(wine_lib.clone());
    libraries.push(layout.native_libs.clone());
    let host = [
        ("HOME", text(&prefix.join(HOME))),
        ("TMPDIR", text(&layout.tmp())),
        ("XDG_RUNTIME_DIR", text(&layout.run())),
        ("XDG_CACHE_HOME", text(&cache)),
        ("WAYLAND_DISPLAY", "wayland-0".into()),
        ("LANG", "C.UTF-8".into()),
        ("LD_LIBRARY_PATH", join(&libraries)),
        (
            "LD_PRELOAD",
            text(&layout.native_libs.join("libdirectec_trampoline.so")),
        ),
        ("DIRECTEC_ROOT", text(&layout.files)),
        (
            "PATH",
            format!("{}:/system/bin", text(&wine_root.join("bin"))),
        ),
        ("XKB_CONFIG_ROOT", text(&wine_root.join("share/X11/xkb"))),
    ];
    env.extend(host.map(|(k, v)| (k.to_owned(), v)));
    if !settings.language.is_empty() {
        // Read by Wine only: the C library of Android ignores it.
        env.insert("LC_ALL".into(), settings.language.clone());
    }
    if let Some(libs) = &stack.runtime_libs {
        env.insert("FONTCONFIG_PATH".into(), text(&libs.path.join("etc/fonts")));
    }

    // Wine.
    let verbosity = if settings.direct_debug {
        Verbosity::Detailed
    } else {
        Verbosity::Essential
    };
    let wine = [
        ("WINEPREFIX", text(prefix)),
        ("WINELOADER", text(&wine_unix.join("wine"))),
        ("WINESERVER", text(&wine_root.join("bin/wineserver"))),
        ("WINEDEBUG", verbosity.winedebug().into()),
        ("WINE_LARGE_ADDRESS_AWARE", "1".into()),
        // Threads wait for each other without the server: see the patches of Wine.
        ("WINEFSYNC", "1".into()),
        // Images smaller than the screen are enlarged by the display, for nothing. Proton
        // would draw them again, and does not know the size to give them under Wayland.
        ("WINE_DISABLE_FULLSCREEN_HACK", "1".into()),
    ];
    env.extend(wine.map(|(k, v)| (k.to_owned(), v)));
    let unix_overlays: Vec<PathBuf> = stack
        .overlays(settings)
        .into_iter()
        .filter(|c| c.path.join("aarch64-unix").exists())
        .map(|c| c.path.clone())
        .collect();
    let mut dll_path = unix_overlays;
    dll_path.push(wine_lib.join("wine"));
    env.insert("WINEDLLPATH".into(), join(&dll_path));
    // Wine starts Windows with its own libraries: see [`crate::Prefix::update`].
    let modules = match target {
        Target::Boot => &[][..],
        _ => &stack.modules,
    };
    env.insert(
        "WINEDLLOVERRIDES".into(),
        overrides(stack, modules, settings),
    );
    // Applied by the trampoline.
    match settings.force_ssbs {
        Tristate::On => env.insert("DIRECTEC_SSBS".into(), "1".into()),
        Tristate::Off => env.insert("DIRECTEC_SSBS".into(), "0".into()),
        Tristate::Auto => None,
    };

    // CPU translation.
    let box32 = uses_box64(settings.translator32, &stack.fex, &stack.wowbox64);
    let box64 = uses_box64(settings.translator64, &stack.fex, &stack.box64ec);
    let translated = cache.join("cpu");
    if box32 || box64 {
        environment::box64(
            settings.translation_preset,
            &text(&translated.join("box64")),
            &mut env,
        );
    }
    if !(box32 && box64) {
        environment::fex(
            settings.translation_preset,
            &text(&translated.join("fex")),
            &mut env,
        );
    }
    let translator32 = if box32 {
        "wowbox64.dll"
    } else {
        "libwow64fex.dll"
    };
    let translator64 = if box64 {
        "box64ec.dll"
    } else {
        "libarm64ecfex.dll"
    };
    // Only read by the Wine of Hangover: the others load the names given in `prefix`.
    env.insert("HODLL".into(), translator32.into());

    environment::graphics(settings, &text(&cache.join("gpu")), &mut env);
    if settings.shader_delivery {
        env.insert("DIRECTEC_SHADERS".into(), text(&cache.join("shaders")));
    }
    environment::audio(settings, &mut env);
    if settings.pagefile_mb > 0 && *target != Target::Boot {
        let size = settings.pagefile_mb;
        let folder = match settings.pagefile_folder.as_str() {
            "" => text(&layout.tmp()),
            folder => folder.to_owned(),
        };
        env.insert(
            "DIRECTEC_PAGEFILE".into(),
            format!("{PAGEFILE_THRESHOLD};{size};{folder}"),
        );
    }
    match &stack.gpu_driver {
        Some(driver) => {
            let library = driver.info.library.clone().unwrap_or_default();
            env.insert("DIRECTEC_ICD".into(), text(&driver.path.join(library)));
        }
        None => {
            env.insert("DIRECTEC_ICD".into(), "system".into());
        }
    }

    if settings.translation_preset == TranslationPreset::Custom {
        env.extend(settings.translation_env.clone());
    }
    // The player's own variables win, except those that hold the sandbox together.
    const RESERVED: [&str; 5] = [
        "LD_PRELOAD",
        "LD_LIBRARY_PATH",
        "WINEPREFIX",
        "XDG_RUNTIME_DIR",
        "DIRECTEC_ROOT",
    ];
    for (key, value) in &settings.env {
        if !RESERVED.contains(&key.as_str()) {
            env.insert(key.clone(), value.clone());
        }
    }

    let mut arguments = vec![text(&wine_unix.join("wine"))];
    let working_directory = target_arguments(target, settings, prefix, &mut arguments);
    LaunchPlan {
        program: LINKER.into(),
        arguments,
        environment: env,
        working_directory,
        translator32: translator32.into(),
        translator64: translator64.into(),
        power: settings.power_mode,
    }
}

fn target_arguments(
    target: &Target,
    settings: &Settings,
    prefix: &Path,
    arguments: &mut Vec<String>,
) -> PathBuf {
    let drive_c = prefix.join("drive_c");
    match target {
        Target::Program { folder, executable } => {
            let relative = executable.replace('/', "\\");
            arguments.push(format!("G:\\{}", relative.trim_start_matches('\\')));
            arguments.extend(split_arguments(&settings.arguments));
            // Games look for their data next to the executable.
            match executable.replace('\\', "/").rsplit_once('/') {
                Some((directory, _)) => folder.join(directory),
                None => folder.clone(),
            }
        }
        Target::Installer { path } => {
            let folder = path.parent().unwrap_or(Path::new("/")).to_path_buf();
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name.to_ascii_lowercase().ends_with(".msi") {
                arguments.extend(["msiexec".into(), "/i".into()]);
            }
            arguments.push(format!("G:\\{name}"));
            arguments.extend(split_arguments(&settings.arguments));
            folder
        }
        Target::Steam {
            big_picture,
            app_id,
            page,
        } => {
            arguments.push(STEAM.into());
            if *big_picture {
                arguments.push("-gamepadui".into());
            }
            if let Some(id) = app_id {
                arguments.extend(["-applaunch".into(), id.to_string()]);
            }
            arguments.extend(split_arguments(&settings.arguments));
            arguments.extend(page.map(|page| page.address().to_owned()));
            drive_c.join("Program Files (x86)/Steam")
        }
        Target::SteamExit => {
            arguments.extend([STEAM.into(), "-shutdown".into()]);
            drive_c.join("Program Files (x86)/Steam")
        }
        Target::Epic { game } => {
            arguments.push(EPIC.into());
            // Its own prerequisites, as the DirectX of Microsoft, stay out of the prefix.
            arguments.push("-SkipBuildPatchPrereq".into());
            arguments.extend(split_arguments(&settings.arguments));
            arguments.extend(game.as_ref().map(EpicGame::address));
            drive_c.join("Program Files/Epic Games/Launcher/Portal/Binaries/Win64")
        }
        Target::TaskManager => {
            arguments.push("taskmgr.exe".into());
            drive_c
        }
        Target::Boot => {
            arguments.extend(["wineboot.exe".into(), "-u".into()]);
            drive_c
        }
    }
}

fn overrides(stack: &Stack, modules: &[Component], settings: &Settings) -> String {
    let mut entries: Vec<(String, String)> = Vec::new();
    if !settings.use_wined3d {
        for component in [&stack.dxvk, &stack.vkd3d, &stack.d7vk]
            .into_iter()
            .flatten()
        {
            for file in &component.info.files {
                let module = file.name.trim_end_matches(".dll").to_owned();
                if !entries.iter().any(|(m, _)| *m == module) {
                    entries.push((module, "n,b".into()));
                }
            }
        }
    }
    // Wine prefers its own libraries to those of its system folders.
    let names: BTreeSet<&str> = (modules.iter())
        .flat_map(|package| &package.info.files)
        .filter_map(|file| file.library().strip_suffix(".dll"))
        .collect();
    entries.extend(names.into_iter().map(|name| (name.into(), "n,b".into())));
    // Wine would otherwise offer to download Mono and Gecko in a dialog.
    entries.push(("winemenubuilder.exe".into(), "d".into()));
    entries.push(("mshtml".into(), "d".into()));
    if !settings.media_codecs {
        entries.push(("winegstreamer".into(), "d".into()));
    }
    for (module, order) in &settings.dll_overrides {
        let module = module.trim_end_matches(".dll").to_ascii_lowercase();
        entries.retain(|(m, _)| *m != module);
        entries.push((module, order.clone()));
    }
    entries
        .iter()
        .map(|(module, order)| format!("{module}={order}"))
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(test)]
mod tests {
    use super::*;
    use directec_auto_profiler::{AudioBackend, FrameGen};
    use directec_components::{FileMapping, PackageInfo, Target as FileTarget};

    fn component(kind: Kind, id: &str, files: &[&str]) -> Component {
        Component {
            id: id.into(),
            info: PackageInfo {
                kind,
                version: id.into(),
                description: String::new(),
                files: files
                    .iter()
                    .map(|name| FileMapping {
                        source: format!("system32/{name}"),
                        target: FileTarget::System32,
                        name: (*name).into(),
                    })
                    .collect(),
                wine: None,
                library: (kind == Kind::GpuDriver).then(|| "libvulkan_freedreno.so".into()),
                min_api: None,
            },
            sha256: String::new(),
            unpacked_bytes: 0,
            imported: false,
            path: PathBuf::from("/data/c").join(kind.slug()).join(id),
        }
    }

    fn stack() -> Stack {
        Stack {
            wine: component(Kind::Wine, "11", &[]),
            dxvk: Some(component(
                Kind::Dxvk,
                "3.2.1",
                &["d3d9.dll", "d3d11.dll", "dxgi.dll"],
            )),
            vkd3d: Some(component(
                Kind::Vkd3d,
                "3.2",
                &["d3d12.dll", "d3d12core.dll"],
            )),
            d7vk: None,
            fex: Some(component(
                Kind::Fex,
                "2612",
                &["libarm64ecfex.dll", "libwow64fex.dll"],
            )),
            wowbox64: Some(component(Kind::Wowbox64, "0.4.5", &["wowbox64.dll"])),
            modules: Vec::new(),
            mono: None,
            upscaler: None,
            box64ec: None,
            gpu_driver: Some(component(Kind::GpuDriver, "turnip", &[])),
            runtime_libs: None,
        }
    }

    fn launch(settings: &Settings, target: &Target) -> LaunchPlan {
        plan(
            &Layout::new("/data/f", "/data/lib"),
            &stack(),
            settings,
            Path::new("/data/f/prefixes/dmc4"),
            "abc",
            target,
        )
    }

    fn dmc4() -> Target {
        Target::Program {
            folder: "/storage/emulated/0/Jeux/DMC4SE".into(),
            executable: "DevilMayCry4SpecialEdition.exe".into(),
        }
    }

    #[test]
    fn a_program_runs_through_the_system_linker_from_its_own_folder() {
        let plan = launch(&Settings::default(), &dmc4());
        assert_eq!(plan.program, Path::new("/system/bin/linker64"));
        assert!(plan.arguments[0].ends_with("aarch64-unix/wine"));
        assert_eq!(plan.arguments[1], "G:\\DevilMayCry4SpecialEdition.exe");
        assert_eq!(
            plan.working_directory,
            Path::new("/storage/emulated/0/Jeux/DMC4SE")
        );
        assert_eq!(plan.environment["HODLL"], "libwow64fex.dll");
        assert!(plan.environment["DIRECTEC_ICD"].ends_with("turnip/libvulkan_freedreno.so"));
    }

    #[test]
    fn nested_executables_run_from_their_directory() {
        let plan = launch(
            &Settings::default(),
            &Target::Program {
                folder: "/g".into(),
                executable: "Game/Binaries/Win64/Game.exe".into(),
            },
        );
        assert_eq!(plan.arguments[1], "G:\\Game\\Binaries\\Win64\\Game.exe");
        assert_eq!(plan.working_directory, Path::new("/g/Game/Binaries/Win64"));
    }

    #[test]
    fn direct3d_modules_are_overridden_unless_wined3d_is_requested() {
        let plan = launch(&Settings::default(), &dmc4());
        let overrides = &plan.environment["WINEDLLOVERRIDES"];
        for module in ["d3d9=n,b", "d3d12core=n,b", "dxgi=n,b"] {
            assert!(overrides.contains(module), "{overrides}");
        }
        let wined3d = Settings {
            use_wined3d: true,
            ..Default::default()
        };
        let plan = launch(&wined3d, &dmc4());
        assert!(!plan.environment["WINEDLLOVERRIDES"].contains("d3d9"));
    }

    #[test]
    fn the_player_can_override_modules_and_variables_but_not_the_sandbox() {
        let mut settings = Settings::default();
        settings.dll_overrides.insert("D3D9.dll".into(), "b".into());
        settings.env.insert("LD_PRELOAD".into(), "/evil.so".into());
        settings.env.insert("DXVK_HUD".into(), "fps".into());
        let plan = launch(&settings, &dmc4());
        assert!(plan.environment["LD_PRELOAD"].ends_with("libdirectec_trampoline.so"));
        assert_eq!(plan.environment["DXVK_HUD"], "fps");
        assert!(plan.environment["WINEDLLOVERRIDES"].contains("d3d9=b"));
        assert!(!plan.environment["WINEDLLOVERRIDES"].contains("d3d9=n,b"));
    }

    #[test]
    fn waiting_without_the_server_is_the_default() {
        let mut settings = Settings::default();
        let plan = launch(&settings, &dmc4());
        assert_eq!(plan.environment["WINEFSYNC"], "1");
        settings.env.insert("WINEFSYNC".into(), "0".into());
        assert_eq!(launch(&settings, &dmc4()).environment["WINEFSYNC"], "0");
    }

    #[test]
    fn the_display_enlarges_the_images_of_games() {
        let plan = launch(&Settings::default(), &dmc4());
        assert_eq!(plan.environment["WINE_DISABLE_FULLSCREEN_HACK"], "1");
    }

    #[test]
    fn every_driver_and_library_is_told_where_to_keep_its_shaders() {
        let plan = launch(&Settings::default(), &dmc4());
        for variable in [
            "DXVK_SHADER_CACHE_PATH",
            "DXVK_STATE_CACHE_PATH",
            "VKD3D_SHADER_CACHE_PATH",
            "MESA_SHADER_CACHE_DIR",
        ] {
            assert_eq!(plan.environment[variable], "/data/f/cache/abc/gpu");
        }
        assert_eq!(
            plan.environment["DIRECTEC_PIPELINE_CACHE"],
            "/data/f/cache/abc/gpu/pipelines"
        );
        // Without it, the drivers of Mesa compile everything again at each start.
        assert_eq!(plan.environment["MESA_SHADER_CACHE_DISABLE"], "false");
        assert_eq!(
            plan.environment["DIRECTEC_SHADERS"],
            "/data/f/cache/abc/shaders"
        );
    }

    #[test]
    fn windows_speaks_the_chosen_language() {
        let mut settings = Settings::default();
        assert!(!launch(&settings, &dmc4())
            .environment
            .contains_key("LC_ALL"));
        settings.language = "fr-FR".into();
        assert_eq!(launch(&settings, &dmc4()).environment["LC_ALL"], "fr-FR");
    }

    #[test]
    fn ssbs_is_left_to_the_phone_unless_the_player_decides() {
        for (choice, value) in [
            (Tristate::Auto, None),
            (Tristate::On, Some("1")),
            (Tristate::Off, Some("0")),
        ] {
            let settings = Settings {
                force_ssbs: choice,
                ..Default::default()
            };
            let plan = launch(&settings, &dmc4());
            let found = plan.environment.get("DIRECTEC_SSBS").map(String::as_str);
            assert_eq!(found, value);
        }
    }

    #[test]
    fn choosing_box64_for_32_bit_keeps_fex_for_64_bit() {
        let settings = Settings {
            translator32: Translator::Box64,
            ..Default::default()
        };
        let plan = launch(&settings, &dmc4());
        assert_eq!(plan.translator32, "wowbox64.dll");
        assert_eq!(plan.translator64, "libarm64ecfex.dll");
        assert!(plan.environment.contains_key("BOX64_DYNAREC_STRONGMEM"));
        assert!(plan.environment.contains_key("FEX_TSOENABLED"));
    }

    #[test]
    fn an_absent_translator_falls_back_to_the_installed_one() {
        let settings = Settings {
            translator64: Translator::Box64,
            ..Default::default()
        };
        assert_eq!(launch(&settings, &dmc4()).translator64, "libarm64ecfex.dll");
    }

    #[test]
    fn presets_never_relax_memory_ordering_silently() {
        for (preset, tso) in [
            (TranslationPreset::Extreme, "0"),
            (TranslationPreset::Performance, "1"),
            (TranslationPreset::Stable, "1"),
            (TranslationPreset::Compatible, "1"),
        ] {
            let settings = Settings {
                translation_preset: preset,
                ..Default::default()
            };
            let plan = launch(&settings, &dmc4());
            assert_eq!(plan.environment["FEX_TSOENABLED"], tso, "{preset:?}");
        }
    }

    #[test]
    fn translated_code_is_kept_with_the_caches_of_the_game() {
        let plan = launch(&Settings::default(), &dmc4());
        let folder = &plan.environment["FEX_DISKCACHEPATH"];
        // FEX adds the names of its files to it as it is.
        assert!(folder.ends_with("/cpu/fex/"), "{folder}");
    }

    #[test]
    fn a_frame_rate_limit_reaches_every_layer() {
        let plan = launch(&Settings::default(), &dmc4());
        assert!(!plan.environment.contains_key("DIRECTEC_FPS_CAP"));
        assert!(!plan.environment.contains_key("DXVK_CONFIG"));
        let settings = Settings {
            fps_cap: 60,
            ..Default::default()
        };
        let plan = launch(&settings, &dmc4());
        assert_eq!(plan.environment["DIRECTEC_FPS_CAP"], "60");
        assert_eq!(plan.environment["VKD3D_FRAME_RATE"], "60");
        assert_eq!(
            plan.environment["DXVK_CONFIG"],
            "dxvk.maxFrameRate=60;dxgi.maxFrameRate=60;d3d9.maxFrameRate=60"
        );
    }

    #[test]
    fn power_and_gpu_turbo_are_only_what_the_player_asked() {
        let usual = launch(&Settings::default(), &Target::Boot);
        assert_eq!(usual.power, PowerMode::Balanced);
        assert!(!usual.environment.contains_key("DIRECTEC_GPU_TURBO"));
        let settings = Settings {
            power_mode: PowerMode::Performance,
            gpu_turbo: true,
            ..Settings::default()
        };
        let fast = launch(&settings, &Target::Boot);
        assert_eq!(fast.power, PowerMode::Performance);
        assert_eq!(fast.environment["DIRECTEC_GPU_TURBO"], "1");
    }

    #[test]
    fn generated_images_count_in_the_limit() {
        let settings = Settings {
            frame_gen: FrameGen::X2,
            fps_cap: 120,
            ..Settings::default()
        };
        let plan = launch(&settings, &Target::Boot);
        assert_eq!(plan.environment["DIRECTEC_FRAMEGEN"], "2");
        assert_eq!(plan.environment["DIRECTEC_FPS_CAP"], "120");
        assert_eq!(plan.environment["VKD3D_FRAME_RATE"], "60");
        assert!(plan.environment["DXVK_CONFIG"].contains("dxvk.maxFrameRate=60"));
    }

    #[test]
    fn the_page_file_is_only_there_when_the_player_asks_for_it() {
        let plan = launch(&Settings::default(), &dmc4());
        assert!(!plan.environment.contains_key("DIRECTEC_PAGEFILE"));
        let settings = Settings {
            pagefile_mb: 4096,
            ..Default::default()
        };
        let plan = launch(&settings, &dmc4());
        assert_eq!(
            plan.environment["DIRECTEC_PAGEFILE"],
            format!("25;4096;{}", plan.environment["TMPDIR"])
        );
        let settings = Settings {
            pagefile_folder: "/storage/1A2B-3C4D/DirectEC".into(),
            ..settings
        };
        assert_eq!(
            launch(&settings, &dmc4()).environment["DIRECTEC_PAGEFILE"],
            "25;4096;/storage/1A2B-3C4D/DirectEC"
        );
        // The environment that new games start from does not depend on one game.
        let boot = launch(&settings, &Target::Boot);
        assert!(!boot.environment.contains_key("DIRECTEC_PAGEFILE"));
    }

    #[test]
    fn videos_and_the_way_the_sound_goes_out_can_be_changed() {
        let plan = launch(&Settings::default(), &dmc4());
        assert!(!plan.environment["WINEDLLOVERRIDES"].contains("winegstreamer"));
        assert_eq!(plan.environment["DIRECTEC_AUDIO"], "aaudio");
        let settings = Settings {
            media_codecs: false,
            audio: AudioBackend::OpenSl,
            ..Default::default()
        };
        let plan = launch(&settings, &dmc4());
        assert!(plan.environment["WINEDLLOVERRIDES"].contains("winegstreamer=d"));
        assert_eq!(plan.environment["DIRECTEC_AUDIO"], "opensl");
    }

    #[test]
    fn android_hears_of_the_images_unless_the_battery_comes_first() {
        let plan = launch(&Settings::default(), &dmc4());
        assert_eq!(plan.environment["DIRECTEC_CORES"], "1");
        let settings = Settings {
            power_mode: PowerMode::Battery,
            ..Default::default()
        };
        let plan = launch(&settings, &dmc4());
        assert!(!plan.environment.contains_key("DIRECTEC_CORES"));
    }

    #[test]
    fn hdr10_is_only_there_when_the_player_asks_for_it() {
        let plan = launch(&Settings::default(), &dmc4());
        assert!(!plan.environment.contains_key("DIRECTEC_HDR"));
        let settings = Settings {
            hdr: true,
            ..Default::default()
        };
        let plan = launch(&settings, &dmc4());
        assert_eq!(plan.environment["DIRECTEC_HDR"], "1");
        assert_eq!(plan.environment["DXVK_HDR"], "1");
    }

    #[test]
    fn a_memory_ceiling_reaches_every_layer() {
        let settings = Settings {
            vram_limit_mb: 8192,
            ..Default::default()
        };
        let plan = launch(&settings, &dmc4());
        assert_eq!(plan.environment["DIRECTEC_VRAM_MB"], "8192");
        assert_eq!(
            plan.environment["DXVK_CONFIG"],
            "dxgi.maxDeviceMemory=8192;d3d9.maxAvailableMemory=4096"
        );
    }

    #[test]
    fn games_of_epic_are_started_by_its_launcher() {
        let client = launch(&Settings::default(), &Target::Epic { game: None });
        assert_eq!(client.arguments[1..], [EPIC, "-SkipBuildPatchPrereq"]);
        let asked = r#"{"type":"epic","game":{"id":"a1:b2:Otter & Co","folder":"C:\\Otter"}}"#;
        let game = launch(&Settings::default(), &serde_json::from_str(asked).unwrap());
        let address =
            "com.epicgames.launcher://apps/a1%3Ab2%3AOtter%20%26%20Co?action=launch&silent=true";
        assert_eq!(game.arguments[2..], ["-SkipBuildPatchPrereq", address]);
    }

    #[test]
    fn installers_and_steam() {
        let msi = launch(
            &Settings::default(),
            &Target::Installer {
                path: "/dl/setup.MSI".into(),
            },
        );
        assert_eq!(msi.arguments[1..], ["msiexec", "/i", "G:\\setup.MSI"]);
        let steam = launch(
            &Settings::default(),
            &Target::Steam {
                big_picture: true,
                app_id: Some(329050),
                page: None,
            },
        );
        assert_eq!(steam.arguments[2..], ["-gamepadui", "-applaunch", "329050"]);
        let asked = r#"{"type":"steam","big_picture":false,"page":"downloads"}"#;
        let downloads = launch(&Settings::default(), &serde_json::from_str(asked).unwrap());
        assert_eq!(downloads.arguments[2..], ["steam://open/downloads"]);
        let manager = launch(&Settings::default(), &Target::TaskManager);
        assert_eq!(manager.arguments[1..], ["taskmgr.exe"]);
        let exit = launch(&Settings::default(), &Target::SteamExit);
        assert_eq!(exit.arguments[1..], [STEAM, "-shutdown"]);
    }

    #[test]
    fn command_lines_are_split_like_windows_does() {
        assert_eq!(
            split_arguments(r#"-w 1280  "C:\My Games\a b" --name=\"x\" "" "#),
            ["-w", "1280", "C:\\My Games\\a b", "--name=\"x\"", ""]
        );
        assert!(split_arguments("   ").is_empty());
    }
}

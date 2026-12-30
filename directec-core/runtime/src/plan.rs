// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
use crate::clients::ClientOptions;
use crate::code_cache::CodeCache;
use crate::dlss;
use crate::environment::{self, Env};
use crate::identity::Identity;
use crate::layout::Layout;
use crate::prefix::HOME;
use crate::second;
use crate::translation_cache::TranslationCache;
use directec_auto_profiler::{
    Dlss, GpuFamily, PowerMode, Settings, TranslationPreset, Translator, Tristate,
};
use directec_components::{Component, Kind};
use directec_cores::variables::{self, Graphics};
use directec_direct_debug::Verbosity;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Stack {
    pub wine: Component,
    pub dxvk: Option<Component>,
    pub vkd3d: Option<Component>,
    pub d7vk: Option<Component>,
    pub fex: Option<Component>,
    pub wowbox64: Option<Component>,
    pub box64ec: Option<Component>,
    pub gpu_driver: Option<Component>,
    pub gpu: GpuFamily,
    pub runtime_libs: Option<Component>,
    pub modules: Vec<Component>,
    pub mono: Option<Component>,
    pub upscaler: Option<Component>,
    pub dlss: Dlss,
    pub identity: Option<Identity>,
    pub opengl: Option<Component>,
    pub compilers: Option<usize>,
}

impl Stack {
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
            &self.opengl,
        ];
        std::iter::once(&self.wine)
            .chain(others.into_iter().flatten())
            .chain(self.overlays(settings).into_iter().filter(is_used))
            .collect()
    }

    pub(crate) fn mono_folder(&self) -> Option<String> {
        let mono = self.mono.as_ref()?;
        let library = mono.path.join(mono.info.library.as_ref()?);
        let folder = library.parent()?.parent()?;
        Some(format!("Z:{}", text(folder).replace('/', "\\")))
    }
}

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

pub fn play_safe_if_asked(settings: &mut Settings, target: &Target) {
    let has_none = matches!(
        target,
        Target::Steam {
            app_id: Some(_),
            safe_mode: None,
            ..
        }
    );
    if has_none && settings.steam_safe_mode {
        settings.play_safe();
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Target {
    Program {
        folder: PathBuf,
        executable: String,
    },
    Installer {
        path: PathBuf,
    },
    Steam {
        big_picture: bool,
        app_id: Option<u32>,
        #[serde(default)]
        page: Option<SteamPage>,
        #[serde(default)]
        safe_mode: Option<String>,
    },
    SteamAgent,
    SteamExit,
    CodeCompiler,
    TaskManager,
    Boot,
}

impl Target {
    pub fn is_mk10(&self) -> bool {
        let Self::Program { executable, .. } = self else {
            return false;
        };
        executable
            .replace('\\', "/")
            .trim_start_matches('/')
            .eq_ignore_ascii_case("Binaries/Retail/MK10.exe")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub environment: Env,
    pub working_directory: PathBuf,
    pub translator32: String,
    pub translator64: String,
    pub power: PowerMode,
    #[serde(skip)]
    pub code_cache: Option<CodeCache>,
    #[serde(skip)]
    pub translation_cache: Option<TranslationCache>,
    #[serde(skip)]
    pub client_options: Option<ClientOptions>,
}

const LINKER: &str = "/system/bin/linker64";
const PAGEFILE_THRESHOLD: u32 = 25;
const STEAM: &str = "C:\\Program Files (x86)\\Steam\\steam.exe";
const STEAM_AGENT: &str = "C:\\Program Files (x86)\\Steam\\directec\\steam.exe";
const STEAM_REQUEST: &str = "C:\\windows\\temp\\directec.request";

pub fn steam_request(prefix: &Path) -> PathBuf {
    let path = STEAM_REQUEST.replacen("C:", "drive_c", 1);
    prefix.join(path.replace('\\', "/"))
}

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

    let mut libraries = vec![layout.shims()];
    if let Some(libs) = &stack.runtime_libs {
        libraries.push(libs.path.join("lib"));
    }
    if let Some(opengl) = &stack.opengl {
        libraries.push(opengl.path.join("lib"));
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
        env.insert("LC_ALL".into(), settings.language.clone());
    }
    if let Some(libs) = &stack.runtime_libs {
        env.insert("FONTCONFIG_PATH".into(), text(&libs.path.join("etc/fonts")));
    }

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
        ("WINE_DISABLE_FULLSCREEN_HACK", "1".into()),
        ("PROTON_DISABLE_LSTEAMCLIENT", "1".into()),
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
    let modules = match target {
        Target::Boot => &[][..],
        _ => &stack.modules,
    };
    env.insert(
        "WINEDLLOVERRIDES".into(),
        overrides(stack, modules, settings),
    );
    let allows_bypass = settings.force_ssbs != Tristate::Off;
    let ssbs = if allows_bypass { "1" } else { "0" };
    env.insert("DIRECTEC_SSBS".into(), ssbs.into());

    let box32 = uses_box64(settings.translator32, &stack.fex, &stack.wowbox64);
    let box64 = uses_box64(settings.translator64, &stack.fex, &stack.box64ec);
    let translated = cache.join("cpu");
    if box32 || box64 {
        environment::box64(
            settings.translation_start(),
            &text(&translated.join("box64")),
            &mut env,
        );
    }
    if !(box32 && box64) {
        environment::fex(
            settings.translation_start(),
            &text(&translated.join("fex")),
            &mut env,
        );
        if settings.exact_x87 {
            env.insert("FEX_X87REDUCEDPRECISION".into(), "0".into());
        }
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
    env.insert("HODLL".into(), translator32.into());

    let is_mesa = stack.gpu_driver.is_some();
    let graphics = Graphics {
        is_mesa,
        is_turnip: is_mesa && stack.gpu.is_adreno(),
        has_one_queue: !matches!(stack.gpu, GpuFamily::Xclipse | GpuFamily::Other),
    };
    env.extend(variables::for_phone(graphics).map(|(k, v)| (k.to_owned(), v.to_owned())));
    if let Some(threads) = stack.compilers {
        environment::tell_dxvk(&format!("dxvk.numCompilerThreads = {threads}"), &mut env);
    }
    if is_mesa {
        let size = environment::mesa_size(settings.shader_cache_mb);
        env.insert("MESA_SHADER_CACHE_MAX_SIZE".into(), size);
    }
    environment::graphics(settings, &text(&cache.join("gpu")), &mut env);
    if let Some(identity) = stack.identity {
        identity.tell(&mut env);
    }
    if let Some(name) = dlss::name(stack.dlss) {
        env.insert(dlss::CHOICE.into(), name.into());
    }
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

    if target.is_mk10() {
        env.insert(
            "WINEDEBUG".into(),
            format!("{},warn+seh,warn+file", verbosity.winedebug()),
        );
    }
    if settings.translation_preset == TranslationPreset::Custom {
        env.extend(settings.translation_env.clone());
    }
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

    let linux = second::linux_of(&stack.wine);
    let fex = stack.fex.as_ref().filter(|_| !(box32 && box64));
    let code_cache = CodeCache::choose(fex, &translated.join("code"), &mut env);
    let version = fex.or(linux.as_ref().map(|_| &stack.wine));
    let version = version.map(|package| package.id.as_str());
    let translation_cache = TranslationCache::choose(version, &translated.join("fex"), &mut env);
    if *target == Target::CodeCompiler {
        CodeCache::quieten(&mut env);
    }
    let client_options = match target {
        Target::Steam { .. } | Target::SteamAgent | Target::SteamExit
            if linux.is_some() && translation_cache.is_some() =>
        {
            ClientOptions::linux_cache(&mut env, &prefix.join(HOME))
        }
        Target::Steam { .. } | Target::SteamAgent | Target::SteamExit if linux.is_none() => {
            ClientOptions::split(&mut env, &prefix.join(HOME))
        }
        _ => None,
    };

    let mut arguments = match &linux {
        Some(linux) => {
            second::offer_anti_cheats(&layout.anti_cheats(), &mut env);
            second::settle(&stack.wine, linux, &mut env)
        }
        None => vec![text(&wine_unix.join("wine"))],
    };
    let working_directory = target_arguments(target, settings, prefix, &mut arguments);
    LaunchPlan {
        program: LINKER.into(),
        arguments,
        environment: env,
        working_directory,
        translator32: translator32.into(),
        translator64: translator64.into(),
        power: settings.power_mode,
        code_cache,
        translation_cache,
        client_options,
    }
}

pub fn steam_words<'a>(safe_mode: Option<&'a str>, settings: &'a Settings) -> Vec<&'a str> {
    let safe = safe_mode.filter(|_| settings.steam_safe_mode);
    let mine = [
        settings.engine_arguments.as_str(),
        settings.arguments.as_str(),
    ];
    let words = safe.into_iter().chain(mine);
    words.filter(|words| !words.trim().is_empty()).collect()
}

fn is_package(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".msi")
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
            if is_package(&relative) {
                arguments.extend(["msiexec".into(), "/i".into()]);
            }
            arguments.push(format!("G:\\{}", relative.trim_start_matches('\\')));
            arguments.extend(split_arguments(&settings.arguments));
            arguments.extend(split_arguments(&settings.engine_arguments));
            if target.is_mk10()
                && folder.join("Asset/Startup.xxx").is_file()
                && !folder.join("Binaries/Retail/Asset/Startup.xxx").is_file()
            {
                return folder.clone();
            }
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
            if is_package(&name) {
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
            safe_mode,
        } => {
            arguments.extend([STEAM.into(), "-no-cef-sandbox".into()]);
            if *big_picture {
                arguments.push("-gamepadui".into());
            }
            if let Some(id) = app_id {
                arguments.extend(["-applaunch".into(), id.to_string()]);
                let words = steam_words(safe_mode.as_deref(), settings).join(" ");
                arguments.extend(split_arguments(&words));
            } else {
                arguments.extend(split_arguments(&settings.arguments));
            }
            arguments.extend(page.map(|page| page.address().to_owned()));
            drive_c.join("Program Files (x86)/Steam")
        }
        Target::SteamAgent => {
            arguments.extend([STEAM_AGENT, "-nojoy", STEAM_REQUEST].map(Into::into));
            drive_c.join("Program Files (x86)/Steam")
        }
        Target::SteamExit => {
            arguments.extend([STEAM.into(), "-shutdown".into()]);
            drive_c.join("Program Files (x86)/Steam")
        }
        Target::CodeCompiler => {
            arguments.extend(CodeCache::command());
            drive_c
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
    let names: BTreeSet<&str> = (modules.iter())
        .flat_map(|package| &package.info.files)
        .filter_map(|file| file.library().strip_suffix(".dll"))
        .collect();
    for name in names {
        if !entries.iter().any(|(module, _)| module == name) {
            entries.push((name.into(), "n,b".into()));
        }
    }
    if stack.dlss != Dlss::Off {
        entries.extend(dlss::MODULES.map(|name| (name.into(), "n".into())));
    }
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
            traits: None,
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
            dlss: Dlss::Off,
            identity: None,
            opengl: None,
            compilers: None,
            box64ec: None,
            gpu_driver: Some(component(Kind::GpuDriver, "turnip", &[])),
            gpu: GpuFamily::Adreno8xx,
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
    fn mk10_reads_startup_from_the_game_root_without_changing_the_executable() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        let retail = folder.join("Binaries/Retail");
        std::fs::create_dir_all(&retail).unwrap();
        let game = Target::Program {
            folder: folder.into(),
            executable: r"Binaries\Retail\mk10.EXE".into(),
        };
        let mut settings = Settings {
            arguments: "-fullscreen".into(),
            ..Settings::default()
        };
        settings.env.insert("WINEDEBUG".into(), "-all".into());
        assert_eq!(launch(&settings, &game).working_directory, retail);
        std::fs::create_dir(folder.join("Asset")).unwrap();
        std::fs::write(folder.join("Asset/Startup.xxx"), b"startup").unwrap();
        let plan = launch(&settings, &game);
        assert_eq!(plan.working_directory, folder);
        assert_eq!(plan.arguments[1], r"G:\Binaries\Retail\mk10.EXE");
        assert_eq!(&plan.arguments[2..], ["-fullscreen"]);
        assert_eq!(plan.environment["WINEDEBUG"], "-all");
        let launcher = Target::Program {
            folder: folder.into(),
            executable: "Binaries/Retail/MKXLauncher.exe".into(),
        };
        assert_eq!(launch(&settings, &launcher).working_directory, retail);
        std::fs::create_dir(retail.join("Asset")).unwrap();
        std::fs::write(retail.join("Asset/Startup.xxx"), b"local").unwrap();
        assert_eq!(launch(&settings, &game).working_directory, retail);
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
    fn the_second_engine_is_translated_whole_in_its_own_linux() {
        let mut stack = stack();
        stack.wine = crate::select::tests::second_wine("11-x64");
        (stack.fex, stack.wowbox64, stack.dxvk, stack.vkd3d) = (None, None, None, None);
        let layout = Layout::new("/data/f", "/data/lib");
        let start = |target: &Target| {
            let settings = Settings::default();
            plan(&layout, &stack, &settings, Path::new("/p"), "abc", target)
        };
        let plan = start(&dmc4());
        assert_eq!(plan.program, Path::new("/system/bin/linker64"));
        assert_eq!(
            plan.arguments,
            [
                "/data/c/wine/11-x64/linux/FEX",
                "/data/c/wine/11-x64/bin/wine",
                "G:\\DevilMayCry4SpecialEdition.exe",
            ]
        );
        let env = &plan.environment;
        assert_eq!(env["FEX_ROOTFS"], "/data/c/wine/11-x64/linux/root");
        assert_eq!(env["WINESERVER"], "/data/c/wine/11-x64/bin/wineserver");
        assert!(env["DIRECTEC_ICD"].ends_with("turnip/libvulkan_freedreno.so"));
        for name in ["LD_LIBRARY_PATH", "LD_PRELOAD", "XKB_CONFIG_ROOT"] {
            assert!(!env.contains_key(name), "{name}");
        }
        assert!(!env["WINEDLLOVERRIDES"].contains("d3d11"));
        assert!(plan.translation_cache.is_some());
        let client = Target::Steam {
            big_picture: false,
            app_id: None,
            page: None,
            safe_mode: None,
        };
        let store = start(&client);
        assert!(store.client_options.is_some());
        assert!(store.environment["FEX_APP_CONFIG_LOCATION"].ends_with("/.fex-emu/"));
        assert!(!store.environment.contains_key("FEX_DISKCACHEMAXFILESIZE"));
    }

    #[test]
    fn wine_finds_the_opengl_of_directec() {
        let mut stack = stack();
        let layout = Layout::new("/data/f", "/data/lib");
        let libraries = |stack: &Stack| {
            let settings = Settings::default();
            let plan = plan(&layout, stack, &settings, Path::new("/p"), "abc", &dmc4());
            assert_eq!(plan.environment["MESA_LOADER_DRIVER_OVERRIDE"], "zink");
            plan.environment["LD_LIBRARY_PATH"].clone()
        };
        assert!(!libraries(&stack).contains("opengl"));
        stack.opengl = Some(component(Kind::Opengl, "zink", &[]));
        assert!(libraries(&stack).contains("/data/c/opengl/zink/lib"));
        assert_eq!(stack.used(&Settings::default()).last().unwrap().id, "3.2");
        assert!(stack
            .used(&Settings::default())
            .iter()
            .any(|c| c.id == "zink"));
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
    fn steam_loads_its_own_library() {
        let steam = Target::Steam {
            big_picture: true,
            app_id: None,
            page: None,
            safe_mode: None,
        };
        for target in [steam, dmc4()] {
            let plan = launch(&Settings::default(), &target);
            assert_eq!(plan.environment["PROTON_DISABLE_LSTEAMCLIENT"], "1");
        }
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
        assert_eq!(plan.environment["MESA_SHADER_CACHE_DISABLE"], "false");
        assert_eq!(
            plan.environment["DIRECTEC_SHADERS"],
            "/data/f/cache/abc/shaders"
        );
    }

    #[test]
    fn the_libraries_get_the_variables_of_the_phone() {
        let settings = Settings::default();
        let environment = launch(&settings, &dmc4()).environment;
        assert_eq!(environment["MESA_DISK_CACHE_SINGLE_FILE"], "1");
        assert_eq!(environment["VKD3D_CONFIG"], "no_staggered_submit");
        assert_eq!(environment["DXVK_CONFIG"], "dxvk.tilerMode = False");

        let mut own = Settings::default();
        own.env.insert("VKD3D_CONFIG".into(), "dxr".into());
        assert_eq!(launch(&own, &dmc4()).environment["VKD3D_CONFIG"], "dxr");
    }

    #[test]
    fn a_game_does_not_prepare_images_long_before_they_are_seen() {
        const AHEAD: &str = "VKD3D_SWAPCHAIN_LATENCY_FRAMES";
        let mut settings = Settings::default();
        assert_eq!(launch(&settings, &dmc4()).environment[AHEAD], "2");
        settings.env.insert(AHEAD.into(), "3".into());
        assert_eq!(launch(&settings, &dmc4()).environment[AHEAD], "3");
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
    fn ssbs_is_on_unless_it_was_refused() {
        for (choice, value) in [
            (Tristate::Auto, "1"),
            (Tristate::On, "1"),
            (Tristate::Off, "0"),
        ] {
            let settings = Settings {
                force_ssbs: choice,
                ..Default::default()
            };
            let plan = launch(&settings, &dmc4());
            assert_eq!(plan.environment["DIRECTEC_SSBS"], value);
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
    fn a_64_bit_game_keeps_every_digit_unless_the_player_says_otherwise() {
        let precision = |settings: &Settings| {
            launch(settings, &dmc4()).environment["FEX_X87REDUCEDPRECISION"].clone()
        };
        let mut settings = Settings {
            translation_preset: TranslationPreset::Extreme,
            ..Default::default()
        };
        assert_eq!(precision(&settings), "1");
        settings.exact_x87 = true;
        assert_eq!(precision(&settings), "0");
        settings.env = [("FEX_X87REDUCEDPRECISION".to_owned(), "1".to_owned())].into();
        assert_eq!(precision(&settings), "1");
    }

    #[test]
    fn the_client_of_a_store_does_not_take_the_options_of_the_game() {
        let steam = Target::Steam {
            big_picture: false,
            app_id: Some(2_358_720),
            page: None,
            safe_mode: None,
        };
        let mut settings = Settings::default();
        let plan = launch(&settings, &steam);
        assert_eq!(
            plan.client_options.is_some(),
            plan.translation_cache.is_some()
        );
        if plan.client_options.is_none() {
            assert_eq!(plan.environment["FEX_TSOENABLED"], "1");
        }

        settings.translation_preset = TranslationPreset::Extreme;
        let plan = launch(&settings, &steam);
        assert!(plan.client_options.is_some());
        assert!(!plan.environment.contains_key("FEX_TSOENABLED"));
        let plan = launch(&settings, &dmc4());
        assert_eq!(plan.client_options, None);
        assert_eq!(plan.environment["FEX_TSOENABLED"], "0");
    }

    #[test]
    fn a_custom_translation_changes_a_preset() {
        let mut settings = Settings {
            translation_preset: TranslationPreset::Custom,
            translation_base: TranslationPreset::Extreme,
            translation_env: [("FEX_MAXINST".to_owned(), "500".to_owned())].into(),
            ..Default::default()
        };
        let plan = launch(&settings, &dmc4());
        assert_eq!(plan.environment["FEX_TSOENABLED"], "0");
        assert_eq!(plan.environment["FEX_MAXINST"], "500");

        settings.translation_env = [("FEX_TSOENABLED".to_owned(), "1".to_owned())].into();
        let plan = launch(&settings, &dmc4());
        assert_eq!(plan.environment["FEX_TSOENABLED"], "1");

        settings.translation_preset = TranslationPreset::Extreme;
        let plan = launch(&settings, &dmc4());
        assert_eq!(plan.environment["FEX_TSOENABLED"], "0");
    }

    #[test]
    fn translated_code_is_kept_with_the_caches_of_the_game() {
        let plan = launch(&Settings::default(), &dmc4());
        let folder = plan.environment["FEX_DISKCACHEPATH"].replace('\\', "/");
        assert!(folder.contains("/cpu/fex/options-"), "{folder}");
        assert!(folder.ends_with('/'), "{folder}");
        assert!(plan.translation_cache.is_some());
    }

    #[test]
    fn a_frame_rate_limit_can_be_changed_during_the_game() {
        let plan = launch(&Settings::default(), &dmc4());
        assert!(!plan.environment.contains_key("DIRECTEC_FPS_CAP"));
        assert!(!plan.environment["DXVK_CONFIG"].contains("FrameRate"));
        let settings = Settings {
            fps_cap: 60,
            ..Default::default()
        };
        let plan = launch(&settings, &dmc4());
        assert_eq!(plan.environment["DIRECTEC_FPS_CAP"], "60");
        assert!(!plan.environment.contains_key("VKD3D_FRAME_RATE"));
        assert!(!plan.environment["DXVK_CONFIG"].contains("FrameRate"));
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
        assert_eq!(plan.environment["DIRECTEC_FLOW"], "60");
        assert_eq!(plan.environment["DIRECTEC_FPS_CAP"], "120");
        let plan = launch(&Settings::default(), &Target::Boot);
        assert!(!plan.environment.contains_key("DIRECTEC_FRAMEGEN"));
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
    fn videos_are_decoded_by_software_inside_of_wine() {
        assert!(Settings::default().media_codecs);
        let patch = include_str!("../../../patches/copyleft-export/wine/0006-android-video.patch");
        let plugins: Vec<&str> = (patch.lines())
            .filter_map(|line| line.trim_start_matches('+').trim().strip_prefix("X("))
            .filter_map(|line| line.split_once(')'))
            .map(|(name, _)| name)
            .collect();
        for wanted in [
            "libav",
            "playback",
            "isomp4",
            "asf",
            "avi",
            "matroska",
            "mpegtsdemux",
        ] {
            assert!(plugins.contains(&wanted), "{wanted}");
        }
        for of_a_chip in [
            "androidmedia",
            "v4l2codecs",
            "va",
            "vulkan",
            "nvcodec",
            "d3d11",
        ] {
            assert!(!plugins.contains(&of_a_chip), "{of_a_chip}");
        }
    }

    #[test]
    fn the_cores_always_run_and_know_what_the_player_prefers() {
        for (power_mode, name) in [
            (PowerMode::Battery, "battery"),
            (PowerMode::Balanced, "balanced"),
            (PowerMode::Performance, "performance"),
        ] {
            let settings = Settings {
                power_mode,
                ..Default::default()
            };
            let plan = launch(&settings, &dmc4());
            assert_eq!(plan.environment["DIRECTEC_POWER"], name);
        }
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
    fn the_player_sizes_the_shader_cache() {
        let size = |shader_cache_mb| {
            let settings = Settings {
                shader_cache_mb,
                ..Default::default()
            };
            launch(&settings, &dmc4()).environment["MESA_SHADER_CACHE_MAX_SIZE"].clone()
        };
        assert_eq!([512, 1024, 2048].map(size), ["512M", "1G", "2G"]);
        assert_eq!(Settings::default().shader_cache_mb, 512);
    }

    #[test]
    fn a_phone_with_slow_processors_prepares_shaders_with_fewer_threads() {
        let mut stack = stack();
        stack.compilers = Some(4);
        let layout = Layout::new("/files", "/lib");
        let prefix = layout.prefixes().join("dmc4");
        let settings = Settings {
            vram_limit_mb: 2048,
            ..Default::default()
        };
        let plan = plan(&layout, &stack, &settings, &prefix, "dmc4", &dmc4());
        assert_eq!(
            plan.environment["DXVK_CONFIG"],
            "dxvk.tilerMode = False;dxvk.numCompilerThreads = 4;dxgi.maxDeviceMemory=2048;d3d9.maxAvailableMemory=2048"
        );
    }

    #[test]
    fn what_the_engine_of_a_game_is_told_goes_to_the_game() {
        let settings = Settings {
            arguments: "-skipintro".into(),
            engine_arguments: "-nohmd -nocrashreports".into(),
            ..Default::default()
        };
        let own = launch(&settings, &dmc4()).arguments;
        assert!(own.ends_with(&[
            "-skipintro".into(),
            "-nohmd".into(),
            "-nocrashreports".into()
        ]));
        let steam = |app_id| Target::Steam {
            big_picture: false,
            app_id,
            page: None,
            safe_mode: None,
        };
        let game = launch(&settings, &steam(Some(7))).arguments;
        assert!(game.contains(&"-nohmd".to_owned()));
        let client = launch(&settings, &steam(None)).arguments;
        assert!(!client.contains(&"-nohmd".to_owned()));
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
            "dxvk.tilerMode = False;dxgi.maxDeviceMemory=8192;d3d9.maxAvailableMemory=4096"
        );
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
        let imported = launch(
            &Settings::default(),
            &Target::Program {
                folder: "/games/otter".into(),
                executable: "disk 1/Otter.msi".into(),
            },
        );
        assert_eq!(
            imported.arguments[1..],
            ["msiexec", "/i", "G:\\disk 1\\Otter.msi"]
        );
        let steam = launch(
            &Settings::default(),
            &Target::Steam {
                big_picture: true,
                app_id: Some(329050),
                page: None,
                safe_mode: None,
            },
        );
        assert_eq!(
            steam.arguments[2..],
            ["-no-cef-sandbox", "-gamepadui", "-applaunch", "329050"]
        );
        let safe = Target::Steam {
            big_picture: false,
            app_id: Some(2358720),
            page: None,
            safe_mode: Some("-saferender".into()),
        };
        let mut settings = Settings::default();
        let words = |settings: &Settings| launch(settings, &safe).arguments[3..].join(" ");
        assert_eq!(words(&settings), "-applaunch 2358720");
        settings.steam_safe_mode = true;
        settings.arguments = "-novid".into();
        assert_eq!(words(&settings), "-applaunch 2358720 -saferender -novid");
        let mut fast = Settings {
            translation_preset: TranslationPreset::Extreme,
            fex: "own".into(),
            ..settings
        };
        play_safe_if_asked(&mut fast, &safe);
        assert_eq!(fast.translation_preset, TranslationPreset::Extreme);
        let none = r#"{"type":"steam","big_picture":false,"app_id":10}"#;
        play_safe_if_asked(&mut fast, &serde_json::from_str(none).unwrap());
        assert_eq!(fast.translation_preset, TranslationPreset::Compatible);
        assert_eq!((fast.fex.as_str(), fast.arguments.as_str()), ("", "-novid"));
        let asked = r#"{"type":"steam","big_picture":false,"page":"downloads"}"#;
        let downloads = launch(&Settings::default(), &serde_json::from_str(asked).unwrap());
        assert_eq!(
            downloads.arguments[2..],
            ["-no-cef-sandbox", "steam://open/downloads"]
        );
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

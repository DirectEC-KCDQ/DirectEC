// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::parser::{Level, Line, Source};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Notice,
    Degraded,
    Fatal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "type")]
pub enum Action {
    InstallRedistributable {
        name: String,
    },
    ChangeSetting {
        key: &'static str,
        value: &'static str,
    },
    ChangeDriver,
    FreeStorage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub id: String,
    pub severity: Severity,
    pub title: String,
    pub advice: String,
    pub action: Option<Action>,
    pub occurrences: u32,
    pub program: Option<String>,
    pub at_ms: u64,
}

fn finding(
    id: impl Into<String>,
    severity: Severity,
    title: impl Into<String>,
    advice: impl Into<String>,
    action: Option<Action>,
) -> Option<Finding> {
    Some(Finding {
        id: id.into(),
        severity,
        title: title.into(),
        advice: advice.into(),
        action,
        occurrences: 1,
        program: None,
        at_ms: 0,
    })
}

#[derive(Debug, Clone, Default)]
pub struct Watcher {
    is_busy: bool,
    dungeons: bool,
    missing: Vec<(String, String)>,
}

pub const PHASE: &str = "[DirectEC] phase ";
pub const RUNNING: &str = "running";

impl Watcher {
    pub fn examine(&mut self, line: &Line<'_>) -> Option<Finding> {
        if let Some(phase) = line.text.strip_prefix("phase ") {
            if line.source == Source::Directec {
                self.is_busy = phase != RUNNING;
                if phase == "preparing" {
                    self.dungeons = false;
                }
            }
        }
        let text = line.text;
        if text.starts_with("warn:directec:dungeons-ii wingdk ") {
            self.dungeons = true;
        }
        if self.dungeons
            && !self.is_busy
            && line.source == Source::Wine
            && line.channel == "sync"
            && text.contains("RtlpWaitForCriticalSection")
            && text.contains("loader_section")
            && text.contains("wait timed out")
        {
            return finding(
                "dungeons-ii-loader-timeout",
                Severity::Degraded,
                "Minecraft Dungeons II attend le chargeur de DLL",
                "Vérifiez les fichiers du jeu et les dépendances WinGDK et Visual C++ 2015–2022 x64.",
                None,
            );
        }
        if text.contains("No space left on device") {
            return finding(
                "disk-full",
                Severity::Fatal,
                "Stockage plein",
                "Libère de l'espace : Windows ne peut plus écrire dans le préfixe du jeu.",
                Some(Action::FreeStorage),
            );
        }
        if line.level < Level::Warning || line.source == Source::Program {
            return None;
        }
        if text.starts_with("Unhandled ") && text.ends_with("starting debugger...") {
            return self.fallen(text);
        }
        if self.is_about_game(line) {
            if line.source == Source::Wine
                && line.channel == "module"
                && text.starts_with("load_dll Failed to load module ")
                && text.ends_with("status=c0000135")
            {
                if let Some(path) = quoted(text).next() {
                    let name = base(&path);
                    if matches!(name, "3dm_ceg.dll" | "3dmchs.dll") {
                        return finding(
                            format!("probe-{name}"),
                            Severity::Notice,
                            format!("Chargement impossible de {name}"),
                            "Cette bibliothèque tierce ne fait pas partie de Windows. Cet avertissement seul ne prouve pas un arrêt du jeu. Vérifie les fichiers depuis la source d’installation.",
                            None,
                        );
                    }
                }
            }
            self.missing_library(text)
                .or_else(|| diagnose(line.source, text))
        } else {
            None
        }
    }

    pub fn is_about_game(&self, line: &Line<'_>) -> bool {
        !self.is_busy && !quoted(line.text).any(|path| is_helper(&path))
    }

    fn fallen(&self, text: &str) -> Option<Finding> {
        let path = quoted(text).last();
        if self.is_busy || path.as_deref().is_some_and(is_helper) {
            return finding(
                "helper-crash",
                Severity::Notice,
                "Un programme annexe s'est arrêté",
                "Sans conséquence pour le jeu.",
                None,
            );
        }
        let program = path.map(|path| base(&path).to_owned());
        let found = if text.starts_with("Unhandled illegal instruction") {
            finding(
                "illegal-instruction",
                Severity::Fatal,
                "Instruction non prise en charge",
                "Le traducteur actif ne connaît pas une instruction du jeu. Bascule vers l'autre moteur de traduction.",
                None,
            )
        } else {
            finding(
                "crash",
                Severity::Fatal,
                "Plantage du jeu",
                "Essaie d'abord la traduction « Compatible ». Si le plantage persiste, exporte le journal depuis cet écran.",
                Some(Action::ChangeSetting {
                    key: "translation_preset",
                    value: "compatible",
                }),
            )
        };
        found.map(|found| Finding { program, ..found })
    }

    fn missing_library(&mut self, text: &str) -> Option<Finding> {
        if let Some((_, rest)) = text.split_once("Library ") {
            let name = rest.split_whitespace().next()?;
            if !rest.ends_with("not found") {
                return None;
            }
            let name = name.trim_matches('"').to_ascii_lowercase();
            let user = quoted(rest).next().unwrap_or_default();
            let found = missing_library_finding(&name);
            self.missing.push((name, base(&user).to_owned()));
            return found;
        }
        if !text.contains("Importing dlls for") || !text.ends_with("c0000135") {
            return None;
        }
        let program = quoted(text).next()?;
        let mut lacks = base(&program).to_owned();
        let mut root = None;
        for _ in 0..self.missing.len() {
            let Some((name, _)) = self.missing.iter().find(|(_, user)| *user == lacks) else {
                break;
            };
            lacks.clone_from(name);
            root = Some(lacks.clone());
        }
        missing_library_finding(&root?).map(|found| Finding {
            severity: Severity::Fatal,
            program: Some(base(&program).to_owned()),
            ..found
        })
    }
}

fn quoted(mut text: &str) -> impl Iterator<Item = String> + '_ {
    std::iter::from_fn(move || {
        let (_, rest) = text.split_once("L\"")?;
        let (path, tail) = rest.split_once('"')?;
        text = tail;
        Some(path.replace("\\\\", "\\").to_lowercase())
    })
}

fn base(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

fn is_helper(path: &str) -> bool {
    const NAMES: [&str; 18] = [
        "fexofflinecompiler",
        "steam.exe",
        "steamwebhelper",
        "steamerrorreporter",
        "steamservice",
        "gldriverquery",
        "vulkandriverquery",
        "gameoverlayui",
        "epicgameslauncher",
        "epicwebhelper",
        "epiconlineservices",
        "unrealcefsubprocess",
        "crashreportclient",
        "unitycrashhandler",
        "crashpad_handler",
        "crashhandler",
        "vcredist",
        "vc_redist",
    ];
    const FOLDERS: [&str; 5] = [
        "c:\\windows\\",
        "c:\\program files (x86)\\common files\\",
        "c:\\program files\\common files\\",
        "c:\\program files (x86)\\epic games\\",
        "c:\\program files\\epic games\\launcher\\",
    ];
    const ANYWHERE: [&str; 2] = ["\\_commonredist\\", "\\steamworks shared\\"];
    let is_of_steam = path.starts_with("c:\\program files (x86)\\steam\\")
        && !path.contains("\\steamapps\\common\\");
    is_of_steam
        || NAMES.iter().any(|name| base(path).starts_with(name))
        || FOLDERS.iter().any(|folder| path.starts_with(folder))
        || ANYWHERE.iter().any(|folder| path.contains(folder))
}

fn diagnose(source: Source, text: &str) -> Option<Finding> {
    if text.contains("Unhandled exception code") || text.contains("unable to dispatch exception") {
        return finding(
            "crash",
            Severity::Degraded,
            "Plantage du jeu",
            "Essaie d'abord la traduction « Compatible ». Si le plantage persiste, exporte le journal depuis cet écran.",
            Some(Action::ChangeSetting {
                key: "translation_preset",
                value: "compatible",
            }),
        );
    }
    if text.contains("VK_ERROR_DEVICE_LOST") || text.contains("DEVICE_LOST") {
        return finding(
            "device-lost",
            Severity::Fatal,
            "Le pilote graphique a cessé de répondre",
            "Désactive GPU Turbo s'il est actif, ou change de pilote GPU.",
            Some(Action::ChangeDriver),
        );
    }
    if text.contains("VK_ERROR_OUT_OF_DEVICE_MEMORY") || text.contains("OUT_OF_DEVICE_MEMORY") {
        return finding(
            "out-of-vram",
            Severity::Fatal,
            "Mémoire graphique épuisée",
            "Baisse la limite de VRAM annoncée ou la résolution de rendu.",
            Some(Action::ChangeSetting {
                key: "vram_limit_mb",
                value: "2048",
            }),
        );
    }
    if text.contains("No adapters found") || text.contains("Failed to load Wine graphics driver") {
        return finding(
            "no-gpu",
            Severity::Fatal,
            "Aucun GPU Vulkan utilisable",
            "Le pilote choisi ne s'initialise pas sur cet appareil. Reviens au pilote système.",
            Some(Action::ChangeDriver),
        );
    }
    if text.contains("winegstreamer") || text.contains("no decoder") || text.contains("MF_E_") {
        return finding(
            "codec",
            Severity::Degraded,
            "Cinématique illisible",
            "Windows n'a pas de décodeur pour cette vidéo. Le reste du jeu n'en dépend pas.",
            None,
        );
    }
    let answer = (source == Source::Vkd3d)
        .then(|| text.rsplit_once("vr "))
        .flatten()
        .map(|(_, number)| number.trim_end_matches('.'));
    match answer {
        Some("-4") => return diagnose(source, "VK_ERROR_DEVICE_LOST"),
        Some("-2") => return diagnose(source, "VK_ERROR_OUT_OF_DEVICE_MEMORY"),
        _ => {}
    }
    let level = text.to_ascii_lowercase();
    if source == Source::Vkd3d
        && level.contains("feature level")
        && (level.contains("not supported") || level.contains("unsupported"))
    {
        return finding(
            "feature-level",
            Severity::Fatal,
            "Niveau Direct3D 12 insuffisant",
            "Ce jeu demande des fonctions que le pilote n'expose pas. Essaie un pilote Turnip plus récent.",
            Some(Action::ChangeDriver),
        );
    }
    None
}

fn missing_library_finding(name: &str) -> Option<Finding> {
    let Some(module) = module_of(name) else {
        return finding(
            format!("missing-{name}"),
            Severity::Degraded,
            format!("Bibliothèque manquante : {name}"),
            "Ce fichier fait normalement partie du jeu. Vérifie que tout le dossier a été importé.",
            None,
        );
    };
    finding(
        format!("missing-{name}"),
        Severity::Degraded,
        format!("Bibliothèque manquante : {name}"),
        "Installe-la depuis les modules Windows de ce jeu.",
        Some(Action::InstallRedistributable {
            name: module.to_owned(),
        }),
    )
}

pub fn module_of(library: &str) -> Option<&'static str> {
    #[derive(Deserialize)]
    struct Manifest {
        modules: Vec<Module>,
    }
    #[derive(Deserialize)]
    struct Module {
        id: String,
        packages: Vec<String>,
        files: Vec<String>,
    }
    static MODULES: OnceLock<HashMap<String, String>> = OnceLock::new();
    let modules = MODULES.get_or_init(|| {
        let text = include_str!("../../../third_party/manifests/windows-modules.json");
        let manifest: Manifest = serde_json::from_str(text).expect("checked by the tests");
        let to_install = manifest
            .modules
            .into_iter()
            .filter(|m| !m.packages.is_empty());
        to_install
            .flat_map(|module| {
                let id = module.id;
                module.files.into_iter().map(move |file| (file, id.clone()))
            })
            .collect()
    });
    modules.get(library).map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_line;

    #[test]
    fn a_game_library_probe_is_not_a_windows_module_or_a_fatal_import() {
        let log = r#"0024:warn:module:load_dll Failed to load module L"3dm_ceg.dll"; status=c0000135
0024:warn:module:load_dll Failed to load module L"G:\\Binaries\\Retail\\3DMCHS.DLL"; status=c0000135
0024:warn:module:load_dll Failed to load module L"nvapi64.dll"; status=c0000135"#;
        let found = read(log);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, "probe-3dm_ceg.dll");
        assert_eq!(found[1].id, "probe-3dmchs.dll");
        assert!(found
            .iter()
            .all(|f| f.severity == Severity::Notice && f.action.is_none()));
        let log = r#"0024:err:module:import_dll Library 3dmchs.dll (which is needed by L"G:\\MK10.exe") not found
0024:err:module:LdrInitializeThunk Importing dlls for L"G:\\MK10.exe" failed, status c0000135"#;
        let found = read(log);
        assert_eq!(found.last().unwrap().severity, Severity::Fatal);
        assert!(found.last().unwrap().action.is_none());
    }

    fn read(log: &str) -> Vec<Finding> {
        let mut watcher = Watcher::default();
        log.lines()
            .filter_map(|line| watcher.examine(&parse_line(line)))
            .collect()
    }

    fn ids(log: &str) -> Vec<String> {
        read(log).into_iter().map(|found| found.id).collect()
    }

    #[test]
    fn loader_timeout_is_scoped_to_dungeons_ii() {
        let timeout = "0110:err:sync:RtlpWaitForCriticalSection section loader_section wait timed out in thread 0110, blocked by 0024";
        let marker = "warn:directec:dungeons-ii wingdk winmm=b";
        let log = format!("{timeout}\n{marker}\n[DirectEC] phase running\n{timeout}\n[DirectEC] phase preparing\n[DirectEC] phase running\n{timeout}");
        assert_eq!(ids(&log), ["dungeons-ii-loader-timeout"]);
    }

    fn worst(log: &str) -> Option<String> {
        let worst = read(log)
            .into_iter()
            .rev()
            .max_by_key(|found| found.severity)?;
        Some(format!("{} {:?}", worst.id, worst.severity))
    }

    #[test]
    fn a_program_that_lacks_a_library_does_not_start() {
        let log = r#"0024:err:module:import_dll Library MSVCP120.dll (which is needed by L"G:\\bin\\engine.dll") not found
0024:err:module:import_dll Library engine.dll (which is needed by L"G:\\bin\\Game.exe") not found
0024:err:module:loader_init Importing dlls for L"G:\\bin\\Game.exe" failed, status c0000135"#;
        let found = read(log);
        let last = found.last().unwrap();
        assert_eq!(
            (last.id.as_str(), last.severity),
            ("missing-msvcp120.dll", Severity::Fatal)
        );
        assert_eq!(last.program.as_deref(), Some("game.exe"));
        let action = Action::InstallRedistributable {
            name: "vcrun2013".into(),
        };
        assert_eq!(last.action, Some(action));
    }

    #[test]
    fn an_extension_that_lacks_a_library_does_not_stop_the_game() {
        let log = r#"0024:err:module:import_dll Library foo.dll (which is needed by L"G:\\plugins\\overlay.dll") not found"#;
        assert_eq!(worst(log).unwrap(), "missing-foo.dll Degraded");
    }

    #[test]
    fn a_missing_game_file_is_not_blamed_on_windows() {
        let line = r#"0024:err:module:import_dll Library engine.dll (which is needed by L"C:\\g.exe") not found"#;
        assert_eq!(read(line)[0].action, None);
    }

    #[test]
    fn libraries_lead_to_the_module_that_brings_them() {
        for (library, module) in [
            ("d3dx9_43.dll", "d3dx9"),
            ("vcruntime140.dll", "vcrun2022"),
            ("sdl2.dll", "sdl2"),
            ("sdl2_image.dll", "sdl2-image"),
            ("xgameruntime.dll", "xgameruntime"),
            ("openal32.dll", "openal"),
            ("dxcompiler.dll", "dxc"),
            ("dstorage.dll", "directstorage"),
            ("d3dcompiler_47.dll", "d3dcompiler47"),
        ] {
            assert_eq!(module_of(library), Some(module), "{library}");
        }
        assert_eq!(module_of("msvcr71.dll"), None);
        assert_eq!(module_of("xinput1_3.dll"), None);
    }

    const CRASH: &str =
        "wine: Unhandled page fault on read access to 0000000000000018 at address 00000001400441DC";

    fn fallen(program: &str) -> String {
        let program = program.replace('\\', "\\\\");
        format!("{CRASH} in L\"{program}\" (thread 00cc), starting debugger...")
    }

    #[test]
    fn a_crash_is_the_one_of_the_game() {
        for program in [
            r"G:\b1.exe",
            r"C:\Program Files (x86)\Steam\steamapps\common\BlackMythWukong\b1\Binaries\Win64\b1-Win64-Shipping.exe",
            r"C:\Program Files\Epic Games\Fortnite\Game.exe",
            r"Z:\storage\emulated\0\Jeux\Steam\game.exe",
        ] {
            assert_eq!(worst(&fallen(program)).unwrap(), "crash Fatal", "{program}");
        }
        assert_eq!(
            read(&fallen(r"G:\bin\Game.exe"))[0].program.as_deref(),
            Some("game.exe")
        );
        let unnamed = format!("{CRASH} (thread 0024), starting debugger...");
        assert_eq!(worst(&unnamed).unwrap(), "crash Fatal");
        assert_eq!(read(&unnamed)[0].program, None);
    }

    #[test]
    fn programs_around_the_game_may_fall() {
        for program in [
            r"C:\windows\system32\FEXOfflineCompiler64.exe",
            r"C:\windows\system32\explorer.exe",
            r"C:\Program Files (x86)\Steam\bin\vulkandriverquery.exe",
            r"C:\Program Files (x86)\Steam\bin\cef\cef.win64\steamwebhelper.exe",
            r"C:\Program Files (x86)\Steam\steamapps\common\Steamworks Shared\_CommonRedist\DirectX\DXSETUP.exe",
            r"C:\Program Files\Epic Games\Launcher\Engine\Binaries\Win64\EpicWebHelper.exe",
            r"G:\Engine\Binaries\Win64\CrashReportClient.exe",
            r"G:\UnityCrashHandler64.exe",
        ] {
            assert_eq!(
                worst(&fallen(program)).unwrap(),
                "helper-crash Notice",
                "{program}"
            );
        }
        let log = r#"0230:err:module:import_dll Library SDL2.dll (which is needed by L"C:\\Program Files (x86)\\Steam\\bin\\gldriverquery.exe") not found
0230:err:module:loader_init Importing dlls for L"C:\\Program Files (x86)\\Steam\\bin\\gldriverquery.exe" failed, status c0000135"#;
        assert_eq!(ids(log), [""; 0]);
    }

    #[test]
    fn what_falls_before_the_game_starts_is_not_the_game() {
        let crash = format!("{CRASH} (thread 00cc), starting debugger...");
        let early = format!("[DirectEC] phase translating\n{crash}\n[DirectEC] phase running");
        assert_eq!(worst(&early).unwrap(), "helper-crash Notice");
        assert_eq!(worst(&format!("{early}\n{crash}")).unwrap(), "crash Fatal");
        let late = format!("[DirectEC] phase running\n[DirectEC] phase closing\n{crash}");
        assert_eq!(worst(&late).unwrap(), "helper-crash Notice");
    }

    #[test]
    fn every_way_to_fall_is_known() {
        for text in [
            "Unhandled division by zero at address 0000000140001000",
            "Unhandled stack overflow at address 0000000140001000",
            "Unhandled privileged instruction at address 0000000140001000",
            "Unhandled exception 0xe06d7363 in thread cc at address 000000007B012345",
            "Unhandled page fault on execute access to 0000000000000000 at address 0000000000000000",
        ] {
            let line = format!("wine: {text} in L\"G:\\\\a.exe\" (thread 00cc), starting debugger...");
            assert_eq!(worst(&line).unwrap(), "crash Fatal", "{text}");
        }
        let line = "wine: Unhandled illegal instruction at address 0000000140001000 (thread 00cc), starting debugger...";
        assert_eq!(worst(line).unwrap(), "illegal-instruction Fatal");
        let line =
            "0024:err:seh:NtRaiseException Unhandled exception code c0000005 flags 0 addr 0x7bd3";
        assert_eq!(worst(line).unwrap(), "crash Degraded");
        let line = "0130:err:seh:NtRaiseException Exception frame is not in stack limits => unable to dispatch exception.";
        assert_eq!(worst(line).unwrap(), "crash Degraded");
    }

    #[test]
    fn graphics_failures_are_recognised() {
        for (line, id) in [
            (
                "err:   DxvkSubmissionQueue: Command submission failed: VK_ERROR_DEVICE_LOST",
                "device-lost",
            ),
            ("err:   DxvkAdapter: No adapters found", "no-gpu"),
            ("err:   VK_ERROR_OUT_OF_DEVICE_MEMORY", "out-of-vram"),
        ] {
            assert_eq!(ids(line), [id]);
        }
    }

    #[test]
    fn harmless_noise_is_ignored() {
        for line in [
            "0024:fixme:d3d9:some stub",
            "info:  DXVK: v3.2.1",
            "0024:trace:loaddll:load_dll Loaded engine.dll",
            "the program says Library foo not found",
            "0024:err:module:use_lsteamclient lsteamclient disabled.",
            "0024:err:kerberos:kerberos_LsaApInitializePackage no Kerberos support, expect problems",
            "err:   readMonitorEdidFromKey: Failed to get EDID reg key size",
        ] {
            assert_eq!(ids(line), [""; 0], "{line}");
        }
    }
}

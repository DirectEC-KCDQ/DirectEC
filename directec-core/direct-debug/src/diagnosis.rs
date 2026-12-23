// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Known failure signatures, explained in French with a suggested remedy.

use crate::parser::{Level, Line, Source};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Notice,
    Degraded,
    Fatal,
}

/// Remedy that the UI can apply with one button.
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
    })
}

/// What a line says about a failure, if anything.
pub fn diagnose(line: &Line<'_>) -> Option<Finding> {
    if line.level < Level::Warning || line.source == Source::Program {
        return None;
    }
    let text = line.text;
    if let Some(name) = missing_library(text) {
        return missing_library_finding(&name);
    }
    if text.starts_with("Unhandled exception") || text.starts_with("Unhandled page fault") {
        return finding(
            "crash",
            Severity::Fatal,
            "Plantage du jeu",
            "Essaie d'abord la traduction « Compatible ». Si le plantage persiste, exporte le journal depuis cet écran.",
            Some(Action::ChangeSetting {
                key: "translation_preset",
                value: "compatible",
            }),
        );
    }
    if text.contains("Unhandled illegal instruction") {
        return finding(
            "illegal-instruction",
            Severity::Fatal,
            "Instruction non prise en charge",
            "Le traducteur actif ne connaît pas une instruction du jeu. Bascule vers l'autre moteur de traduction.",
            None,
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
    if text.contains("No space left on device") {
        return finding(
            "disk-full",
            Severity::Fatal,
            "Stockage plein",
            "Libère de l'espace : Windows ne peut plus écrire dans le préfixe du jeu.",
            Some(Action::FreeStorage),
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
    if line.source == Source::Vkd3d && text.contains("feature level") {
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

/// `import_dll Library X (which is needed by L"Y") not found`
fn missing_library(text: &str) -> Option<String> {
    let rest = text.split_once("Library ")?.1;
    if !rest.ends_with("not found") {
        return None;
    }
    let name = rest.split_whitespace().next()?;
    Some(name.trim_matches('"').to_ascii_lowercase())
}

fn missing_library_finding(name: &str) -> Option<Finding> {
    let stem = name.trim_end_matches(".dll");
    let versioned = |prefix: &str| stem.strip_prefix(prefix).map(str::to_owned);
    // The names of `windows-modules.json`.
    let redistributable = if let Some(version) = versioned("msvcr")
        .or_else(|| versioned("msvcp"))
        .or_else(|| versioned("mfc"))
    {
        let package = match version.trim_end_matches('u') {
            "60" | "42" => "vcrun6",
            // Those of 2002 and 2003 only come with the games.
            "70" | "71" => return game_file_finding(name),
            "80" => "vcrun2005",
            "90" => "vcrun2008",
            "100" => "vcrun2010",
            "110" => "vcrun2012",
            "120" => "vcrun2013",
            _ => "vcrun2022",
        };
        Some(package)
    } else if stem.starts_with("vcruntime") {
        Some("vcrun2022")
    } else {
        [
            ("d3dx9_", "d3dx9"),
            ("d3dx10", "d3dx10"),
            ("d3dx11_", "d3dx11"),
            ("d3dcsx_", "d3dx11"),
            ("d3dcompiler_", "d3dcompiler"),
            ("xaudio2_", "xaudio2"),
            ("x3daudio", "xaudio2"),
            ("xapofx", "xaudio2"),
            ("xactengine", "xact"),
        ]
        .into_iter()
        .find_map(|(prefix, module)| stem.starts_with(prefix).then_some(module))
    };
    match redistributable {
        Some(package) => finding(
            format!("missing-{name}"),
            Severity::Fatal,
            format!("Bibliothèque manquante : {name}"),
            "Microsoft la fournit : installe-la depuis les modules Windows de ce jeu.",
            Some(Action::InstallRedistributable {
                name: package.to_owned(),
            }),
        ),
        None => game_file_finding(name),
    }
}

fn game_file_finding(name: &str) -> Option<Finding> {
    finding(
        format!("missing-{name}"),
        Severity::Fatal,
        format!("Bibliothèque manquante : {name}"),
        "Ce fichier fait normalement partie du jeu. Vérifie que tout le dossier a été importé.",
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_line;

    fn id(line: &str) -> Option<String> {
        diagnose(&parse_line(line)).map(|f| f.id)
    }

    #[test]
    fn missing_runtimes_map_to_an_installable_package() {
        let line = r#"0024:err:module:import_dll Library MSVCP120.dll (which is needed by L"C:\\a.dll") not found"#;
        let finding = diagnose(&parse_line(line)).unwrap();
        assert_eq!(finding.severity, Severity::Fatal);
        assert_eq!(
            finding.action,
            Some(Action::InstallRedistributable {
                name: "vcrun2013".into()
            })
        );
    }

    #[test]
    fn a_missing_game_file_is_not_blamed_on_windows() {
        let line = r#"0024:err:module:import_dll Library engine.dll (which is needed by L"C:\\g.exe") not found"#;
        assert_eq!(diagnose(&parse_line(line)).unwrap().action, None);
    }

    #[test]
    fn graphics_failures_are_recognised() {
        assert_eq!(
            id("err:   DxvkSubmissionQueue: Command submission failed: VK_ERROR_DEVICE_LOST")
                .as_deref(),
            Some("device-lost")
        );
        assert_eq!(
            id("err:   DxvkAdapter: No adapters found").as_deref(),
            Some("no-gpu")
        );
        assert_eq!(
            id("err:   VK_ERROR_OUT_OF_DEVICE_MEMORY").as_deref(),
            Some("out-of-vram")
        );
    }

    #[test]
    fn harmless_noise_is_ignored() {
        for line in [
            "0024:fixme:d3d9:some stub",
            "info:  DXVK: v3.2.1",
            "0024:trace:loaddll:load_dll Loaded engine.dll",
            "the program says Library foo not found",
        ] {
            assert_eq!(id(line), None, "{line}");
        }
    }
}

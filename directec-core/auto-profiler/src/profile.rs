// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::game::{Engine, GameReport, GraphicsApi};
use crate::pe::Arch;
use crate::settings::{Settings, RETIRED};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const PREPARED_CODE: &str = "FEX_ENABLECODECACHINGWIP";
const HIDDEN_HYPERVISOR: &str = "FEX_HIDEHYPERVISORBIT";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hardware {
    pub soc: String,
    pub gpu: String,
    pub ram_mb: u32,
    pub android_api: u32,
    pub page_size: u32,
    pub refresh_hz: f64,
    pub display_width: u32,
    pub display_height: u32,
    pub hdr: bool,
    pub bc_textures: bool,
    pub cpu_features: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GpuFamily {
    Adreno6xx,
    Adreno7xx,
    Adreno8xx,
    Mali,
    Xclipse,
    Powervr,
    Other,
}

impl GpuFamily {
    pub fn is_adreno(self) -> bool {
        matches!(self, Self::Adreno6xx | Self::Adreno7xx | Self::Adreno8xx)
    }
}

impl Hardware {
    pub fn gpu_family(&self) -> GpuFamily {
        let gpu = self.gpu.to_ascii_lowercase();
        if gpu.contains("adreno") {
            let model = gpu
                .split(|c: char| !c.is_ascii_digit())
                .find(|part| part.len() == 3);
            return match model.and_then(|m| m.chars().next()) {
                Some('6') => GpuFamily::Adreno6xx,
                Some('7') => GpuFamily::Adreno7xx,
                Some('8') => GpuFamily::Adreno8xx,
                _ => GpuFamily::Other,
            };
        }
        if gpu.contains("mali") || gpu.contains("immortalis") {
            GpuFamily::Mali
        } else if gpu.contains("xclipse") {
            GpuFamily::Xclipse
        } else if gpu.contains("powervr") || gpu.contains("img ") {
            GpuFamily::Powervr
        } else {
            GpuFamily::Other
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Condition {
    executable: Vec<String>,
    fingerprint: Vec<String>,
    engine: Vec<Engine>,
    api: Vec<GraphicsApi>,
    without_api: Vec<GraphicsApi>,
    arch: Option<Arch>,
    gpu: Vec<GpuFamily>,
    soc: Vec<String>,
    ram_below_mb: Option<u32>,
    ram_at_least_mb: Option<u32>,
    bc_textures: Option<bool>,
    uses_wmv: Option<bool>,
    steam_drm: Option<bool>,
}

impl Condition {
    fn holds(&self, game: &GameReport, hardware: &Hardware) -> bool {
        fn listed<T: PartialEq>(list: &[T], value: &T) -> bool {
            list.is_empty() || list.contains(value)
        }
        listed(&self.executable, &game.executable)
            && listed(&self.fingerprint, &game.fingerprint)
            && listed(&self.engine, &game.engine)
            && (self.api.is_empty() || self.api.iter().any(|a| game.apis.contains(a)))
            && !self.without_api.iter().any(|a| game.apis.contains(a))
            && self.arch.is_none_or(|a| a == game.pe.arch)
            && listed(&self.gpu, &hardware.gpu_family())
            && listed(&self.soc, &hardware.soc)
            && self
                .ram_below_mb
                .is_none_or(|limit| hardware.ram_mb < limit)
            && self
                .ram_at_least_mb
                .is_none_or(|limit| hardware.ram_mb >= limit)
            && self.bc_textures.is_none_or(|b| b == hardware.bc_textures)
            && self.uses_wmv.is_none_or(|b| b == game.uses_wmv)
            && self.steam_drm.is_none_or(|b| b == game.pe.steam_drm)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    #[serde(default)]
    when: Condition,
    set: Map<String, Value>,
    reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileDb {
    schema: u32,
    pub revision: u32,
    rules: Vec<Rule>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub key: String,
    pub value: Value,
    pub reason: String,
    pub by_player: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resolved {
    pub settings: Settings,
    pub decisions: Vec<Decision>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ProfileError {
    Invalid(String),
    UnsupportedSchema(u32),
    BadSignature,
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(why) => write!(f, "invalid profile: {why}"),
            Self::UnsupportedSchema(v) => write!(f, "unsupported profile schema {v}"),
            Self::BadSignature => f.write_str("profile signature does not match"),
        }
    }
}

impl std::error::Error for ProfileError {}

const SCHEMA: u32 = 1;
const PLAYER_REASON: &str = "Choix du joueur";
const NEEDED_REASON: &str = "Le jeu demande une bibliothèque de Microsoft absente de Wine.";

impl ProfileDb {
    pub fn builtin() -> Result<Self, ProfileError> {
        Self::parse(include_bytes!("../profiles.json"))
    }

    pub fn from_signed(
        json: &[u8],
        signature: &[u8; 64],
        public_key: &[u8; 32],
    ) -> Result<Self, ProfileError> {
        VerifyingKey::from_bytes(public_key)
            .and_then(|key| key.verify_strict(json, &Signature::from_bytes(signature)))
            .map_err(|_| ProfileError::BadSignature)?;
        Self::parse(json)
    }

    fn parse(json: &[u8]) -> Result<Self, ProfileError> {
        let db: Self =
            serde_json::from_slice(json).map_err(|e| ProfileError::Invalid(e.to_string()))?;
        if db.schema != SCHEMA {
            return Err(ProfileError::UnsupportedSchema(db.schema));
        }
        for rule in &db.rules {
            merge(&Settings::default(), &rule.set)?;
        }
        Ok(db)
    }

    pub fn resolve(
        &self,
        game: &GameReport,
        hardware: &Hardware,
        player: &Map<String, Value>,
    ) -> Result<Resolved, ProfileError> {
        let mut combined = Map::new();
        let mut decisions: Vec<Decision> = Vec::new();
        let mut needed = Map::new();
        if !game.needed_modules.is_empty() {
            let modules = game.needed_modules.iter();
            let modules: Map<_, _> = modules.map(|id| (id.clone(), true.into())).collect();
            needed.insert("modules".into(), modules.into());
        }
        let mut schedule = Map::new();
        if game.schedule_i
            && game.engine == Engine::Unity
            && game.executable.eq_ignore_ascii_case("Schedule I.exe")
        {
            schedule.insert("use_wined3d".into(), false.into());
            let manual_winmm = player
                .get("dll_overrides")
                .and_then(Value::as_object)
                .is_some_and(|rules| {
                    rules.keys().any(|name| {
                        matches!(name.to_ascii_lowercase().as_str(), "winmm" | "winmm.dll")
                    })
                });
            let local_winmm = player
                .get("modules")
                .and_then(|v| v.get("local-winmm-x64"))
                .and_then(Value::as_bool)
                == Some(true);
            if !manual_winmm && !local_winmm {
                schedule.insert("dll_overrides".into(), serde_json::json!({"winmm": "b"}));
            }
            let mut args = Vec::new();
            let player_args = player
                .get("arguments")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let flags: Vec<_> = player_args
                .split_ascii_whitespace()
                .map(str::to_ascii_lowercase)
                .collect();
            if !flags.iter().any(|flag| flag.starts_with("-force-")) {
                args.push("-force-d3d11");
            }
            if !flags
                .iter()
                .any(|flag| matches!(flag.as_str(), "-screen-width" | "-screen-height"))
            {
                args.push("-screen-width 960 -screen-height 540");
            }
            if !flags
                .iter()
                .any(|flag| flag == "-screen-fullscreen" || flag == "-popupwindow")
            {
                args.push("-screen-fullscreen 0");
            }
            schedule.insert("engine_arguments".into(), args.join(" ").into());
        }
        let sources = self
            .rules
            .iter()
            .filter(|rule| rule.when.holds(game, hardware))
            .map(|rule| (&rule.set, rule.reason.as_str(), false))
            .chain([
                (&needed, NEEDED_REASON, false),
                (
                    &schedule,
                    "Schedule I utilise Direct3D 11 avec DXVK.",
                    false,
                ),
                (player, PLAYER_REASON, true),
            ]);
        for (set, reason, by_player) in sources {
            for (key, value) in set {
                if RETIRED.contains(&key.as_str()) {
                    continue;
                }
                match (combined.get_mut(key), value) {
                    (Some(Value::Object(current)), Value::Object(added)) => {
                        current.extend(added.clone());
                    }
                    _ => {
                        combined.insert(key.clone(), value.clone());
                    }
                }
                decisions.retain(|d| &d.key != key);
                decisions.push(Decision {
                    key: key.clone(),
                    value: combined[key].clone(),
                    reason: reason.to_owned(),
                    by_player,
                });
            }
        }
        let mut settings = merge(&Settings::default(), &combined)?.sanitised();
        for variables in [&mut settings.translation_env, &mut settings.env] {
            variables.remove(PREPARED_CODE);
            if !game.anti_cheats.is_empty() {
                variables.remove(HIDDEN_HYPERVISOR);
            }
        }
        Ok(Resolved {
            settings,
            decisions,
        })
    }
}

fn merge(base: &Settings, changes: &Map<String, Value>) -> Result<Settings, ProfileError> {
    let invalid = |e: serde_json::Error| ProfileError::Invalid(e.to_string());
    let mut value = serde_json::to_value(base).map_err(invalid)?;
    if let Value::Object(fields) = &mut value {
        fields.extend(changes.clone());
    }
    serde_json::from_value(value).map_err(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::AntiCheat;
    use crate::pe::PeInfo;
    use crate::settings::{BcnMode, FrameGen, TranslationPreset, Translator};
    use ed25519_dalek::{Signer, SigningKey};
    use std::collections::BTreeSet;

    fn game(arch: Arch, apis: &[GraphicsApi], engine: Engine) -> GameReport {
        GameReport {
            executable: "game.exe".into(),
            fingerprint: "00".into(),
            pe: PeInfo {
                arch,
                console: false,
                dll: false,
                dotnet: false,
                large_address_aware: true,
                timestamp: 0,
                size_of_image: 0,
                imports: vec![],
                steam_drm: false,
            },
            apis: apis.iter().copied().collect(),
            engine,
            schedule_i: false,
            anti_cheats: BTreeSet::new(),
            enabled_for_linux: BTreeSet::new(),
            uses_steam: false,
            uses_wmv: false,
            redistributables: BTreeSet::new(),
            needed_modules: BTreeSet::new(),
            libraries: BTreeSet::new(),
        }
    }

    fn redmagic() -> Hardware {
        Hardware {
            soc: "SM8850".into(),
            gpu: "Adreno (TM) 840".into(),
            ram_mb: 23_216,
            android_api: 36,
            bc_textures: true,
            ..Default::default()
        }
    }

    fn object(json: &str) -> Map<String, Value> {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn what_a_game_cannot_start_without_is_chosen_and_can_be_refused() {
        let db = ProfileDb::builtin().unwrap();
        let mut game = game(Arch::X86, &[GraphicsApi::D3d9], Engine::Unknown);
        let resolve = |game: &GameReport, player: &str| {
            db.resolve(game, &redmagic(), &object(player)).unwrap()
        };
        assert!(resolve(&game, "{}").settings.modules.is_empty());
        game.needed_modules.insert("vcrun2010".into());
        let resolved = resolve(&game, "{}");
        assert!(resolved.settings.modules["vcrun2010"]);
        assert!(resolved
            .decisions
            .iter()
            .any(|d| d.key == "modules" && !d.by_player));
        let resolved = resolve(&game, r#"{"modules":{"d3dx9":true}}"#);
        assert_eq!(resolved.settings.modules.len(), 2);
        let resolved = resolve(&game, r#"{"modules":{"vcrun2010":false}}"#);
        assert!(!resolved.settings.modules["vcrun2010"]);
    }

    #[test]
    fn the_shipped_database_is_valid() {
        let db = ProfileDb::builtin().unwrap();
        assert!(db.revision >= 1);
        assert!(db.rules.iter().all(|r| !r.reason.is_empty()));
    }

    #[test]
    fn gpu_families_are_told_apart() {
        let family = |gpu: &str| {
            Hardware {
                gpu: gpu.into(),
                ..Default::default()
            }
            .gpu_family()
        };
        assert_eq!(family("Adreno (TM) 840"), GpuFamily::Adreno8xx);
        assert_eq!(family("Turnip Adreno (TM) 740"), GpuFamily::Adreno7xx);
        assert_eq!(family("Adreno (TM) 660"), GpuFamily::Adreno6xx);
        assert_eq!(family("Mali-G78"), GpuFamily::Mali);
        assert_eq!(family("Immortalis-G925"), GpuFamily::Mali);
        assert_eq!(family("Samsung Xclipse 950"), GpuFamily::Xclipse);
        assert_eq!(family("SwiftShader"), GpuFamily::Other);
    }

    #[test]
    fn the_memory_announced_depends_on_the_phone() {
        let db = ProfileDb::builtin().unwrap();
        let game = game(Arch::X64, &[GraphicsApi::D3d12], Engine::Unreal);
        let announced = |gpu: &str, ram_mb: u32| {
            let phone = Hardware {
                gpu: gpu.into(),
                ram_mb,
                ..Default::default()
            };
            let resolved = db.resolve(&game, &phone, &Map::new()).unwrap();
            assert!(resolved
                .decisions
                .iter()
                .any(|d| d.key == "vram_limit_mb" && !d.by_player));
            resolved.settings.vram_limit_mb
        };
        for gpu in ["Adreno (TM) 650", "Mali-G78", "Mali-G610 MC6"] {
            assert_eq!(announced(gpu, 11_300), 4096);
        }
        for gpu in ["Adreno (TM) 750", "Samsung Xclipse 950"] {
            assert_eq!(announced(gpu, 15_200), 6144);
        }
        assert_eq!(announced("Immortalis-G720", 15_200), 4096);
        assert_eq!(announced("Adreno (TM) 840", 23_216), 8192);
        assert_eq!(announced("Mali-G610 MC6", 7_400), 2048);
        assert_eq!(announced("Adreno (TM) 650", 5_500), 2048);
    }

    #[test]
    fn a_64_bit_game_computes_with_every_digit() {
        let db = ProfileDb::builtin().unwrap();
        for (arch, is_exact) in [(Arch::X64, true), (Arch::X86, false)] {
            let game = game(arch, &[GraphicsApi::D3d11], Engine::Unknown);
            let resolved = db.resolve(&game, &redmagic(), &Map::new()).unwrap();
            assert_eq!(resolved.settings.exact_x87, is_exact);
        }
    }

    #[test]
    fn nothing_is_hidden_from_an_anti_cheat() {
        let db = ProfileDb::builtin().unwrap();
        let variables = r#"{"FEX_HIDEHYPERVISORBIT":"1","FEX_MAXINST":"500"}"#;
        let player = object(&format!(
            r#"{{"translation_env":{variables},"env":{variables}}}"#
        ));
        let mut game = game(Arch::X64, &[GraphicsApi::D3d11], Engine::Unknown);
        let resolve = |game: &GameReport| {
            let settings = db.resolve(game, &redmagic(), &player).unwrap().settings;
            [settings.translation_env, settings.env]
        };
        for variables in resolve(&game) {
            assert_eq!(variables[HIDDEN_HYPERVISOR], "1");
        }
        game.anti_cheats.insert(AntiCheat::EasyAntiCheat);
        for variables in resolve(&game) {
            assert!(!variables.contains_key(HIDDEN_HYPERVISOR));
            assert_eq!(variables["FEX_MAXINST"], "500");
        }
    }

    #[test]
    fn no_game_uses_the_code_that_makes_them_fall() {
        let db = ProfileDb::builtin().unwrap();
        let variables = r#"{"FEX_ENABLECODECACHINGWIP":"1","FEX_MAXINST":"500"}"#;
        let player = object(&format!(
            r#"{{"translation_env":{variables},"env":{variables}}}"#
        ));
        let game = game(Arch::X64, &[GraphicsApi::D3d12], Engine::Unknown);
        let settings = db.resolve(&game, &redmagic(), &player).unwrap().settings;
        for variables in [settings.translation_env, settings.env] {
            assert_eq!(variables.keys().collect::<Vec<_>>(), ["FEX_MAXINST"]);
        }
    }

    #[test]
    fn the_player_always_has_the_last_word() {
        let db = ProfileDb::builtin().unwrap();
        let player =
            object(r#"{"translation_preset":"extreme","translator32":"box64","fps_cap":60}"#);
        let resolved = db
            .resolve(
                &game(Arch::X86, &[GraphicsApi::D3d9], Engine::MtFramework),
                &redmagic(),
                &player,
            )
            .unwrap();
        assert_eq!(
            resolved.settings.translation_preset,
            TranslationPreset::Extreme
        );
        assert_eq!(resolved.settings.translator32, Translator::Box64);
        assert_eq!(resolved.settings.fps_cap, 60);
        let by_player = resolved.decisions.iter().filter(|d| d.by_player).count();
        assert_eq!(by_player, 3);
    }

    #[test]
    fn environment_entries_accumulate() {
        let db: ProfileDb = serde_json::from_str(
            r#"{"schema":1,"revision":1,"rules":[
                {"set":{"env":{"A":"1","B":"1"}},"reason":"x"},
                {"set":{"env":{"B":"2"}},"reason":"y"}]}"#,
        )
        .unwrap();
        let resolved = db
            .resolve(
                &game(Arch::X64, &[], Engine::Unknown),
                &redmagic(),
                &object(r#"{"env":{"C":"3"}}"#),
            )
            .unwrap();
        let env: Vec<_> = resolved.settings.env.into_iter().collect();
        assert_eq!(
            env,
            [("A", "1"), ("B", "2"), ("C", "3")].map(|(k, v)| (k.to_owned(), v.to_owned()))
        );
    }

    #[test]
    fn mistakes_in_rules_are_rejected_at_load_time() {
        for rule in [
            r#"{"set":{"no_such_setting":1},"reason":"x"}"#,
            r#"{"set":{"bcn_mode":"banana"},"reason":"x"}"#,
            r#"{"when":{"engin":["unity"]},"set":{},"reason":"x"}"#,
        ] {
            let json = format!(r#"{{"schema":1,"revision":1,"rules":[{rule}]}}"#);
            assert!(matches!(
                ProfileDb::parse(json.as_bytes()),
                Err(ProfileError::Invalid(_))
            ));
        }
        assert!(matches!(
            ProfileDb::parse(br#"{"schema":9,"revision":1,"rules":[]}"#),
            Err(ProfileError::UnsupportedSchema(9))
        ));
    }

    #[test]
    fn only_signed_updates_are_accepted() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let json = br#"{"schema":1,"revision":2,"rules":[]}"#;
        let signature = key.sign(json).to_bytes();
        let public = key.verifying_key().to_bytes();
        assert_eq!(
            ProfileDb::from_signed(json, &signature, &public)
                .unwrap()
                .revision,
            2
        );
        let tampered = br#"{"schema":1,"revision":3,"rules":[]}"#;
        assert_eq!(
            ProfileDb::from_signed(tampered, &signature, &public).unwrap_err(),
            ProfileError::BadSignature
        );
    }

    #[test]
    fn old_games_are_shown_as_borderless_gaming_does() {
        use GraphicsApi::*;
        let db = ProfileDb::builtin().unwrap();
        let is_exclusive = |apis: &[GraphicsApi], player: &str| {
            let game = game(Arch::X86, apis, Engine::Unknown);
            let player = serde_json::from_str(player).unwrap();
            let resolved = db.resolve(&game, &Hardware::default(), &player).unwrap();
            resolved.settings.exclusive_screen
        };
        for old in [&[Ddraw][..], &[D3d8], &[D3d9], &[D3d9, Opengl]] {
            assert!(!is_exclusive(old, "{}"), "{old:?}");
        }
        for recent in [&[D3d11][..], &[D3d9, D3d11], &[D3d12], &[Vulkan], &[]] {
            assert!(is_exclusive(recent, "{}"), "{recent:?}");
        }
        assert!(is_exclusive(&[D3d9], r#"{"exclusive_screen":true}"#));
    }

    #[test]
    fn choices_of_older_versions_are_still_understood() {
        let db = ProfileDb::builtin().unwrap();
        let game = game(Arch::X64, &[GraphicsApi::D3d11], Engine::Unity);
        let resolve = |player: &str| {
            let resolved = db.resolve(&game, &redmagic(), &object(player));
            resolved.unwrap()
        };
        let old = resolve(
            r#"{"render_scale":67,"upscaler":"spatial","sharpness":60,"frame_gen":"adaptive"}"#,
        );
        assert_eq!(old.settings.frame_gen, FrameGen::X2);
        assert!(!(old.decisions.iter()).any(|made| RETIRED.contains(&made.key.as_str())));
        assert_eq!(
            resolve(r#"{"frame_gen":"x4"}"#).settings.frame_gen,
            FrameGen::X3
        );
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let db: ProfileDb =
            serde_json::from_str(r#"{"schema":1,"revision":1,"rules":[]}"#).unwrap();
        let resolved = db
            .resolve(
                &game(Arch::X64, &[], Engine::Unknown),
                &redmagic(),
                &object(r#"{"fps_cap":5000,"shader_cache_mb":1,"bcn_mode":"none"}"#),
            )
            .unwrap();
        assert_eq!(resolved.settings.fps_cap, 480);
        assert_eq!(resolved.settings.shader_cache_mb, 512);
        assert_eq!(resolved.settings.bcn_mode, BcnMode::None);
    }
}

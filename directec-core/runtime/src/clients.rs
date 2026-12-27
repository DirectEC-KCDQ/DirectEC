// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::environment::{Env, Tuning};
use crate::prefix::HOME;
use directec_auto_profiler::TranslationPreset;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

const FEX_FOLDER: &str = ".fex-emu";
const FEX_LOCATION: &str = "FEX_APP_CONFIG_LOCATION";
const BOX64_FILE: &str = "drive_c/users/steamuser/.box64rc";

const PROGRAMS: [&str; 11] = [
    "steam.exe",
    "steamwebhelper.exe",
    "steamservice.exe",
    "GameOverlayUI.exe",
    "GameOverlayUI64.exe",
    "EpicGamesLauncher.exe",
    "EpicWebHelper.exe",
    "EpicOnlineServices.exe",
    "EpicOnlineServicesHost.exe",
    "EpicOnlineServicesUserHelper.exe",
    "EOSOverlayRenderer-Win64-Shipping.exe",
];

const CACHE: &str = "DiskCachePath";
const CACHE_LIMIT: &str = "DiskCacheMaxFileSize";
const CLIENT_LIMIT: u64 = 1 << 30;

const FEX: [(&str, &str); 15] = [
    ("DiskCache", "1"),
    (CACHE, ""),
    (CACHE_LIMIT, ""),
    ("EnableCodeCachingWIP", "0"),
    ("HalfBarrierTSOEnabled", "1"),
    ("MaxInst", "5000"),
    ("MemcpySetTSOEnabled", "0"),
    ("MonoHacks", "1"),
    ("Multiblock", "1"),
    ("SMCChecks", "mtrack"),
    ("StrictInProcessSplitLocks", "0"),
    ("TSOEnabled", "1"),
    ("VectorTSOEnabled", "0"),
    ("VolatileMetadata", "1"),
    ("X87ReducedPrecision", "0"),
];

const BOX64: [(&str, &str); 14] = [
    ("BOX64_DYNAREC_ALIGNED_ATOMICS", "0"),
    ("BOX64_DYNAREC_BIGBLOCK", "2"),
    ("BOX64_DYNAREC_CALLRET", "2"),
    ("BOX64_DYNAREC_DIRTY", "0"),
    ("BOX64_DYNAREC_DIV0", "0"),
    ("BOX64_DYNAREC_FASTNAN", "1"),
    ("BOX64_DYNAREC_FASTROUND", "1"),
    ("BOX64_DYNAREC_FORWARD", "128"),
    ("BOX64_DYNAREC_NATIVEFLAGS", "1"),
    ("BOX64_DYNAREC_PAUSE", "0"),
    ("BOX64_DYNAREC_SAFEFLAGS", "1"),
    ("BOX64_DYNAREC_STRONGMEM", "0"),
    ("BOX64_DYNAREC_WAIT", "1"),
    ("BOX64_DYNAREC_X87DOUBLE", "0"),
];

type Options = BTreeMap<&'static str, String>;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ClientOptions {
    fex_game: Options,
    fex_client: Options,
    box64_client: Options,
}

#[derive(Serialize)]
struct File<'a> {
    #[serde(rename = "Config")]
    options: &'a Options,
}

fn variable(option: &str) -> String {
    format!("FEX_{}", option.to_ascii_uppercase())
}

impl ClientOptions {
    pub(crate) fn split(env: &mut Env, home: &Path) -> Option<Self> {
        let stable = Tuning::of(TranslationPreset::Stable);
        let mut options = Self::default();
        for (name, usual) in BOX64 {
            if let Some(asked) = env.get(name) {
                let safe = stable.box64.get(name).map_or(usual, String::as_str);
                if safe != asked {
                    options.box64_client.insert(name, safe.to_owned());
                }
            }
        }
        let separate_cache = env.contains_key(&variable(CACHE))
            && env.contains_key(&variable(CACHE_LIMIT))
            && env.get("FEX_DISKCACHE").is_none_or(|v| v == "1");
        let mut is_same = !separate_cache;
        for (name, usual) in FEX {
            let Some(asked) = env.get(&variable(name)) else {
                continue;
            };
            let safe = match name {
                CACHE => format!("{}-client/", asked.trim_end_matches('/')),
                CACHE_LIMIT => {
                    let asked = asked.parse().unwrap_or(CLIENT_LIMIT);
                    CLIENT_LIMIT.min(asked).to_string()
                }
                _ => stable
                    .fex
                    .get(&variable(name))
                    .map_or(usual, String::as_str)
                    .to_owned(),
            };
            is_same &= matches!(name, CACHE | CACHE_LIMIT) || safe == *asked;
            options.fex_game.insert(name, asked.clone());
            options.fex_client.insert(name, safe);
        }
        if is_same {
            options.fex_game.clear();
            options.fex_client.clear();
        } else {
            for name in options.fex_game.keys() {
                env.remove(&variable(name));
            }
            let folder = home.join(FEX_FOLDER);
            let windows = folder.to_string_lossy().replace('/', "\\");
            env.insert(FEX_LOCATION.into(), format!("Z:{windows}\\"));
        }
        (options != Self::default()).then_some(options)
    }

    pub(crate) fn linux_cache(env: &mut Env, home: &Path) -> Option<Self> {
        let path = env.get(&variable(CACHE))?.clone();
        let limit = env.get(&variable(CACHE_LIMIT))?.parse::<u64>().ok()?;
        let mut options = Self::default();
        options.fex_game.insert(CACHE, path.clone());
        options.fex_game.insert(CACHE_LIMIT, limit.to_string());
        options
            .fex_client
            .insert(CACHE, format!("{}-client/", path.trim_end_matches('/')));
        options
            .fex_client
            .insert(CACHE_LIMIT, limit.min(CLIENT_LIMIT).to_string());
        env.remove(&variable(CACHE));
        env.remove(&variable(CACHE_LIMIT));
        let home = home.to_string_lossy().replace('\\', "/");
        env.insert(
            FEX_LOCATION.into(),
            format!("{}/{FEX_FOLDER}/", home.trim_end_matches('/')),
        );
        Some(options)
    }

    pub(crate) fn write(options: Option<&Self>, prefix: &Path) -> io::Result<()> {
        let folder = prefix.join(HOME).join(FEX_FOLDER);
        let list = prefix.join(BOX64_FILE);
        for removed in [fs::remove_dir_all(&folder), fs::remove_file(&list)] {
            match removed {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        let Some(options) = options else {
            return Ok(());
        };
        if !options.fex_client.is_empty() {
            let clients = folder.join("AppConfig");
            fs::create_dir_all(&clients)?;
            let text = |options| serde_json::to_string_pretty(&File { options });
            fs::write(folder.join("Config.json"), text(&options.fex_game)?)?;
            for program in PROGRAMS {
                let name = format!("{program}.json");
                fs::write(clients.join(name), text(&options.fex_client)?)?;
            }
        }
        if !options.box64_client.is_empty() && list.parent().is_some_and(Path::is_dir) {
            let lines = options.box64_client.iter();
            let lines: String = lines
                .map(|(name, value)| format!("{name}={value}\n"))
                .collect();
            let parts = PROGRAMS.map(|program| format!("[{program}]\n{lines}"));
            fs::write(list, parts.concat())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const PLAYER: &str = "/p/home";

    fn environment(pairs: &[(&str, &str)]) -> Env {
        let mut env = Tuning::of(TranslationPreset::Extreme).fex;
        let more = [("FEX_DISKCACHEPATH", "/c/fex/")];
        env.extend(
            more.iter()
                .chain(pairs)
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
        );
        env
    }

    #[test]
    fn every_option_of_a_preset_can_be_given_to_one_program() {
        let presets = [
            TranslationPreset::Extreme,
            TranslationPreset::Performance,
            TranslationPreset::Stable,
            TranslationPreset::Compatible,
        ];
        for tuning in presets.map(Tuning::of) {
            for name in tuning.fex.keys() {
                assert!(FEX.iter().any(|(o, _)| variable(o) == *name), "{name}");
            }
            for name in tuning.box64.keys() {
                assert!(BOX64.iter().any(|(o, _)| o == name), "{name}");
            }
        }
    }

    #[test]
    fn the_client_of_a_store_keeps_safe_options() {
        let mut env = environment(&[
            ("FEX_SMCCHECKS", "none"),
            ("FEX_ENABLECODECACHINGWIP", "1"),
            ("FEX_HOSTFEATURES", "disablesve"),
        ]);
        let options = ClientOptions::split(&mut env, Path::new(PLAYER)).unwrap();
        let left: Vec<_> = env.keys().map(String::as_str).collect();
        assert_eq!(left, [FEX_LOCATION, "FEX_HOSTFEATURES"]);
        assert_eq!(env[FEX_LOCATION], "Z:\\p\\home\\.fex-emu\\");

        let prefix = tempfile::tempdir().unwrap();
        let folder = prefix.path().join(HOME).join(FEX_FOLDER);
        ClientOptions::write(Some(&options), prefix.path()).unwrap();
        let read = |name: &str| -> Value {
            let text = fs::read_to_string(folder.join(name)).unwrap();
            serde_json::from_str::<Value>(&text).unwrap()["Config"].clone()
        };
        let game = read("Config.json");
        assert_eq!(game["SMCChecks"], "none");
        assert_eq!(game["TSOEnabled"], "0");
        assert_eq!(game["DiskCachePath"], "/c/fex/");
        for program in ["steam.exe", "steamwebhelper.exe", "EpicWebHelper.exe"] {
            let client = read(&format!("AppConfig/{program}.json"));
            assert_eq!(client["SMCChecks"], "mtrack");
            assert_eq!(client["TSOEnabled"], "1");
            assert_eq!(client["EnableCodeCachingWIP"], "0");
            assert_eq!(client["DiskCachePath"], "/c/fex-client/");
            let names = |value: &Value| -> Vec<String> {
                value.as_object().unwrap().keys().cloned().collect()
            };
            assert_eq!(names(&client), names(&game));
        }
        ClientOptions::write(None, prefix.path()).unwrap();
        assert!(!folder.exists());
    }

    #[test]
    fn the_client_of_a_store_does_not_take_the_room_of_a_game() {
        const LIMIT: &str = "FEX_DISKCACHEMAXFILESIZE";
        let mut env = environment(&[(LIMIT, "17179869184")]);
        let options = ClientOptions::split(&mut env, Path::new(PLAYER)).unwrap();
        assert!(!env.contains_key(LIMIT));
        assert_eq!(options.fex_game["DiskCacheMaxFileSize"], "17179869184");
        assert_eq!(options.fex_client["DiskCacheMaxFileSize"], "1073741824");
        let mut env = environment(&[(LIMIT, "1000")]);
        let options = ClientOptions::split(&mut env, Path::new(PLAYER)).unwrap();
        assert_eq!(options.fex_client["DiskCacheMaxFileSize"], "1000");
        let mut env = Tuning::of(TranslationPreset::Stable).fex;
        env.insert(LIMIT.into(), "17179869184".into());
        let before = env.clone();
        assert_eq!(ClientOptions::split(&mut env, Path::new(PLAYER)), None);
        assert_eq!(env, before);
    }

    #[test]
    fn box64_reads_its_options_for_the_client() {
        let mut env = Tuning::of(TranslationPreset::Extreme).box64;
        let before = env.clone();
        let options = ClientOptions::split(&mut env, Path::new(PLAYER)).unwrap();
        assert_eq!(env, before);

        let prefix = tempfile::tempdir().unwrap();
        let list = prefix.path().join(BOX64_FILE);
        ClientOptions::write(Some(&options), prefix.path()).unwrap();
        assert!(!list.exists());
        fs::create_dir_all(list.parent().unwrap()).unwrap();
        ClientOptions::write(Some(&options), prefix.path()).unwrap();
        let text = fs::read_to_string(&list).unwrap();
        let (_, pages) = text.split_once("[steamwebhelper.exe]\n").unwrap();
        let pages: Vec<_> = pages.lines().take_while(|l| !l.starts_with('[')).collect();
        assert!(pages.contains(&"BOX64_DYNAREC_SAFEFLAGS=1"));
        assert!(pages.contains(&"BOX64_DYNAREC_STRONGMEM=1"));
        assert!(pages.contains(&"BOX64_DYNAREC_DIRTY=0"));
        ClientOptions::write(None, prefix.path()).unwrap();
        assert!(!list.exists());
    }

    #[test]
    fn nothing_changes_for_a_game_with_the_same_options() {
        let mut env = Tuning::of(TranslationPreset::Stable).fex;
        env.insert("FEX_DISKCACHEPATH".into(), "/c/fex/".into());
        env.extend(Tuning::of(TranslationPreset::Stable).box64);
        let before = env.clone();
        assert_eq!(ClientOptions::split(&mut env, Path::new(PLAYER)), None);
        assert_eq!(env, before);
    }

    #[test]
    fn stable_steam_and_game_keep_separate_budgets_on_both_engines() {
        for linux in [false, true] {
            for cap in [0_u64, 1 << 29, 16 << 30] {
                let root = tempfile::tempdir().unwrap();
                let home = root.path().join(HOME);
                let mut env = Tuning::of(TranslationPreset::Stable).fex;
                env.insert("FEX_DISKCACHE".into(), "1".into());
                env.insert(variable(CACHE), "/c/options-01/".into());
                env.insert(variable(CACHE_LIMIT), cap.to_string());
                let options = if linux {
                    ClientOptions::linux_cache(&mut env, &home)
                } else {
                    ClientOptions::split(&mut env, &home)
                }
                .unwrap();
                assert!(!env.contains_key(&variable(CACHE_LIMIT)));
                assert!(!env.contains_key(&variable(CACHE)));
                if linux {
                    let home = home.to_string_lossy().replace('\\', "/");
                    assert_eq!(
                        env[FEX_LOCATION],
                        format!("{}/{FEX_FOLDER}/", home.trim_end_matches('/'))
                    );
                }
                ClientOptions::write(Some(&options), root.path()).unwrap();
                let config = |name: &str| -> Value {
                    let bytes = fs::read(home.join(FEX_FOLDER).join(name)).unwrap();
                    serde_json::from_slice::<Value>(&bytes).unwrap()["Config"].clone()
                };
                assert_eq!(config("Config.json")[CACHE_LIMIT], cap.to_string());
                for program in ["steam.exe", "steamwebhelper.exe"] {
                    let client = config(&format!("AppConfig/{program}.json"));
                    assert_eq!(client[CACHE], "/c/options-01-client/");
                    assert_eq!(client[CACHE_LIMIT], cap.min(CLIENT_LIMIT).to_string());
                }
            }
        }
    }
}

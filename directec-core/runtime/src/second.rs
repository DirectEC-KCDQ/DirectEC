// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::environment::Env;
use crate::plan::text;
use directec_components::Component;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const MEETING: &str = ".fex-emu/Server";

const OF_THE_PHONE: [&str; 6] = [
    "FONTCONFIG_PATH",
    "HODLL",
    "LD_LIBRARY_PATH",
    "LD_PRELOAD",
    "WINELOADER",
    "XKB_CONFIG_ROOT",
];

pub(crate) fn linux_of(wine: &Component) -> Option<PathBuf> {
    let layout = wine.info.wine.as_ref()?;
    Some(wine.path.join(layout.linux.as_ref()?))
}

pub(crate) fn settle(wine: &Component, linux: &Path, env: &mut Env) -> Vec<String> {
    for name in OF_THE_PHONE {
        env.remove(name);
    }
    env.insert("FEX_ROOTFS".into(), text(&linux.join("root")));
    let bin = wine.path.join("bin");
    env.insert("PATH".into(), format!("{}:/bin:/usr/bin", text(&bin)));
    vec![text(&linux.join("FEX")), text(&bin.join("wine"))]
}

pub(crate) fn offer_anti_cheats(all: &Path, env: &mut Env) {
    for (folder, library, name) in [
        (
            "be",
            "v1/lib64/wine/beclient_x64.so",
            "PROTON_BATTLEYE_RUNTIME",
        ),
        ("eac", "v2/lib64/easyanticheat_x64.so", "PROTON_EAC_RUNTIME"),
    ] {
        let runtime = all.join(folder);
        if !runtime.join(library).is_file() {
            continue;
        }
        env.entry(name.into()).or_insert_with(|| text(&runtime));
        if folder == "be" {
            let rules = env.entry("WINEDLLOVERRIDES".into()).or_default();
            for module in ["beclient", "beclient_x64"] {
                let is_told = (rules.split(';'))
                    .filter_map(|rule| rule.split_once('='))
                    .any(|(names, _)| names.split(',').any(|name| name == module));
                if !is_told {
                    let between = if rules.is_empty() { "" } else { ";" };
                    rules.push_str(&format!("{between}{module}=b,n"));
                }
            }
        }
    }
}

pub(crate) fn prepare_meeting(home: &Path) -> io::Result<()> {
    fs::create_dir_all(home.join(MEETING))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(files: &[&str], given: &[(&str, &str)]) -> (tempfile::TempDir, Env) {
        let root = tempfile::tempdir().unwrap();
        for file in files {
            let file = root.path().join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "official").unwrap();
        }
        let mut env: Env = (given.iter())
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        offer_anti_cheats(root.path(), &mut env);
        (root, env)
    }

    const BRIDGE: &str = "be/v1/lib64/wine/beclient_x64.so";

    #[test]
    fn the_official_anti_cheats_are_shown_to_wine_when_they_are_there() {
        let rules = [("WINEDLLOVERRIDES", "mshtml=d")];
        let (root, env) = with(&[BRIDGE, "eac/v2/lib64/easyanticheat_x64.so"], &rules);
        assert_eq!(
            env["PROTON_BATTLEYE_RUNTIME"],
            text(&root.path().join("be"))
        );
        assert_eq!(env["PROTON_EAC_RUNTIME"], text(&root.path().join("eac")));
        assert_eq!(
            env["WINEDLLOVERRIDES"],
            "mshtml=d;beclient=b,n;beclient_x64=b,n"
        );
    }

    #[test]
    fn a_game_without_them_is_started_as_before() {
        let rules = [("WINEDLLOVERRIDES", "mshtml=d")];
        for files in [&[][..], &["be/BEClient_x64.so", "eac/readme"]] {
            let (_root, env) = with(files, &rules);
            assert_eq!(env.len(), 1, "{env:?}");
            assert_eq!(env["WINEDLLOVERRIDES"], "mshtml=d");
        }
    }

    #[test]
    fn the_choice_of_the_player_wins() {
        let given = [
            ("PROTON_BATTLEYE_RUNTIME", "/elsewhere"),
            ("WINEDLLOVERRIDES", "beclient_x64=n"),
        ];
        let (_root, env) = with(&[BRIDGE], &given);
        assert_eq!(env["PROTON_BATTLEYE_RUNTIME"], "/elsewhere");
        assert_eq!(env["WINEDLLOVERRIDES"], "beclient_x64=n;beclient=b,n");
    }
}

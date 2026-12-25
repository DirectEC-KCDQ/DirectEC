// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const GAMES: &str = "DIRECTEC_GAMES";
const COMMON: &str = "/steamapps/common/";

static OWN: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    let games = std::env::var_os(GAMES)?;
    let command = std::fs::read("/proc/self/cmdline").ok()?;
    find(games.as_bytes(), &command).map(Path::to_path_buf)
});

fn find<'a>(games: &'a [u8], command: &[u8]) -> Option<&'a Path> {
    let command = String::from_utf8_lossy(command).replace('\\', "/");
    let command = command.to_lowercase();
    let (_, rest) = command.split_once(COMMON)?;
    let folder = rest.split(['/', '\0']).next()?;
    games.split(|&byte| byte == b'\n').find_map(|line| {
        let tab = line.iter().position(|&byte| byte == b'\t')?;
        let (name, caches) = (&line[..tab], &line[tab + 1..]);
        let is_it = String::from_utf8_lossy(name).to_lowercase() == folder;
        is_it.then(|| Path::new(OsStr::from_bytes(caches)))
    })
}

pub fn folder(variable: &str, inside: &str) -> Option<PathBuf> {
    let usual = std::env::var_os(variable).filter(|folder: &OsString| !folder.is_empty())?;
    Some(match &*OWN {
        Some(own) => own.join(inside),
        None => usual.into(),
    })
}

#[cfg(target_os = "android")]
pub fn tell_the_driver() {
    const MESA: &str = "MESA_SHADER_CACHE_DIR";
    if let Some(folder) = OWN.is_some().then(|| folder(MESA, "gpu")).flatten() {
        std::env::set_var(MESA, folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_started_by_steam_has_its_own_caches() {
        let games = "BlackMythWukong\t/files/cache/aa\nDark Souls III\t/files/cache/bb".as_bytes();
        let found =
            |command: &str| find(games, command.as_bytes()).map(|path| path.to_str().unwrap());
        assert_eq!(
            found("wine\0Z:\\d\\SteamApps\\common\\blackmythwukong\\b1\\Binaries\\b1.exe\0-x\0"),
            Some("/files/cache/aa")
        );
        assert_eq!(
            found("C:/steam/steamapps/common/Dark Souls III/Game/ds3.exe\0"),
            Some("/files/cache/bb")
        );
        assert_eq!(found("C:\\Steam\\steam.exe\0"), None);
        assert_eq!(found("C:\\steamapps\\common\\Else\\a.exe\0"), None);
        assert_eq!(found("C:\\steamapps\\common\\Dark Souls\\a.exe\0"), None);
    }
}

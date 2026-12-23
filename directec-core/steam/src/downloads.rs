// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! How fast the client downloads. It must not be running: it writes its
//! settings again when it ends.

use crate::vdf;
use serde::Deserialize;
use std::fs;
use std::io;
use std::path::Path;

/// Where the client keeps its limit, in kilobits per second.
const LIMIT: [&str; 5] = [
    "InstallConfigStore",
    "Software",
    "Valve",
    "Steam",
    "DownloadThrottleKbps",
];
/// One megabyte per second.
const SLOW: &str = "8000";
/// Read by the client when it starts. A connection is added as long as it does
/// not slow the others down, and each has its own flow.
const MANY_CONNECTIONS: [&str; 2] = [
    "@nClientDownloadEnableHTTP2PlatformWindows 0",
    "@fDownloadRateImprovementToAddAnotherConnection 1.0",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Speed {
    /// Leaves most of the connection to the rest.
    Slow,
    /// The client decides, within the limit the player may have set in it.
    Automatic,
    Extreme,
}

pub fn set_speed(root: &Path, speed: Speed) -> io::Result<()> {
    set_limit(&root.join("config/config.vdf"), speed)?;
    set_connections(&root.join("steam_dev.cfg"), speed == Speed::Extreme)
}

/// The file also holds what connects the account: only the limit is touched, and
/// nothing is written unless the whole file was understood.
fn set_limit(path: &Path, speed: Speed) -> io::Result<()> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        // Written by the client the first time it runs.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let limit = vdf::Table::parse(&text)
        .at(&LIMIT[..LIMIT.len() - 1])
        .and_then(|steam| steam.text(LIMIT[LIMIT.len() - 1]).map(str::to_owned));
    let wanted = match speed {
        Speed::Slow => Some(SLOW),
        // One that is not ours was chosen in Steam.
        Speed::Automatic if limit.as_deref() != Some(SLOW) => return Ok(()),
        Speed::Automatic | Speed::Extreme => None,
    };
    if limit.as_deref() == wanted {
        return Ok(());
    }
    match vdf::with_text(&text, &LIMIT, wanted) {
        Some(changed) => replace(path, &changed),
        None => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "damaged settings",
        )),
    }
}

/// Other lines are those of the player.
fn set_connections(path: &Path, are_many: bool) -> io::Result<()> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let is_ours = |line: &&str| MANY_CONNECTIONS.contains(&line.trim());
    let mut lines: Vec<&str> = text.lines().filter(|line| !is_ours(line)).collect();
    if are_many {
        lines.extend(MANY_CONNECTIONS);
    } else if lines.len() == text.lines().count() {
        return Ok(());
    }
    if lines.is_empty() {
        return fs::remove_file(path);
    }
    replace(path, &(lines.join("\n") + "\n"))
}

/// Never half written.
fn replace(path: &Path, text: &str) -> io::Result<()> {
    let new = path.with_extension("directec");
    fs::write(&new, text)?;
    fs::rename(&new, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\
        \t\t\t\t\"AutoUpdateWindowEnabled\"\t\t\"0\"\n\t\t\t\t\"ConnectCache\"\n\t\t\t\t{\n\t\t\t\t\t\"a1\"\t\t\"kept \\\"as is\\\"\"\n\t\t\t\t}\n\
        \t\t\t}\n\t\t}\n\t}\n\t\"Music\" { }\n}\n";

    fn client() -> (tempfile::TempDir, std::path::PathBuf) {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("config")).unwrap();
        let config = root.path().join("config/config.vdf");
        fs::write(&config, CONFIG).unwrap();
        (root, config)
    }

    #[test]
    fn each_speed_leaves_no_trace_of_the_others() {
        let (root, config) = client();
        let read = || fs::read_to_string(&config).unwrap();
        let connections = root.path().join("steam_dev.cfg");
        set_speed(root.path(), Speed::Automatic).unwrap();
        assert_eq!(read(), CONFIG);
        assert!(!connections.exists());

        set_speed(root.path(), Speed::Slow).unwrap();
        assert_eq!(
            vdf::Table::parse(&read())
                .at(&LIMIT[..4])
                .unwrap()
                .text(LIMIT[4]),
            Some(SLOW)
        );
        assert!(read().contains("\"a1\"\t\t\"kept \\\"as is\\\"\""));
        let slow = read();
        set_speed(root.path(), Speed::Slow).unwrap();
        assert_eq!(read(), slow);

        set_speed(root.path(), Speed::Extreme).unwrap();
        assert_eq!(read(), CONFIG);
        assert_eq!(
            fs::read_to_string(&connections).unwrap(),
            MANY_CONNECTIONS.join("\n") + "\n"
        );
        set_speed(root.path(), Speed::Extreme).unwrap();
        assert_eq!(fs::read_to_string(&connections).unwrap().lines().count(), 2);
        set_speed(root.path(), Speed::Automatic).unwrap();
        assert!(!connections.exists());
    }

    #[test]
    fn what_the_player_wrote_is_kept() {
        let (root, config) = client();
        let own = vdf::with_text(CONFIG, &LIMIT, Some("20000")).unwrap();
        fs::write(&config, &own).unwrap();
        let connections = root.path().join("steam_dev.cfg");
        fs::write(&connections, "bPromptForDummyFiles 1\n").unwrap();
        set_speed(root.path(), Speed::Automatic).unwrap();
        assert_eq!(fs::read_to_string(&config).unwrap(), own);
        set_speed(root.path(), Speed::Extreme).unwrap();
        assert_eq!(fs::read_to_string(&config).unwrap(), CONFIG);
        set_speed(root.path(), Speed::Automatic).unwrap();
        assert_eq!(
            fs::read_to_string(&connections).unwrap(),
            "bPromptForDummyFiles 1\n"
        );
    }

    #[test]
    fn damaged_settings_are_not_written_again() {
        let (root, config) = client();
        let cut = &CONFIG[..CONFIG.len() - 20];
        fs::write(&config, cut).unwrap();
        assert!(set_speed(root.path(), Speed::Slow).is_err());
        assert_eq!(fs::read_to_string(&config).unwrap(), cut);
        fs::remove_file(&config).unwrap();
        set_speed(root.path(), Speed::Slow).unwrap();
        assert!(!config.exists());
    }
}

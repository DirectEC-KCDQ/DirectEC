// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Whole sessions, where a shell plays the part of Wine.
#![cfg(target_os = "linux")]

use directec_auto_profiler::Settings;
use directec_components::{Component, Kind, PackageInfo};
use directec_direct_debug::Capture;
use directec_runtime::{LaunchPlan, Layout, Stack, Target};
use directec_session::launch::{Host, Launch, LaunchError, Phase};
use directec_session::process::{Exit, Program};
use std::cell::{Cell, RefCell};
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

struct FakeHost {
    /// Scripts played by the first start of Windows and by the program.
    boot: &'static str,
    program: &'static str,
    log: RefCell<Vec<String>>,
    /// Number of times a window is still seen.
    windows: Cell<u32>,
    /// Number of questions before the player leaves.
    cancelled_after: Cell<u32>,
    /// Number of times the game, then Steam, are still seen.
    game: Cell<u32>,
    steam: Cell<u32>,
}

fn count_down(left: &Cell<u32>) -> bool {
    let before = left.get();
    left.set(before.saturating_sub(1));
    before > 0
}

impl FakeHost {
    fn new(boot: &'static str, program: &'static str) -> Self {
        Self {
            boot,
            program,
            log: RefCell::default(),
            windows: Cell::new(0),
            cancelled_after: Cell::new(u32::MAX),
            game: Cell::new(0),
            steam: Cell::new(0),
        }
    }

    fn log(&self) -> Vec<String> {
        self.log.take()
    }
}

impl Host for FakeHost {
    fn start(&self, plan: &LaunchPlan) -> io::Result<Program> {
        let is_boot = plan.arguments.iter().any(|a| a == "wineboot.exe");
        let script = if is_boot { self.boot } else { self.program };
        self.log.borrow_mut().push(plan.arguments[1..].join(" "));
        let mut plan = plan.clone();
        plan.program = "/bin/sh".into();
        plan.arguments = vec!["-c".into(), script.into()];
        Program::start(&plan, &Arc::new(Capture::new(100)))
    }

    fn stop_all(&self) {
        self.log.borrow_mut().push("stop".into());
    }

    fn has_windows(&self) -> bool {
        count_down(&self.windows)
    }

    fn is_running(&self, part: &str) -> bool {
        count_down(if part.contains("steamapps") {
            &self.game
        } else {
            &self.steam
        })
    }

    fn is_cancelled(&self) -> bool {
        !count_down(&self.cancelled_after)
    }

    fn created(&self) {
        self.log.borrow_mut().push("created".into());
    }

    fn enter(&self, phase: Phase) {
        self.log.borrow_mut().push(format!("{phase:?}"));
    }

    fn patience(&self) -> Duration {
        Duration::from_millis(150)
    }

    fn farewell(&self) -> Duration {
        Duration::from_millis(500)
    }
}

fn launch(root: &Path) -> Launch {
    let game = root.join("game");
    std::fs::create_dir_all(&game).unwrap();
    let wine = Component {
        id: "11".into(),
        info: PackageInfo {
            kind: Kind::Wine,
            version: "11".into(),
            description: String::new(),
            files: Vec::new(),
            wine: None,
            library: None,
            min_api: None,
        },
        sha256: String::new(),
        unpacked_bytes: 0,
        imported: false,
        path: root.join("wine"),
    };
    Launch {
        layout: Layout::new(root, root.join("lib")),
        stack: Stack {
            wine,
            dxvk: None,
            vkd3d: None,
            d7vk: None,
            fex: None,
            wowbox64: None,
            box64ec: None,
            gpu_driver: None,
            runtime_libs: None,
        },
        settings: Settings::default(),
        prefix: root.join("prefixes/game"),
        fingerprint: "id".into(),
        target: Target::Program {
            folder: game,
            executable: "game.exe".into(),
        },
    }
}

/// What `wineboot` leaves behind.
const BOOT: &str = "echo 'WINE REGISTRY Version 2' > \"$WINEPREFIX/system.reg\"";

/// The plan only leaves the folders of Wine and Android in `PATH`.
const WAIT: &str = "exec /bin/sleep 60";

#[test]
fn windows_is_started_once_then_the_game_every_time() {
    let root = tempfile::tempdir().unwrap();
    let launch = launch(root.path());
    let host = FakeHost::new(BOOT, "exit 7");
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(7)));
    assert_eq!(
        host.log(),
        [
            "Preparing",
            "stop",
            "Booting",
            "wineboot.exe -u",
            // Its server writes the registry.
            "stop",
            "created",
            "Running",
            "G:\\game.exe",
            "stop"
        ]
    );
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(7)));
    assert_eq!(
        host.log(),
        ["Preparing", "stop", "Running", "G:\\game.exe", "stop"]
    );
}

#[test]
fn a_failed_start_of_windows_is_reported_and_tried_again() {
    let root = tempfile::tempdir().unwrap();
    let launch = launch(root.path());
    let host = FakeHost::new("exit 1", "exit 0");
    for _ in 0..2 {
        let error = launch.run(&host).unwrap_err();
        assert!(matches!(error, LaunchError::Boot(Some(Exit::Code(1)))));
        let log = host.log();
        assert!(log.contains(&"Booting".to_owned()));
        assert!(!log.contains(&"created".to_owned()));
        assert!(!log.contains(&"Running".to_owned()));
        assert_eq!(log.last().unwrap(), "stop");
    }
}

#[test]
fn a_launcher_may_hand_over_to_the_game() {
    let root = tempfile::tempdir().unwrap();
    let launch = launch(root.path());
    let host = FakeHost::new(BOOT, "exit 0");
    host.windows.set(5);
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(0)));
    // The session lasted as long as there was a window.
    assert_eq!(host.windows.get(), 0);
}

#[test]
fn the_player_can_leave_at_any_time() {
    let root = tempfile::tempdir().unwrap();
    let launch = launch(root.path());
    let host = FakeHost::new(WAIT, WAIT);
    host.cancelled_after.set(2);
    assert_eq!(launch.run(&host).unwrap(), None);
    assert_eq!(host.log().last().unwrap(), "stop");

    let host = FakeHost::new(BOOT, WAIT);
    host.cancelled_after.set(30);
    assert_eq!(launch.run(&host).unwrap(), None);
    let log = host.log();
    assert!(log.contains(&"Running".to_owned()));
    assert_eq!(log.last().unwrap(), "stop");
}

const STEAM: &str = "C:\\Program Files (x86)\\Steam\\steam.exe";

/// Programs start in their folder: Steam has to be installed.
const BOOT_WITH_STEAM: &str = "echo 'WINE REGISTRY Version 2' > \"$WINEPREFIX/system.reg\"; \
     /bin/mkdir -p \"$WINEPREFIX/drive_c/Program Files (x86)/Steam\"";

fn steam(root: &Path, app_id: Option<u32>) -> Launch {
    Launch {
        target: Target::Steam {
            big_picture: false,
            app_id,
        },
        ..launch(root)
    }
}

/// What happened once Windows was started.
fn after_running(host: &FakeHost) -> Vec<String> {
    let log = host.log();
    let start = log.iter().position(|line| line == "Running").unwrap();
    log[start + 1..].to_vec()
}

#[test]
fn steam_sends_the_saves_once_the_game_ended() {
    let root = tempfile::tempdir().unwrap();
    // The first process of Steam ends at once, to be updated.
    let host = FakeHost::new(BOOT_WITH_STEAM, "exit 0");
    host.game.set(3);
    // Still there after the game, and for a while after being asked to end.
    host.steam.set(3);
    // Those of Steam, which must not keep the session.
    host.windows.set(u32::MAX);
    steam(root.path(), Some(329050)).run(&host).unwrap();
    let exit = format!("{STEAM} -shutdown");
    let first = format!("{STEAM} -applaunch 329050");
    assert_eq!(after_running(&host), [&first, "Closing", &exit, "stop"]);
    assert_eq!((host.game.get(), host.steam.get()), (0, 0));
}

#[test]
fn steam_ends_properly_when_the_player_leaves() {
    let root = tempfile::tempdir().unwrap();
    let host = FakeHost::new(BOOT_WITH_STEAM, WAIT);
    host.cancelled_after.set(30);
    // It never ends: the session does not wait for ever.
    host.steam.set(u32::MAX);
    assert_eq!(steam(root.path(), None).run(&host).unwrap(), None);
    let exit = format!("{STEAM} -shutdown");
    assert_eq!(after_running(&host), [STEAM, "Closing", &exit, "stop"]);

    // The player ended it: there is nothing to close.
    let host = FakeHost::new(BOOT_WITH_STEAM, "exit 0");
    host.steam.set(2);
    let exit = steam(root.path(), None).run(&host).unwrap();
    assert_eq!(exit, Some(Exit::Code(0)));
    assert_eq!(after_running(&host), [STEAM, "stop"]);
}

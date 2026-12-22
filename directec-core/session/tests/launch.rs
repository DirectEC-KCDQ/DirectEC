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
}

impl FakeHost {
    fn new(boot: &'static str, program: &'static str) -> Self {
        Self {
            boot,
            program,
            log: RefCell::default(),
            windows: Cell::new(0),
            cancelled_after: Cell::new(u32::MAX),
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
        let left = self.windows.get();
        self.windows.set(left.saturating_sub(1));
        left > 0
    }

    fn is_cancelled(&self) -> bool {
        let left = self.cancelled_after.get();
        self.cancelled_after.set(left.saturating_sub(1));
        left == 0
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
            "created",
            "Booting",
            "wineboot.exe -u",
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

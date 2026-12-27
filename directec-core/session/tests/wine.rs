// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![cfg(target_os = "linux")]

use directec_auto_profiler::{Dlss, GpuFamily, Settings};
use directec_components::{Component, Kind, PackageInfo, WineLayout};
use directec_direct_debug::Capture;
use directec_runtime::{LaunchPlan, Layout, Stack, Target};
use directec_session::launch::{Host, Launch, Phase};
use directec_session::process::{Exit, Program};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct RealHost {
    wine: PathBuf,
    commands: &'static str,
    prefix: RefCell<PathBuf>,
    starts: Cell<u32>,
}

impl Host for RealHost {
    fn start(&self, plan: &LaunchPlan) -> io::Result<Program> {
        let mut plan = plan.clone();
        let is_boot = plan.arguments.iter().any(|a| a == "wineboot.exe");
        let prefix = PathBuf::from(&plan.environment["WINEPREFIX"]);
        self.prefix.replace(prefix.clone());
        self.starts.set(self.starts.get() + u32::from(is_boot));
        plan.program = self.wine.join("bin/wine");
        plan.arguments = match is_boot {
            true => vec!["wineboot.exe".into(), "-u".into()],
            false => vec!["cmd.exe".into(), "/c".into(), self.commands.into()],
        };
        let kept = ["WINEPREFIX", "HOME"].map(|name| (name, plan.environment[name].clone()));
        plan.environment = BTreeMap::from([
            ("PATH", "/usr/bin:/bin".to_owned()),
            ("WINEDEBUG", "-all".to_owned()),
            ("WINEDLLOVERRIDES", "mscoree,mshtml=".to_owned()),
        ])
        .into_iter()
        .chain(kept)
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
        plan.working_directory = prefix;
        Program::start(&plan, &Arc::new(Capture::new(100)))
    }

    fn stop_all(&self) {
        let _ = Command::new(self.wine.join("bin/wineserver"))
            .arg("-w")
            .env_clear()
            .env("WINEPREFIX", &*self.prefix.borrow())
            .stderr(Stdio::null())
            .status();
    }

    fn has_windows(&self) -> bool {
        false
    }

    fn is_running(&self, _: &str) -> bool {
        false
    }

    fn is_cancelled(&self) -> bool {
        false
    }

    fn enter(&self, _: Phase) {}

    fn note(&self, text: &str) {
        eprintln!("note: {text}");
    }

    fn patience(&self) -> Duration {
        Duration::from_millis(100)
    }
}

fn wine(id: &str, path: PathBuf) -> Component {
    Component {
        id: id.into(),
        info: PackageInfo {
            kind: Kind::Wine,
            version: id.into(),
            description: String::new(),
            files: Vec::new(),
            wine: Some(WineLayout {
                bin: "bin".into(),
                lib: "lib".into(),
                prefix_pack: None,
                shares_files: true,
                linux: None,
            }),
            library: None,
            min_api: None,
        },
        sha256: String::new(),
        unpacked_bytes: 0,
        traits: None,
        imported: false,
        path,
    }
}

fn count(folder: &Path) -> (usize, usize, u64) {
    let mut found = (0, 0, 0);
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            let (files, links, bytes) = count(&entry.path());
            found = (found.0 + files, found.1 + links, found.2 + bytes);
        } else if kind.is_symlink() {
            found.1 += 1;
        } else {
            found.0 += 1;
            found.2 += entry.metadata().unwrap().blocks() * 512;
        }
    }
    found
}

fn state(folder: &Path, found: &mut BTreeMap<PathBuf, (i64, u64)>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            state(&entry.path(), found);
        } else {
            let of_file = entry.metadata().unwrap();
            found.insert(entry.path(), (of_file.mtime_nsec(), of_file.len()));
        }
    }
}

#[test]
#[ignore = "needs two builds of Wine"]
fn windows_starts_once_for_each_wine_and_games_move_between_them() {
    let wines = PathBuf::from(std::env::var_os("DIRECTEC_WINES").unwrap());
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    std::fs::create_dir_all(root.join("components")).unwrap();
    std::os::unix::fs::symlink(&wines, root.join("components/wine")).unwrap();
    let layout = Layout::new(root, root.join("lib"));
    let run = |game: &str, build: &str, commands: &'static str| {
        let folder = root.join("games").join(game);
        std::fs::create_dir_all(&folder).unwrap();
        let package = root.join("components/wine").join(build);
        let launch = Launch {
            layout: layout.clone(),
            stack: Stack {
                wine: wine(build, package.clone()),
                dxvk: None,
                vkd3d: None,
                d7vk: None,
                fex: None,
                wowbox64: None,
                box64ec: None,
                gpu_driver: None,
                gpu: GpuFamily::Adreno8xx,
                runtime_libs: None,
                modules: Vec::new(),
                mono: None,
                upscaler: None,
                dlss: Dlss::Off,
                identity: None,
                opengl: None,
                compilers: None,
            },
            settings: Settings::default(),
            prefix: layout.prefixes().join(game),
            fingerprint: game.into(),
            target: Target::Program {
                folder,
                executable: "game.exe".into(),
            },
            build: "build".into(),
            panel: (1280, 720),
            dlss: None,
            player: None,
            games: BTreeMap::new(),
        };
        let host = RealHost {
            wine: package,
            commands,
            prefix: RefCell::new(launch.prefix.clone()),
            starts: Cell::new(0),
        };
        let start = Instant::now();
        let exit = launch.run(&host).unwrap();
        let (files, links, bytes) = count(&launch.prefix);
        println!(
            "{game} with {build}: {exit:?} in {:.1?}, Windows started {} time(s); {files} files, {links} links, {:.1} MB",
            start.elapsed(),
            host.starts.get(),
            bytes as f64 / 1e6
        );
        (exit, host.starts.get())
    };

    let install = "reg add HKLM\\Software\\Game /v Path /d here /f && \
        reg add HKCU\\Software\\Game /v Level /t REG_DWORD /d 7 /f && \
        mkdir C:\\Game && echo saved> C:\\Game\\save.txt && exit 7";
    assert_eq!(run("first", "one", install), (Some(Exit::Code(7)), 1));
    let base = layout.base("one", "");
    let (files, links, bytes) = count(&base);
    println!(
        "base: {files} files, {links} links, {:.1} MB",
        bytes as f64 / 1e6
    );
    let mut before = BTreeMap::new();
    state(&base, &mut before);

    let absent =
        "reg query HKLM\\Software\\Game && exit 1 || if exist C:\\Game (exit 2) else exit 7";
    assert_eq!(run("second", "one", absent), (Some(Exit::Code(7)), 0));

    let present = "reg query HKLM\\Software\\Game /v Path && \
        reg query HKCU\\Software\\Game /v Level && type C:\\Game\\save.txt && exit 7";
    let game = layout.prefixes().join("first");
    let is_there = || {
        let read = |name: &str| std::fs::read_to_string(game.join(name)).unwrap();
        read("system.reg").contains("\"Path\"=\"here\"")
            && read("user.reg").contains("\"Level\"=dword:00000007")
            && read("drive_c/Game/save.txt").contains("saved")
    };
    assert!(is_there());
    for (build, starts) in [("two", 1), ("one", 0), ("two", 0)] {
        assert_eq!(run("first", build, present), (Some(Exit::Code(7)), starts));
        assert!(is_there(), "{build}");
    }
    assert_eq!(run("second", "two", absent), (Some(Exit::Code(7)), 0));

    let mut after = BTreeMap::new();
    state(&base, &mut after);
    assert!(before == after, "the base was changed");
}

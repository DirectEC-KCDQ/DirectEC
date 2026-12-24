// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(target_os = "linux")]

use directec_auto_profiler::{Dlss, GpuFamily, Settings, TranslationPreset};
use directec_components::{Component, FileMapping, Kind, PackageInfo};
use directec_direct_debug::Capture;
use directec_runtime::{EpicGame, LaunchPlan, Layout, Stack, Target};
use directec_session::launch::{Host, Launch, LaunchError, Phase};
use directec_session::process::{Exit, Program};
use directec_session::steam::Player;
use directec_shader_delivery::foz::Writer;
use directec_steam_agent::end::End;
use directec_steam_agent::request::Request;
use directec_steam_agent::saves::Keep;
use std::cell::{Cell, RefCell};
use std::fs::Permissions;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

struct FakeHost {
    boot: &'static str,
    program: &'static str,
    log: RefCell<Vec<String>>,
    windows: Cell<u32>,
    cancelled_after: Cell<u32>,
    game: Cell<u32>,
    steam: Cell<u32>,
    is_impatient: bool,
    keeps: Option<Keep>,
    thinks: Cell<u32>,
    words: Result<&'static str, &'static str>,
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
            is_impatient: false,
            keeps: None,
            thinks: Cell::new(3),
            words: Ok(""),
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
        count_down(
            if part.contains("steamapps") || part == "\\games\\otter\\" {
                &self.game
            } else {
                &self.steam
            },
        )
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

    fn compiled(&self, done: usize, total: usize) {
        self.log.borrow_mut().push(format!("{done}/{total}"));
    }

    fn is_impatient(&self) -> bool {
        self.is_impatient
    }

    fn last_words(&self) -> Result<Vec<String>, LaunchError> {
        let words = self.words.map(|text| text.split_whitespace());
        let words = words.map(|words| words.map(str::to_owned).collect());
        words.map_err(|code| LaunchError::Store(code, "no".into()))
    }

    fn kept_saves(&self) -> Option<Keep> {
        self.keeps.filter(|_| !count_down(&self.thinks))
    }

    fn note(&self, text: &str) {
        self.log.borrow_mut().push(format!("note: {text}"));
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
            gpu: GpuFamily::Adreno8xx,
            runtime_libs: None,
            modules: Vec::new(),
            mono: None,
            upscaler: None,
            opengl: None,
            compilers: None,
        },
        settings: Settings::default(),
        prefix: root.join("prefixes/game"),
        fingerprint: "id".into(),
        target: Target::Program {
            folder: game,
            executable: "game.exe".into(),
        },
        build: "build".into(),
        panel: (2688, 1216),
        dlss: None,
        player: None,
    }
}

const BOOT: &str = "echo 'WINE REGISTRY Version 2' > \"$WINEPREFIX/system.reg\"";

const WAIT: &str = "exec /bin/sleep 60";

#[test]
fn windows_is_started_once_then_the_game_every_time() {
    let root = tempfile::tempdir().unwrap();
    let launch = launch(root.path());
    let host = FakeHost::new(BOOT, r#"[ "$DIRECTEC_PANEL" = 2688x1216 ] && exit 7"#);
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(7)));
    assert_eq!(
        host.log(),
        [
            "Preparing",
            "stop",
            "Booting",
            "wineboot.exe -u",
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

fn with_dlss(root: &Path) -> Launch {
    let mut launch = launch(root);
    let game = root.join("game");
    let mut image = vec![0u8; 64 + 24 + 240];
    image[..2].copy_from_slice(b"MZ");
    image[0x3C] = 64;
    image[64..68].copy_from_slice(b"PE\0\0");
    image[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
    image[84..86].copy_from_slice(&240u16.to_le_bytes());
    image[88..90].copy_from_slice(&0x20Bu16.to_le_bytes());
    std::fs::write(game.join("game.exe"), &image).unwrap();
    std::fs::write(game.join("nvngx_dlss.dll"), "").unwrap();
    let component = |kind: Kind, file: &str| {
        let path = root.join("installed").join(kind.slug());
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join(file), &image).unwrap();
        let mut component = launch.stack.wine.clone();
        component.id = kind.slug().into();
        component.info.kind = kind;
        component.info.files = vec![FileMapping {
            source: file.into(),
            target: directec_components::Target::System32,
            name: file.into(),
        }];
        component.path = path;
        component
    };
    let installed = [
        component(Kind::Upscaler, "OptiScaler.dll"),
        component(Kind::Dxvk, "dxgi.dll"),
        component(Kind::Vkd3d, "d3d12.dll"),
    ];
    launch.settings.dlss = Dlss::Fsr31;
    let mut stack = launch.stack.clone();
    launch.dlss = (stack.replace_dlss(
        &installed,
        &mut launch.settings,
        &launch.target,
        &launch.prefix,
    ))
    .unwrap();
    assert!(launch.dlss.is_some());
    launch
}

#[test]
fn what_answers_for_dlss_is_only_there_while_the_game_runs() {
    let root = tempfile::tempdir().unwrap();
    let mut launch = with_dlss(root.path());
    let game = root.path().join("game");
    let files = ["dxgi.dll", "OptiScaler.ini"].map(|name| game.join(name));
    let test = files
        .each_ref()
        .map(|file| format!("[ -s '{}' ]", file.display()));
    let script = format!("{} && {} && exit 7; exit 1", test[0], test[1]);
    let host = FakeHost::new(BOOT, script.leak());
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(7)));
    assert!(files.iter().all(|file| !file.exists()));

    let dlss = launch.dlss.take().unwrap();
    dlss.place(&launch.prefix).unwrap();
    std::fs::remove_dir_all(launch.prefix.join("drive_c")).unwrap();
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(1)));
    assert!(files.iter().all(|file| !file.exists()));
    launch.dlss = Some(dlss);

    std::fs::write(&files[0], "a mod").unwrap();
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(1)));
    assert_eq!(std::fs::read(&files[0]).unwrap(), b"a mod");
}

fn with_code_cache(root: &Path) -> Launch {
    let mut launch = launch(root);
    let files = ["FEXOfflineCompiler64.exe", "FEXOfflineCompiler32.exe"];
    let mut fex = launch.stack.wine.clone();
    fex.id = "fex".into();
    fex.info.kind = Kind::Fex;
    fex.path = root.join("fex");
    std::fs::create_dir_all(&fex.path).unwrap();
    fex.info.files = files
        .iter()
        .map(|name| {
            std::fs::write(fex.path.join(name), name).unwrap();
            FileMapping {
                source: (*name).into(),
                target: directec_components::Target::System32,
                name: (*name).into(),
            }
        })
        .collect();
    launch.stack.fex = Some(fex);
    launch.settings.translation_preset = TranslationPreset::Custom;
    launch.settings.translation_env =
        [("FEX_ENABLECODECACHINGWIP".to_owned(), "1".to_owned())].into();
    launch
}

const MEET_CODE: &str = r#"folder=$(printf %s "${FEX_APP_CACHE_LOCATION#Z:}" | /usr/bin/tr '\\' /)
[ "$FEX_ENABLECODECACHINGWIP" != 1 ] || echo code > "${folder}codemap/new/game.exe.1.bin""#;

#[test]
fn the_code_met_by_a_game_is_translated_before_the_next_one() {
    let root = tempfile::tempdir().unwrap();
    let launch = with_code_cache(root.path());
    let host = FakeHost::new(BOOT, MEET_CODE);
    launch.run(&host).unwrap();
    let log = host.log();
    assert!(!log.contains(&"Translating".to_owned()), "{log:?}");

    let host = FakeHost::new(BOOT, MEET_CODE);
    launch.run(&host).unwrap();
    let log = host.log();
    let start = log.iter().position(|line| line == "Translating").unwrap();
    assert_eq!(log[start + 1], "FEXOfflineCompiler64.exe process-all");
    assert!(log[start + 2].starts_with("note: code translated in 0 s"));
    assert_eq!(log[start + 3..start + 5], ["Running", "G:\\game.exe"]);

    let mut host = FakeHost::new(BOOT, WAIT);
    host.is_impatient = true;
    host.cancelled_after.set(20);
    launch.run(&host).unwrap();
    let log = host.log();
    let start = log.iter().position(|line| line == "Translating").unwrap();
    assert_eq!(
        log[start + 2..start + 5],
        ["note: code translated in part", "stop", "Running"]
    );
}

const FALL_ON_CODE: &str = r#"folder=$(printf %s "${FEX_APP_CACHE_LOCATION#Z:}" | /usr/bin/tr '\\' /)
[ "$FEX_ENABLECODECACHINGWIP" = 1 ] && echo code > "${folder}codemap/new/game.exe.1.bin""#;

#[test]
fn a_compiler_that_falls_is_not_started_again() {
    let root = tempfile::tempdir().unwrap();
    let launch = with_code_cache(root.path());
    launch.run(&FakeHost::new(BOOT, FALL_ON_CODE)).unwrap();
    let host = FakeHost::new(BOOT, FALL_ON_CODE);
    launch.run(&host).unwrap();
    let log = host.log();
    assert!(log.contains(&"note: code translated in 0 s: Code(1)".to_owned()));
    assert!(log.contains(&"Running".to_owned()));
    for _ in 0..2 {
        let host = FakeHost::new(BOOT, FALL_ON_CODE);
        launch.run(&host).unwrap();
        let log = host.log();
        assert!(!log.contains(&"Translating".to_owned()), "{log:?}");
        assert!(log.contains(&"Running".to_owned()));
    }
}

fn with_shaders(root: &Path, script: &str) -> Launch {
    let launch = launch(root);
    launch.run(&FakeHost::new(BOOT, "exit 0")).unwrap();
    let folder = launch.layout.cache("id").join("shaders/dxvk-3.2.1");
    std::fs::create_dir_all(&folder).unwrap();
    let mut recipes = Writer::create(&folder.join("recorded.1.foz")).unwrap();
    for key in ["7.0000000000000001", "6.0000000000000002"] {
        recipes.add(key.parse().unwrap(), b"{}").unwrap();
    }
    recipes.finish().unwrap();
    let program = launch.layout.native_libs.join("libdirectec_replay.so");
    std::fs::create_dir_all(&launch.layout.native_libs).unwrap();
    std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
    launch
}

const COMPILE: &str = "echo begin 0 0; echo end 0 0 compiled; echo begin 0 1; \
                       echo end 0 1 compiled; echo done";

#[test]
fn the_known_shaders_are_compiled_before_the_game_starts() {
    let root = tempfile::tempdir().unwrap();
    let launch = with_shaders(root.path(), COMPILE);
    let host = FakeHost::new(BOOT, "exit 0");
    launch.run(&host).unwrap();
    let start = ["Preparing", "stop"];
    let end = ["Running", "G:\\game.exe", "stop"];
    let shaders = ["Shaders", "0/2", "1/2", "2/2"];
    assert_eq!(host.log(), [&start[..], &shaders, &end].concat());
    launch.run(&host).unwrap();
    assert_eq!(host.log(), [&start[..], &end].concat());
}

#[test]
fn a_game_starts_even_without_its_shaders() {
    for (script, is_impatient) in [("exit 1", false), ("read line", true)] {
        let root = tempfile::tempdir().unwrap();
        let launch = with_shaders(root.path(), script);
        let mut host = FakeHost::new(BOOT, "exit 5");
        host.is_impatient = is_impatient;
        assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(5)));
        let log = host.log();
        assert!(log.contains(&"Running".to_owned()), "{log:?}");
        let has_note = log.iter().any(|line| line.starts_with("note:"));
        assert_eq!(has_note, !is_impatient, "{log:?}");
    }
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
fn a_store_speaks_to_the_game_at_the_last_moment() {
    let root = tempfile::tempdir().unwrap();
    let launch = launch(root.path());
    let mut host = FakeHost::new("exit 0", "exit 0");
    launch.run(&host).unwrap();
    let plain = host.log();
    let start = plain.iter().position(|line| line == "Running").unwrap() + 1;

    host.words = Ok("-code=1 -locale=fr");
    launch.run(&host).unwrap();
    let log = host.log();
    let told = format!("{} -code=1 -locale=fr", plain[start]);
    assert_eq!(
        log.iter().filter(|line| line.contains("-code=1")).count(),
        1
    );
    assert!(log.contains(&told), "{log:?}");

    host.words = Err("sign-in-expired");
    let error = launch.run(&host).unwrap_err();
    assert!(matches!(error, LaunchError::Store("sign-in-expired", _)));
    assert!(!host.log().contains(&"Running".to_owned()));
}

#[test]
fn a_launcher_may_hand_over_to_the_game() {
    let root = tempfile::tempdir().unwrap();
    let launch = launch(root.path());
    let host = FakeHost::new(BOOT, "exit 0");
    host.windows.set(5);
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(0)));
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

const BOOT_WITH_STEAM: &str = "echo 'WINE REGISTRY Version 2' > \"$WINEPREFIX/system.reg\"; \
     /bin/mkdir -p \"$WINEPREFIX/drive_c/Program Files (x86)/Steam\"";

fn steam(root: &Path, app_id: Option<u32>) -> Launch {
    Launch {
        target: Target::Steam {
            big_picture: false,
            page: None,
            app_id,
            safe_mode: None,
        },
        ..launch(root)
    }
}

fn after_running(host: &FakeHost) -> Vec<String> {
    let log = host.log();
    let start = log.iter().position(|line| line == "Running").unwrap();
    log[start + 1..].to_vec()
}

#[test]
fn steam_sends_the_saves_once_the_game_ended() {
    let root = tempfile::tempdir().unwrap();
    let host = FakeHost::new(BOOT_WITH_STEAM, "exit 0");
    host.game.set(3);
    host.steam.set(3);
    host.windows.set(u32::MAX);
    steam(root.path(), Some(329050)).run(&host).unwrap();
    let exit = format!("{STEAM} -shutdown");
    let first = format!("{STEAM} -no-cef-sandbox -applaunch 329050");
    assert_eq!(after_running(&host), [&first, "Closing", &exit, "stop"]);
    assert_eq!((host.game.get(), host.steam.get()), (0, 0));
}

const ACCOUNTS: &str = r#""users"
{
	"76561197960265729"
	{
		"MostRecent"		"1"
	}
}
"#;

#[test]
fn steam_knows_the_choices_of_the_player_before_it_starts() {
    let root = tempfile::tempdir().unwrap();
    let mut launch = steam(root.path(), Some(329050));
    launch
        .run(&FakeHost::new(BOOT_WITH_STEAM, "exit 0"))
        .unwrap();
    let folder = (launch.prefix).join("drive_c/Program Files (x86)/Steam");
    let accounts = folder.join("config/loginusers.vdf");
    std::fs::create_dir_all(accounts.parent().unwrap()).unwrap();
    std::fs::write(&accounts, ACCOUNTS).unwrap();

    launch.settings.steam_offline = true;
    launch.settings.steam_cloud = false;
    let script = r#"/bin/grep -q WantsOfflineMode.*1 "$WINEPREFIX/drive_c/Program Files (x86)/Steam/config/loginusers.vdf" &&
/bin/grep -q cloudenabled.*0 "$WINEPREFIX/drive_c/Program Files (x86)/Steam/userdata/1/config/localconfig.vdf" && exit 4"#;
    let host = FakeHost::new(BOOT_WITH_STEAM, script);
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(4)));

    launch.settings = Settings::default();
    launch
        .run(&FakeHost::new(BOOT_WITH_STEAM, "exit 0"))
        .unwrap();
    let text = std::fs::read_to_string(&accounts).unwrap();
    assert!(!text.contains("\"WantsOfflineMode\"\t\t\"1\""), "{text}");
}

#[test]
fn leaving_big_picture_leads_back_to_directec() {
    let root = tempfile::tempdir().unwrap();
    let mut launch = steam(root.path(), None);
    if let Target::Steam { big_picture, .. } = &mut launch.target {
        *big_picture = true;
    }
    let host = FakeHost::new(
        BOOT_WITH_STEAM,
        "/bin/mkdir -p logs; echo 'name:SP BPM_uid0' >> logs/webhelper.txt; \
         echo 'name:SP Desktop_uid0' >> logs/webhelper.txt; exec /bin/sleep 60",
    );
    host.windows.set(u32::MAX);
    host.steam.set(u32::MAX);
    host.game.set(3);
    launch.run(&host).unwrap();
    let exit = format!("{STEAM} -shutdown");
    let first = format!("{STEAM} -no-cef-sandbox -gamepadui");
    assert_eq!(after_running(&host), [&first, "Closing", &exit, "stop"]);
    assert_eq!(host.game.get(), 0);
}

const AGENT: &str = "C:\\Program Files (x86)\\Steam\\directec\\steam.exe";

fn signed_in(root: &Path) -> Launch {
    std::fs::create_dir_all(root.join("lib")).unwrap();
    std::fs::write(root.join("lib/libdirectec_steam.so"), "agent").unwrap();
    let mut launch = steam(root, Some(329050));
    let host = FakeHost::new(BOOT_WITH_STEAM, "exit 0");
    launch.run(&host).unwrap();
    assert!(!host.log().contains(&"Connecting".to_owned()));
    let library = "drive_c/Program Files (x86)/Steam/steamclient64.dll";
    std::fs::write(launch.prefix.join(library), "").unwrap();
    launch.player = Some(Player {
        id: 76_561_197_960_265_729,
        account: "otter".into(),
        token: "a.b.c".into(),
    });
    launch
}

fn after_connecting(host: &FakeHost) -> Vec<String> {
    let log = host.log();
    let start = log.iter().position(|line| line == "Connecting").unwrap();
    log[start + 1..].to_vec()
}

const TAKE: &str = r#"cd "$WINEPREFIX/drive_c/windows/temp"
[ "$(/bin/stat -c %a directec.request)" = 600 ] || exit 1
/bin/mv directec.request taken
/bin/cmp ../../../../../lib/libdirectec_steam.so "../../Program Files (x86)/Steam/directec/steam.exe" || exit 1
"#;

#[test]
fn a_game_of_steam_starts_without_the_windows_of_steam() {
    let root = tempfile::tempdir().unwrap();
    let mut launch = signed_in(root.path());
    launch.settings.arguments = "-novid".into();
    launch.settings.engine_arguments = "-nohmd".into();
    let script = format!("{TAKE}/bin/sleep 1");
    let host = FakeHost::new(BOOT, Box::leak(script.into_boxed_str()));
    host.game.set(2);
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(0)));
    let agent = format!("{AGENT} -nojoy C:\\windows\\temp\\directec.request");
    let expected = [&agent, "Running", "Closing", "stop"];
    assert_eq!(after_connecting(&host), expected);
    let folder = launch.prefix.join("drive_c/windows/temp");
    let taken = std::fs::read(folder.join("taken")).unwrap();
    let asked = Request {
        app: 329050,
        id: 76_561_197_960_265_729,
        account: "otter".into(),
        token: "a.b.c".into(),
        option: 0,
        arguments: "-nohmd -novid".into(),
        is_offline: false,
    };
    assert_eq!(Request::read(&taken), Some(asked));
}

#[test]
fn the_player_chooses_between_two_saves() {
    let root = tempfile::tempdir().unwrap();
    let launch = signed_in(root.path());
    let script = r#"cd "$WINEPREFIX/drive_c/windows/temp"
echo '1798131798 1798040000' > directec.request.saves
while [ ! -e directec.request.keep ]; do /bin/sleep 0.05; done
[ ! -e directec.request.saves ] && [ "$(/bin/cat directec.request.keep)" = cloud ] && exit 0
exit 1"#;
    let mut host = FakeHost::new(BOOT, script);
    host.keeps = Some(Keep::Cloud);
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(0)));
    let asked = "Saves(Differing { here: 1798131798, cloud: 1798040000 })";
    assert_eq!(after_connecting(&host)[1..], [asked, "Connecting", "stop"]);
    let folder = launch.prefix.join("drive_c/windows/temp");
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 0);

    let script = r#"cd "$WINEPREFIX/drive_c/windows/temp"
echo '0 1798040000' > directec.request.saves
while [ ! -e directec.request.stop ]; do /bin/sleep 0.05; done
[ -e directec.request.keep ] && exit 1
exit 16"#;
    let host = FakeHost::new(BOOT, script);
    host.cancelled_after.set(20);
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(16)));
}

#[test]
fn a_game_of_steam_starts_without_network() {
    let root = tempfile::tempdir().unwrap();
    let mut launch = signed_in(root.path());
    launch.settings.steam_offline = true;
    let script = format!("{TAKE}/bin/sleep 1");
    let host = FakeHost::new(BOOT, Box::leak(script.into_boxed_str()));
    host.game.set(2);
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(0)));
    let log = host.log();
    assert!(log.contains(&"Offline".to_owned()), "{log:?}");
    assert!(!log.contains(&"Connecting".to_owned()), "{log:?}");
    let taken = launch.prefix.join("drive_c/windows/temp/taken");
    let taken = std::fs::read(taken).unwrap();
    assert!(Request::read(&taken).unwrap().is_offline);

    match launch.run(&FakeHost::new(BOOT, "exit 4")) {
        Err(LaunchError::Steam(end)) => assert_eq!(end, End::Offline),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_client_that_cannot_hide_shows_itself() {
    let root = tempfile::tempdir().unwrap();
    let launch = signed_in(root.path());
    let request = "drive_c/windows/temp/directec.request";
    let host = FakeHost::new(BOOT, "exit 3");
    launch.run(&host).unwrap();
    assert!(!launch.prefix.join(request).exists());
    let log = after_connecting(&host);
    assert_eq!(log[1], "note: Steam needs its windows: Client");
    assert_eq!(log[2..4], ["stop", "Running"]);
    assert!(log[4].starts_with(STEAM), "{log:?}");
}

#[test]
fn what_steam_refuses_is_not_asked_again() {
    let root = tempfile::tempdir().unwrap();
    let launch = signed_in(root.path());
    for (script, end) in [("exit 85", End::SignIn(5)), ("exit 21", End::Start(5))] {
        let host = FakeHost::new(BOOT, script);
        match launch.run(&host) {
            Err(LaunchError::Steam(refusal)) => assert_eq!(refusal, end),
            other => panic!("{other:?}"),
        }
        assert_eq!(after_connecting(&host).len(), 2);
    }
}

#[test]
fn a_player_who_leaves_lets_steam_send_the_saves() {
    let root = tempfile::tempdir().unwrap();
    let launch = signed_in(root.path());
    let script = r#"cd "$WINEPREFIX/drive_c/windows/temp"
while [ ! -e directec.request.stop ]; do /bin/sleep 0.05; done; exit 9"#;
    let host = FakeHost::new(BOOT, script);
    host.game.set(u32::MAX);
    host.cancelled_after.set(10);
    assert_eq!(launch.run(&host).unwrap(), Some(Exit::Code(9)));
    assert_eq!(after_connecting(&host)[1..], ["Running", "Closing", "stop"]);
    let folder = launch.prefix.join("drive_c/windows/temp");
    assert!(!folder.join("directec.request.stop").exists());

    let host = FakeHost::new(BOOT, WAIT);
    host.cancelled_after.set(10);
    assert_eq!(launch.run(&host).unwrap(), None);
}

const BOOT_WITH_EPIC: &str = "echo 'WINE REGISTRY Version 2' > \"$WINEPREFIX/system.reg\"
/bin/mkdir -p \"$WINEPREFIX/drive_c/Program Files/Epic Games/Launcher/Portal/Binaries/Win64\"";

#[test]
fn epic_keeps_time_to_send_the_saves() {
    let root = tempfile::tempdir().unwrap();
    let game = EpicGame {
        id: "a:b:c".into(),
        folder: "D:\\games/otter\\".into(),
    };
    let epic = |game| Launch {
        target: Target::Epic { game },
        ..launch(root.path())
    };
    let host = FakeHost::new(BOOT_WITH_EPIC, "exit 0");
    host.game.set(3);
    host.steam.set(3);
    host.windows.set(u32::MAX);
    epic(Some(game)).run(&host).unwrap();
    let log = after_running(&host);
    assert!(log[0].ends_with("apps/a%3Ab%3Ac?action=launch&silent=true"));
    assert_eq!(log[1..], ["Closing", "stop"]);
    assert_eq!((host.game.get(), host.steam.get()), (0, 0));

    let host = FakeHost::new(BOOT_WITH_EPIC, WAIT);
    host.cancelled_after.set(30);
    host.steam.set(u32::MAX);
    assert_eq!(epic(None).run(&host).unwrap(), None);
    assert_eq!(after_running(&host)[1..], ["stop"]);
}

#[test]
fn steam_ends_properly_when_the_player_leaves() {
    let root = tempfile::tempdir().unwrap();
    let host = FakeHost::new(BOOT_WITH_STEAM, WAIT);
    host.cancelled_after.set(30);
    host.steam.set(u32::MAX);
    assert_eq!(steam(root.path(), None).run(&host).unwrap(), None);
    let exit = format!("{STEAM} -shutdown");
    let first = format!("{STEAM} -no-cef-sandbox");
    assert_eq!(after_running(&host), [&first, "Closing", &exit, "stop"]);

    let host = FakeHost::new(BOOT_WITH_STEAM, "exit 0");
    host.steam.set(2);
    let exit = steam(root.path(), None).run(&host).unwrap();
    assert_eq!(exit, Some(Exit::Code(0)));
    assert_eq!(after_running(&host), [&first, "stop"]);
}

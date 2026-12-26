// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(target_os = "linux")]

use directec_auto_profiler::PowerMode;
use directec_direct_debug::Capture;
use directec_runtime::LaunchPlan;
use directec_session::process::{is_guest, is_running, stop_all, Exit, Program};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_secs(10);

fn plan(program: &Path, arguments: &[&str]) -> LaunchPlan {
    LaunchPlan {
        program: program.to_owned(),
        arguments: arguments.iter().map(|&text| text.to_owned()).collect(),
        environment: [("ONLY".to_owned(), "this".to_owned())].into(),
        working_directory: "/".into(),
        translator32: String::new(),
        translator64: String::new(),
        power: PowerMode::Balanced,
        code_cache: None,
        translation_cache: None,
        client_options: None,
    }
}

fn shell(script: &str) -> LaunchPlan {
    plan(Path::new("/bin/sh"), &["-c", script])
}

fn wait_for(capture: &Capture, text: &str) {
    let deadline = Instant::now() + LONG;
    while Instant::now() < deadline {
        let events = capture.events_after(0, 100);
        if events.iter().any(|event| event.text.contains(text)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("{text:?} was never captured");
}

#[test]
fn output_and_exit_code_are_reported() {
    let capture = Arc::new(Capture::new(100));
    let script = "echo \"out $ONLY $HOME.\"; echo problem >&2; exit 3";
    let program = Program::start(&shell(script), &capture).unwrap();
    assert_eq!(program.wait(LONG), Some(Exit::Code(3)));
    wait_for(&capture, "out this .");
    wait_for(&capture, "problem");
}

#[test]
fn the_power_mode_reaches_the_program() {
    let nice = |power| {
        let capture = Arc::new(Capture::new(100));
        let mut plan = shell("read -r stat < /proc/self/stat; set -- $stat; exit ${19#-}");
        plan.power = power;
        Program::start(&plan, &capture).unwrap().wait(LONG)
    };
    assert_eq!(nice(PowerMode::Balanced), Some(Exit::Code(0)));
    assert_eq!(nice(PowerMode::Battery), Some(Exit::Code(0)));
    let faster = nice(PowerMode::Performance);
    assert!(matches!(faster, Some(Exit::Code(0 | 8))), "{faster:?}");
}

#[test]
fn every_program_of_a_session_is_laid_out_alike() {
    let places = || {
        let capture = Arc::new(Capture::new(100));
        let look = "grep -m 1 libc /proc/self/maps";
        let script = shell(&format!("{look}; /bin/sh -c '{look}'; echo over"));
        let program = Program::start(&script, &capture).unwrap();
        assert_eq!(program.wait(LONG), Some(Exit::Code(0)));
        wait_for(&capture, "over");
        let events = capture.events_after(0, 100).into_iter();
        let lines = events.filter(|event| event.text.contains("libc"));
        (lines.map(|event| (event.text, event.repeats))).collect::<Vec<_>>()
    };
    let first = places();
    assert!(matches!(first[..], [(_, 2)]), "{first:?}");
    assert_eq!(first, places());
    let own = std::fs::read_to_string("/proc/thread-self/personality").unwrap();
    assert_eq!(own.trim(), "00000000");
}

#[test]
fn a_missing_program_is_an_error() {
    let capture = Arc::new(Capture::new(100));
    assert!(Program::start(&plan(Path::new("/nowhere/wine"), &[]), &capture).is_err());
}

#[test]
fn a_killed_program_tells_the_signal() {
    let capture = Arc::new(Capture::new(100));
    let program = Program::start(&shell("kill -9 $$"), &capture).unwrap();
    assert_eq!(program.wait(LONG), Some(Exit::Signal(9)));
}

#[test]
fn detached_processes_are_stopped_too() {
    let directory = tempfile::tempdir().unwrap();
    let guest = directory.path().join("guest");
    let copy = std::process::Command::new("cp")
        .args([Path::new("/bin/sh"), &guest])
        .status();
    assert!(copy.unwrap().success());
    let guest = guest.canonicalize().unwrap();
    let is_ours = |executable: &Path| executable == guest;
    let start = |script: &str| {
        let capture = Arc::new(Capture::new(100));
        let program = Program::start(&plan(&guest, &["-c", script]), &capture).unwrap();
        wait_for(&capture, "ready");
        program
    };

    let loop_forever = "while :; do sleep 0.05; done";
    let parent = start(&format!("({loop_forever}) & echo ready"));
    assert_eq!(parent.wait(LONG), Some(Exit::Code(0)));
    let running = start(&format!("echo ready; {loop_forever} # /bin/true/"));
    assert_eq!(running.wait(Duration::from_millis(20)), None);
    assert!(is_running(is_ours, "READY; While"));
    assert!(!is_running(is_ours, "steam.exe"));
    assert!(is_running(is_ours, "\\bin\\true\\"));
    assert!(stop_all(is_ours, LONG));
    assert!(!is_running(is_ours, "ready"));
    assert_eq!(running.wait(LONG), Some(Exit::Signal(15)));

    let stubborn = start(&format!("trap '' TERM; echo ready; {loop_forever}"));
    assert!(stop_all(is_ours, Duration::from_millis(100)));
    assert_eq!(stubborn.wait(LONG), Some(Exit::Signal(9)));
    assert!(stop_all(is_ours, Duration::ZERO));
}

#[test]
fn only_programs_started_through_the_linker_are_guests() {
    assert!(is_guest(Path::new(
        "/apex/com.android.runtime/bin/linker64"
    )));
    assert!(is_guest(Path::new("/system/bin/linker64")));
    assert!(!is_guest(Path::new("/system/bin/app_process64")));
}

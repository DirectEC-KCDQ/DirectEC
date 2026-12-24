// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(unix)]

use directec_flux::{close, is_on, join, open, tell, watch::Watch, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn lines(path: &Path) -> Vec<serde_json::Value> {
    let text = fs::read_to_string(path).unwrap();
    assert!(text.is_empty() || text.ends_with('\n'));
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn everything_told_is_written_in_order() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = tempfile::tempdir().unwrap();
    tell!("before", nobody = "listens");
    let path = open(folder.path(), 7).unwrap();
    assert!(is_on());
    for number in 0..2000 {
        tell!("image", number = number, late = number % 2 == 1);
    }
    tell!(
        "text",
        said = "a \"quote\", a \\ and\na line\u{1}",
        rate = f64::NAN,
        all = Value::Raw("[1,2]")
    );
    close();
    assert!(!is_on());
    tell!("after");

    let lines = lines(&path);
    assert_eq!(lines.len(), 2001);
    assert!((lines.iter().take(2000).enumerate()).all(|(at, line)| line["number"] == at));
    assert!((lines.windows(2)).all(|two| two[0]["t"].as_i64() <= two[1]["t"].as_i64()));
    let last = &lines[2000];
    assert_eq!(last["said"], "a \"quote\", a \\ and\na line\u{1}");
    assert_eq!(last["all"][1], 2);
    assert!(last["rate"].is_null());
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0, "nobody else may read it");
}

#[test]
fn a_program_goes_on_with_the_stream_of_its_session() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = tempfile::tempdir().unwrap();
    let path = open(folder.path(), 1).unwrap();
    tell!("session");
    join(&path).unwrap();
    tell!("game");
    close();
    let lines = lines(&path);
    let kinds: Vec<_> = lines.iter().map(|line| line["k"].as_str()).collect();
    assert_eq!(kinds, [Some("session"), Some("game")]);
}

#[test]
fn old_sessions_go() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("notes.txt"), "kept").unwrap();
    for started in [9, 10, 200, 3000, 40_000, 500_000] {
        open(folder.path(), started).unwrap();
    }
    close();
    let mut names: Vec<_> = (fs::read_dir(folder.path()).unwrap())
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "000000000000200.jsonl",
            "000000000003000.jsonl",
            "000000000040000.jsonl",
            "000000000500000.jsonl",
            "notes.txt"
        ]
    );
}

#[test]
fn the_threads_and_the_machine_are_watched() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = tempfile::tempdir().unwrap();
    let path = open(folder.path(), 1).unwrap();
    let watch = Watch::start(|| vec![std::process::id() as i32]);
    std::thread::Builder::new()
        .name("busy \"one\"".into())
        .spawn(|| {
            let start = std::time::Instant::now();
            while start.elapsed() < Duration::from_millis(1600) {
                std::hint::spin_loop();
            }
        })
        .unwrap()
        .join()
        .unwrap();
    drop(watch);
    close();
    let lines = lines(&path);
    let is_busy = |line: &serde_json::Value| {
        (line["all"].as_array().unwrap().iter())
            .any(|thread| thread[2] == "busy one" && thread[3].as_i64() > Some(40))
    };
    assert!((lines.iter().filter(|line| line["k"] == "threads")).any(is_busy));
    assert!(lines
        .iter()
        .any(|line| line["k"] == "machine" && line["left_mb"].as_i64() > Some(0)));
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[cfg(not(unix))]
fn main() {}

#[cfg(unix)]
fn main() {
    if std::env::args().nth(1).as_deref() == Some(unix::GHOST) {
        unix::haunt();
    }
    unix::a_program_without_its_first_thread_is_stopped();
    println!("a program without its first thread is stopped: ok");
}

#[cfg(unix)]
mod unix {
    use directec_session::process::{processes, stop_all};
    use std::fs;
    use std::os::unix::process::ExitStatusExt;
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    pub const GHOST: &str = "ghost";

    pub fn haunt() -> ! {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_millis(20));
        });
        unsafe { libc::syscall(libc::SYS_exit, 0) };
        unreachable!()
    }

    pub fn a_program_without_its_first_thread_is_stopped() {
        let directory = tempfile::tempdir().unwrap();
        let copy = directory.path().join(GHOST);
        let this = std::env::current_exe().unwrap();
        assert!(Command::new("cp")
            .args([&this, &copy])
            .status()
            .unwrap()
            .success());
        let copy = copy.canonicalize().unwrap();
        let mut ghost = Command::new(&copy).arg(GHOST).spawn().unwrap();

        let status = format!("/proc/{}/status", ghost.id());
        let start = Instant::now();
        while !fs::read_to_string(&status).unwrap().contains("State:\tZ") {
            assert!(start.elapsed() < Duration::from_secs(10), "never a ghost");
            std::thread::sleep(Duration::from_millis(5));
        }
        let is_ours = |executable: &Path| executable == copy;
        assert_eq!(processes(&is_ours).len(), 1);
        assert!(stop_all(is_ours, Duration::from_secs(10)));
        assert_eq!(ghost.wait().unwrap().signal(), Some(libc::SIGTERM));
    }
}

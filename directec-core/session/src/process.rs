// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::power;
use directec_direct_debug::Capture;
use directec_runtime::LaunchPlan;
use std::fs;
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Code(i32),
    Signal(i32),
    Unknown,
}

impl From<ExitStatus> for Exit {
    fn from(status: ExitStatus) -> Self {
        match (status.code(), status.signal()) {
            (Some(code), _) => Self::Code(code),
            (None, Some(signal)) => Self::Signal(signal),
            (None, None) => Self::Unknown,
        }
    }
}

#[derive(Default)]
struct State {
    exit: Mutex<Option<Exit>>,
    changed: Condvar,
}

impl State {
    fn exit(&self) -> MutexGuard<'_, Option<Exit>> {
        self.exit.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Program {
    id: u32,
    state: Arc<State>,
}

impl Program {
    pub fn start(plan: &LaunchPlan, capture: &Arc<Capture>) -> io::Result<Self> {
        let mut command = Command::new(&plan.program);
        command
            .args(&plan.arguments)
            .env_clear()
            .envs(&plan.environment)
            .current_dir(&plan.working_directory)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(path) = directec_flux::path() {
            command.env(directec_flux::VARIABLE, path);
        }
        let mut child = std::thread::scope(|scope| {
            let starter = std::thread::Builder::new()
                .name("directec-start".into())
                .spawn_scoped(scope, || {
                    power::apply(plan.power);
                    keep_places();
                    command.spawn()
                })?;
            (starter.join()).unwrap_or_else(|_| Err(io::ErrorKind::Other.into()))
        })?;
        if let Some(stream) = child.stdout.take() {
            read("directec-out", stream, capture.clone())?;
        }
        if let Some(stream) = child.stderr.take() {
            read("directec-err", stream, capture.clone())?;
        }
        let id = child.id();
        let state = Arc::new(State::default());
        let watched = state.clone();
        std::thread::Builder::new()
            .name("directec-wait".into())
            .spawn(move || {
                await_end(id);
                let exit = child.wait().map_or(Exit::Unknown, Exit::from);
                *watched.exit() = Some(exit);
                watched.changed.notify_all();
            })?;
        Ok(Self { id, state })
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn wait(&self, timeout: Duration) -> Option<Exit> {
        *self
            .state
            .changed
            .wait_timeout_while(self.state.exit(), timeout, |exit| exit.is_none())
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }
}

fn keep_places() {
    const ASK: u32 = u32::MAX;
    unsafe {
        let now = libc::personality(ASK as _);
        if now >= 0 {
            libc::personality((now | libc::ADDR_NO_RANDOMIZE) as _);
        }
    }
}

fn await_end(id: u32) {
    loop {
        let (result, event) = unsafe {
            let mut event: libc::siginfo_t = std::mem::zeroed();
            let options = libc::WEXITED | libc::WNOWAIT;
            let result = libc::waitid(libc::P_PID, id, &mut event, options);
            (result, event)
        };
        let is_interrupted =
            result != 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted;
        let is_stopped = result == 0
            && !matches!(
                event.si_code,
                libc::CLD_EXITED | libc::CLD_KILLED | libc::CLD_DUMPED
            );
        if !is_interrupted && !is_stopped {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn read(
    name: &str,
    stream: impl io::Read + Send + 'static,
    capture: Arc<Capture>,
) -> io::Result<()> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _ = capture.pump(stream);
        })?;
    Ok(())
}

pub fn is_guest(executable: &Path) -> bool {
    executable.ends_with("bin/linker64")
}

pub fn is_running(is_guest: impl Fn(&Path) -> bool, part: &str) -> bool {
    let part = part.to_ascii_lowercase();
    processes(&is_guest).into_iter().any(|id| {
        let line = fs::read(format!("/proc/{id}/cmdline")).unwrap_or_default();
        let line = String::from_utf8_lossy(&line).to_ascii_lowercase();
        line.contains(&part) || line.replace('/', "\\").contains(&part)
    })
}

pub fn processes(is_guest: &impl Fn(&Path) -> bool) -> Vec<libc::pid_t> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.parse().ok()?;
            let executable = executable(&entry.path())?;
            is_guest(&executable).then_some(id)
        })
        .collect()
}

fn executable(process: &Path) -> Option<PathBuf> {
    fs::read_link(process.join("exe")).ok().or_else(|| {
        let threads = fs::read_dir(process.join("task")).ok()?;
        threads
            .flatten()
            .find_map(|thread| fs::read_link(thread.path().join("exe")).ok())
    })
}

pub fn stop_all(is_guest: impl Fn(&Path) -> bool, grace: Duration) -> bool {
    let signal_all = |signal| {
        let remaining = processes(&is_guest);
        for &id in &remaining {
            unsafe { libc::kill(id, signal) };
        }
        remaining.is_empty()
    };
    if signal_all(libc::SIGTERM) {
        return true;
    }
    let deadline = Instant::now() + grace;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        if processes(&is_guest).is_empty() {
            return true;
        }
    }
    for _ in 0..50 {
        if signal_all(libc::SIGKILL) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

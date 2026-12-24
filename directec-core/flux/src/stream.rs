// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::VARIABLE;
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

const KEPT: usize = 4;
const LONGEST: u64 = 64 << 20;
const WAITING: usize = 16_384;
const PERIOD: Duration = Duration::from_millis(50);
const EXTENSION: &str = "jsonl";

static IS_ON: AtomicBool = AtomicBool::new(false);
static WRITER: Mutex<Option<Writer>> = Mutex::new(None);

struct Writer {
    path: PathBuf,
    lines: SyncSender<String>,
    lost: u64,
    thread: JoinHandle<()>,
}

fn writer() -> MutexGuard<'static, Option<Writer>> {
    WRITER.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, Copy)]
pub enum Value<'a> {
    Integer(i64),
    Real(f64),
    Flag(bool),
    Text(&'a str),
    Raw(&'a str),
}

macro_rules! integers {
    ($($from:ty),*) => {$(
        impl From<$from> for Value<'_> {
            fn from(value: $from) -> Self {
                Self::Integer(value as i64)
            }
        }
    )*};
}
integers!(i32, i64, u16, u32, u64, usize);

impl From<f64> for Value<'_> {
    fn from(value: f64) -> Self {
        Self::Real(value)
    }
}

impl From<bool> for Value<'_> {
    fn from(value: bool) -> Self {
        Self::Flag(value)
    }
}

impl<'a> From<&'a str> for Value<'a> {
    fn from(value: &'a str) -> Self {
        Self::Text(value)
    }
}

impl<'a> From<&'a String> for Value<'a> {
    fn from(value: &'a String) -> Self {
        Self::Text(value)
    }
}

fn quote(line: &mut String, text: &str) {
    line.push('"');
    for letter in text.chars() {
        match letter {
            '"' => line.push_str("\\\""),
            '\\' => line.push_str("\\\\"),
            '\n' => line.push_str("\\n"),
            letter if letter < ' ' => {
                let _ = write!(line, "\\u{:04x}", letter as u32);
            }
            letter => line.push(letter),
        }
    }
    line.push('"');
}

fn add(line: &mut String, value: Value<'_>) {
    let _ = match value {
        Value::Integer(number) => write!(line, "{number}"),
        Value::Real(number) if number.is_finite() => write!(line, "{number:.2}"),
        Value::Real(_) => write!(line, "null"),
        Value::Flag(flag) => write!(line, "{flag}"),
        Value::Raw(json) => write!(line, "{json}"),
        Value::Text(text) => {
            quote(line, text);
            Ok(())
        }
    };
}

fn now() -> i64 {
    let time = unsafe {
        let mut time = std::mem::zeroed();
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time);
        time
    };
    time.tv_sec as i64 * 1_000_000_000 + time.tv_nsec as i64
}

pub fn is_on() -> bool {
    IS_ON.load(Ordering::Relaxed)
}

pub fn path() -> Option<PathBuf> {
    writer().as_ref().map(|writer| writer.path.clone())
}

pub fn tell(kind: &str, fields: &[(&str, Value<'_>)]) {
    let mut line = String::with_capacity(128);
    let _ = write!(
        line,
        "{{\"t\":{},\"p\":{},\"k\":",
        now(),
        std::process::id()
    );
    quote(&mut line, kind);
    for (name, value) in fields {
        line.push(',');
        quote(&mut line, name);
        line.push(':');
        add(&mut line, *value);
    }
    line.push_str("}\n");
    if let Some(writer) = &mut *writer() {
        if let Err(TrySendError::Full(_)) = writer.lines.try_send(line) {
            writer.lost += 1;
        }
    }
}

pub fn open(folder: &Path, started: u64) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let mut former: Vec<_> = (fs::read_dir(folder)?.flatten())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|kind| kind == EXTENSION))
        .collect();
    former.sort_unstable();
    for path in former.iter().rev().skip(KEPT - 1) {
        fs::remove_file(path)?;
    }
    let path = folder.join(format!("{started:015}.{EXTENSION}"));
    join(&path)?;
    Ok(path)
}

pub fn join(path: &Path) -> io::Result<()> {
    close();
    let file = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)?;
    let (lines, received) = sync_channel(WAITING);
    let thread = quietly(|| {
        std::thread::Builder::new()
            .name("directec-flux".into())
            .spawn(move || write(file, &received))
    })?;
    *writer() = Some(Writer {
        path: path.to_owned(),
        lines,
        lost: 0,
        thread,
    });
    IS_ON.store(true, Ordering::Relaxed);
    Ok(())
}

pub fn join_from_environment() {
    if let Some(path) = std::env::var_os(VARIABLE).filter(|_| !is_on()) {
        let _ = join(Path::new(&path));
    }
}

pub fn close() {
    IS_ON.store(false, Ordering::Relaxed);
    let former = writer().take();
    if let Some(Writer { lines, thread, .. }) = former {
        drop(lines);
        let _ = thread.join();
    }
}

fn quietly<T>(start: impl FnOnce() -> T) -> T {
    unsafe {
        let mut all = std::mem::zeroed();
        let mut before = std::mem::zeroed();
        libc::sigfillset(&mut all);
        libc::pthread_sigmask(libc::SIG_SETMASK, &all, &mut before);
        let result = start();
        libc::pthread_sigmask(libc::SIG_SETMASK, &before, std::ptr::null_mut());
        result
    }
}

fn write(mut file: File, lines: &Receiver<String>) {
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10) };
    let mut told_lost = 0;
    while let Ok(first) = lines.recv() {
        std::thread::sleep(PERIOD);
        let mut together = first;
        together.extend(lines.try_iter());
        let lost = writer().as_ref().map_or(told_lost, |writer| writer.lost);
        if lost > told_lost {
            let _ = writeln!(
                together,
                "{{\"t\":{},\"p\":{},\"k\":\"lost\",\"lines\":{lost}}}",
                now(),
                std::process::id()
            );
            told_lost = lost;
        }
        let is_full = file.metadata().is_ok_and(|about| about.len() >= LONGEST);
        if is_full || file.write_all(together.as_bytes()).is_err() {
            IS_ON.store(false, Ordering::Relaxed);
            return;
        }
    }
}

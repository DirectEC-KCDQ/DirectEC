// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod check;
mod files;
mod limit;
mod names;
mod queue;
mod record;
mod servers;
mod web;

pub use servers::{Ranking, Servers};
pub use web::{Ask, Web};

use files::OpenFiles;
use limit::Limit;
use queue::{Queue, Turn};
use record::Record;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const ATTEMPTS: u32 = 6;
const FIRST_PAUSE: Duration = Duration::from_millis(500);
const LOOK_EVERY: Duration = Duration::from_millis(100);
const SILENCE: Duration = Duration::from_secs(10);
const SPARE_ROOM: u64 = 512 << 20;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Network(String),
    Damaged(String),
    Refused(String),
    NoRoom(u64),
    UnsafeName(String),
    Cancelled,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Io(error) => error.fmt(f),
            Self::Network(text) => write!(f, "network: {text}"),
            Self::Damaged(text) => write!(f, "damaged: {text}"),
            Self::Refused(text) => write!(f, "refused: {text}"),
            Self::NoRoom(bytes) => write!(f, "{bytes} bytes missing on the disk"),
            Self::UnsafeName(name) => write!(f, "unsafe name: {name:?}"),
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameFile {
    pub name: String,
    pub size: u64,
    pub sha1: Option<[u8; 20]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub file: usize,
    pub at: u64,
    pub from: usize,
    pub length: usize,
    pub sum: Option<[u8; 20]>,
}

#[derive(Debug, Clone)]
pub struct Piece<K> {
    pub key: K,
    pub bytes: u64,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone)]
pub struct Plan<K> {
    pub version: String,
    pub files: Vec<GameFile>,
    pub folders: Vec<String>,
    pub pieces: Vec<Piece<K>>,
}

impl<K> Plan<K> {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    pub fn download_size(&self) -> u64 {
        self.pieces.iter().map(|piece| piece.bytes).sum()
    }
}

pub trait Source<K>: Sync {
    fn fetch(&self, key: &K, attempt: u32, received: &AtomicU64) -> Result<Vec<u8>>;

    fn hang_up(&self) {}
}

#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub received: AtomicU64,
    pub written: AtomicU64,
    pub size: AtomicU64,
    pub is_checking: AtomicBool,
    pub is_cancelled: AtomicBool,
}

impl Progress {
    pub fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::Relaxed);
    }

    fn has<K>(&self, piece: &Piece<K>) {
        let written: usize = piece.parts.iter().map(|part| part.length).sum();
        self.done.fetch_add(piece.bytes, Ordering::Relaxed);
        self.written.fetch_add(written as u64, Ordering::Relaxed);
    }

    fn go_on(&self) -> Result<()> {
        if self.is_cancelled.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Pace {
    pub connections: usize,
    pub limit: Option<u64>,
}

#[derive(Debug)]
pub struct Download<'a> {
    pub folder: &'a Path,
    pub record: &'a Path,
    pub pace: Pace,
    pub is_repair: bool,
}

impl Download<'_> {
    pub fn run<K: Sync>(
        &self,
        plan: &Plan<K>,
        source: &impl Source<K>,
        progress: &Progress,
    ) -> Result<()> {
        fs::create_dir_all(self.folder)?;
        let names = names::place(
            self.folder,
            plan.files.iter().map(|file| file.name.as_str()),
            plan.folders.iter().map(String::as_str),
        )?;
        progress
            .total
            .store(plan.download_size(), Ordering::Relaxed);
        progress.done.store(0, Ordering::Relaxed);
        progress.size.store(plan.size(), Ordering::Relaxed);
        progress.written.store(0, Ordering::Relaxed);

        let known = Record::read(self.record)?;
        let is_same = known.as_ref().is_some_and(|r| r.version == plan.version);
        let done = match &known {
            Some(record) if is_same && !self.is_repair => record.done(plan.pieces.len()),
            _ => {
                progress.is_checking.store(true, Ordering::Relaxed);
                let done = check::what_is_there(plan, &names.files, progress);
                progress.is_checking.store(false, Ordering::Relaxed);
                progress.written.store(0, Ordering::Relaxed);
                done?
            }
        };
        let old_files = known.map(|record| record.files).unwrap_or_default();
        let record = Record::start(
            self.record,
            &plan.version,
            &old_files,
            &names.relative,
            &done,
        )?;

        let missing: u64 = (plan.files.iter().zip(&names.files))
            .map(|(file, path)| file.size.saturating_sub(occupied(path)))
            .sum();
        let room = files::free_room(self.folder)?.saturating_sub(SPARE_ROOM);
        if missing > room {
            return Err(Error::NoRoom(missing - room));
        }
        for folder in &names.folders {
            fs::create_dir_all(folder)?;
        }
        files::prepare(plan.files.iter().map(|file| file.size).zip(&names.files))?;

        let left: Vec<usize> = (0..plan.pieces.len()).filter(|&at| !done[at]).collect();
        for (piece, _) in plan.pieces.iter().zip(&done).filter(|(_, done)| **done) {
            progress.has(piece);
        }
        self.fetch_all(plan, &names.files, &left, source, &record, progress)?;

        for (file, path) in plan.files.iter().zip(&names.files) {
            if fs::metadata(path)?.len() != file.size {
                return Err(Error::Damaged(file.name.clone()));
            }
        }
        for old in old_files.iter().filter(|old| !names.relative.contains(old)) {
            files::remove_with_folders(self.folder, old);
        }
        record.finish(&names.relative)?;
        Ok(())
    }

    fn fetch_all<K: Sync>(
        &self,
        plan: &Plan<K>,
        paths: &[PathBuf],
        left: &[usize],
        source: &impl Source<K>,
        record: &Record,
        progress: &Progress,
    ) -> Result<()> {
        let files = OpenFiles::new(paths);
        let limit = Limit::new(self.pace.limit);
        let silence = self.pace.limit.map_or(SILENCE, |_| 6 * SILENCE);
        let queue = Queue::new(left.len(), self.pace.limit.is_none());
        let failure: Mutex<Option<Error>> = Mutex::new(None);
        let has_failed = AtomicBool::new(false);
        let go_on = || {
            progress.go_on()?;
            if has_failed.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            Ok(())
        };
        let place = |turn: Turn| -> Result<()> {
            let at = left[turn.at];
            let piece = &plan.pieces[at];
            limit.take(piece.bytes, progress)?;
            let first = u32::from(turn.is_again);
            let ask = |attempt| source.fetch(&piece.key, first + attempt, &progress.received);
            let bytes = insist(ask, &|| {
                if queue.is_placed(turn.at) {
                    return Err(Error::Cancelled);
                }
                go_on()
            })?;
            for part in &piece.parts {
                let bytes = (part.from.checked_add(part.length))
                    .and_then(|end| bytes.get(part.from..end))
                    .ok_or_else(|| Error::Damaged("a piece is too short".into()))?;
                files.write(part.file, part.at, bytes)?;
            }
            if queue.placed(&turn) {
                record.add(at)?;
                progress.has(piece);
            }
            Ok(())
        };
        let work = || -> Result<()> {
            while let Some(turn) = queue.next(&go_on)? {
                let at = turn.at;
                match place(turn) {
                    Err(_) if queue.is_placed(at) => {}
                    result => result?,
                }
            }
            Ok(())
        };
        std::thread::scope(|scope| {
            let (working, ended) = channel::<()>();
            for _ in 0..self.pace.connections.clamp(1, left.len().max(1)) {
                let working = working.clone();
                scope.spawn(|| {
                    let _working = working;
                    if let Err(error) = work() {
                        if !has_failed.swap(true, Ordering::Relaxed) {
                            *failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
                        }
                    }
                });
            }
            drop(working);
            let mut heard = (progress.received.load(Ordering::Relaxed), Instant::now());
            while ended.recv_timeout(LOOK_EVERY) == Err(RecvTimeoutError::Timeout) {
                let received = progress.received.load(Ordering::Relaxed);
                if received != heard.0 {
                    heard = (received, Instant::now());
                }
                let is_over = queue.is_empty() || go_on().is_err();
                if is_over || heard.1.elapsed() > silence {
                    source.hang_up();
                    heard.1 = Instant::now();
                }
            }
        });
        progress.go_on()?;
        let failure = failure.into_inner().unwrap_or_else(PoisonError::into_inner);
        failure.map_or(Ok(()), Err)
    }
}

fn insist<T>(mut fetch: impl FnMut(u32) -> Result<T>, go_on: &dyn Fn() -> Result<()>) -> Result<T> {
    let mut attempt = 0;
    loop {
        go_on()?;
        match fetch(attempt) {
            Err(Error::Network(_) | Error::Damaged(_)) if attempt + 1 < ATTEMPTS => {
                let end = Instant::now() + FIRST_PAUSE * 2u32.pow(attempt);
                while Instant::now() < end {
                    go_on()?;
                    std::thread::sleep(Duration::from_millis(50));
                }
                attempt += 1;
            }
            result => return result,
        }
    }
}

fn occupied(path: &Path) -> u64 {
    let Ok(metadata) = fs::metadata(path) else {
        return 0;
    };
    #[cfg(unix)]
    return std::os::unix::fs::MetadataExt::blocks(&metadata) * 512;
    #[cfg(not(unix))]
    metadata.len()
}

#[cfg(test)]
mod tests;

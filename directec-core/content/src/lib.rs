// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod check;
mod files;
mod limit;
mod names;
mod record;

use files::OpenFiles;
use limit::Limit;
use record::Record;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

const ATTEMPTS: u32 = 6;
const FIRST_PAUSE: Duration = Duration::from_millis(500);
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
    fn fetch(&self, key: &K, attempt: u32) -> Result<Vec<u8>>;
}

#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub is_checking: AtomicBool,
    pub is_cancelled: AtomicBool,
}

impl Progress {
    pub fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::Relaxed);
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

        let known = Record::read(self.record)?;
        let is_same = known.as_ref().is_some_and(|r| r.version == plan.version);
        let done = match &known {
            Some(record) if is_same && !self.is_repair => record.done(plan.pieces.len()),
            _ => {
                progress.is_checking.store(true, Ordering::Relaxed);
                let done = check::what_is_there(plan, &names.files, progress);
                progress.is_checking.store(false, Ordering::Relaxed);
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
        let already: u64 = (plan.pieces.iter().zip(&done))
            .filter_map(|(piece, is_done)| is_done.then_some(piece.bytes))
            .sum();
        progress.done.store(already, Ordering::Relaxed);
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
        let next = AtomicUsize::new(0);
        let failure: Mutex<Option<Error>> = Mutex::new(None);
        let has_failed = AtomicBool::new(false);
        let work = || -> Result<()> {
            while let Some(&at) = left.get(next.fetch_add(1, Ordering::Relaxed)) {
                let piece = &plan.pieces[at];
                limit.take(piece.bytes, progress)?;
                let bytes = insist(|attempt| source.fetch(&piece.key, attempt), &|| {
                    progress.go_on()?;
                    if has_failed.load(Ordering::Relaxed) {
                        return Err(Error::Cancelled);
                    }
                    Ok(())
                })?;
                for part in &piece.parts {
                    let bytes = (part.from.checked_add(part.length))
                        .and_then(|end| bytes.get(part.from..end))
                        .ok_or_else(|| Error::Damaged("a piece is too short".into()))?;
                    files.write(part.file, part.at, bytes)?;
                }
                record.add(at)?;
                progress.done.fetch_add(piece.bytes, Ordering::Relaxed);
            }
            Ok(())
        };
        std::thread::scope(|scope| {
            for _ in 0..self.pace.connections.clamp(1, left.len().max(1)) {
                scope.spawn(|| {
                    if let Err(error) = work() {
                        next.store(left.len(), Ordering::Relaxed);
                        if !has_failed.swap(true, Ordering::Relaxed) {
                            *failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
                        }
                    }
                });
            }
        });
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
                let end = std::time::Instant::now() + FIRST_PAUSE * 2u32.pow(attempt);
                while std::time::Instant::now() < end {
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

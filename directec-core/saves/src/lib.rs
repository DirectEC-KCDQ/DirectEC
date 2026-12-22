// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Copies of the saves of each game, made after every session.
//!
//! Steam looks after the saves of its own games. The others only have what is
//! here: a few states to go back to, and an archive to move to another phone.
//!
//! A copy is a list of files with their digest. The contents are kept once,
//! whatever the number of copies that need them.

#![forbid(unsafe_code)]

mod place;

pub use place::{Place, USER};

use place::{Found, LARGEST_COPY, LARGEST_FILE, MOST_FILES};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The coarsest time of a file system: two seconds, on FAT cards.
const TICK_MS: u64 = 2_000;
const KEPT: usize = 12;
const LIST: &str = "directec-saves.json";
const SCHEMA: u32 = 1;

pub(crate) fn milliseconds(time: SystemTime) -> u64 {
    let since = time.duration_since(SystemTime::UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as u64)
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// A copy that does not exist any more.
    Unknown(u64),
    /// A content that changed since it was copied.
    Damaged(String),
    /// Not an archive of saves, or one that wants to write elsewhere.
    BadArchive(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => error.fmt(f),
            Self::Unknown(id) => write!(f, "no copy {id}"),
            Self::Damaged(name) => write!(f, "damaged copy of {name}"),
            Self::BadArchive(reason) => write!(f, "bad archive: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<zip::result::ZipError> for Error {
    fn from(error: zip::result::ZipError) -> Self {
        match error {
            zip::result::ZipError::Io(error) => Self::Io(error),
            error => Self::BadArchive(error.to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    Session,
    /// What was there before going back to another copy.
    BeforeRestore,
    Imported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    name: String,
    bytes: u64,
    modified: u64,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Copy {
    schema: u32,
    /// When it was made, in milliseconds since 1970. Also its identifier.
    id: u64,
    reason: Reason,
    files: Vec<Entry>,
}

/// What the player sees of a copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub id: u64,
    pub reason: Reason,
    pub files: usize,
    pub bytes: u64,
    /// Last time the game wrote one of the files.
    pub modified: u64,
}

impl Copy {
    fn summary(&self) -> Summary {
        Summary {
            id: self.id,
            reason: self.reason,
            files: self.files.len(),
            bytes: self.files.iter().map(|file| file.bytes).sum(),
            modified: self
                .files
                .iter()
                .map(|file| file.modified)
                .max()
                .unwrap_or(0),
        }
    }

    fn has_same_contents(&self, files: &[Entry]) -> bool {
        let contents = |files: &[Entry]| -> Vec<(String, String)> {
            let pairs = files.iter().map(|f| (f.name.clone(), f.sha256.clone()));
            pairs.collect()
        };
        contents(&self.files) == contents(files)
    }
}

fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Copies at most `limit` bytes, and tells the digest of what was copied.
fn copy_hashed(input: impl Read, output: &mut impl Write, limit: u64) -> io::Result<(u64, String)> {
    let mut input = input.take(limit + 1);
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 128 * 1024];
    let mut bytes = 0;
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        bytes += count as u64;
        if bytes > limit {
            return Err(io::Error::other("the file is too large"));
        }
        hash.update(&buffer[..count]);
        output.write_all(&buffer[..count])?;
    }
    Ok((bytes, format!("{:x}", hash.finalize())))
}

/// Never half written, even if the phone turns off.
fn replace(path: &Path, write: impl FnOnce(&mut File) -> Result<(), Error>) -> Result<(), Error> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".directec-new");
    let aside = path.with_file_name(name);
    let result = File::create(&aside)
        .map_err(Error::from)
        .and_then(|mut file| {
            write(&mut file)?;
            file.sync_all()?;
            Ok(())
        });
    let result = result.and_then(|()| Ok(fs::rename(&aside, path)?));
    if result.is_err() {
        let _ = fs::remove_file(&aside);
    }
    result
}

/// The copies of one game.
pub struct Vault {
    root: PathBuf,
}

impl Vault {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn contents(&self) -> PathBuf {
        self.root.join("files")
    }

    fn content(&self, digest: &str) -> PathBuf {
        self.contents().join(digest)
    }

    /// Newest first. The second value tells if they could all be read.
    fn copies(&self) -> (Vec<Copy>, bool) {
        let mut is_complete = true;
        let mut copies = Vec::new();
        for entry in fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|end| end != "json") {
                continue;
            }
            let copy = fs::read(&path)
                .ok()
                .and_then(|text| serde_json::from_slice::<Copy>(&text).ok())
                .filter(|copy| copy.schema == SCHEMA);
            match copy {
                Some(copy) => copies.push(copy),
                None => is_complete = false,
            }
        }
        copies.sort_by_key(|copy| std::cmp::Reverse(copy.id));
        (copies, is_complete)
    }

    fn copy(&self, id: u64) -> Result<Copy, Error> {
        let copies = self.copies().0;
        let copy = copies.into_iter().find(|copy| copy.id == id);
        copy.ok_or(Error::Unknown(id))
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Summary> {
        self.copies().0.iter().map(Copy::summary).collect()
    }

    /// Copies the saves, unless they are those of the last copy, or there are
    /// none.
    pub fn keep(&self, place: &Place, reason: Reason) -> Result<Option<Summary>, Error> {
        self.keep_found(place.scan().files, reason)
    }

    fn keep_found(&self, found: Vec<Found>, reason: Reason) -> Result<Option<Summary>, Error> {
        if found.is_empty() {
            return Ok(None);
        }
        let last = self.copies().0.into_iter().next();
        let mut files = Vec::with_capacity(found.len());
        for file in found {
            // A file written around the time of the last copy may have changed since
            // without a new time: only its content can tell.
            let is_settled = |copy: &&Copy| file.modified.saturating_add(TICK_MS) < copy.id;
            let settled = last.iter().filter(is_settled);
            let known = settled.flat_map(|copy| &copy.files).find(|known| {
                (&known.name, known.bytes, known.modified)
                    == (&file.name, file.bytes, file.modified)
                    && self.content(&known.sha256).exists()
            });
            let entry = match known {
                Some(known) => known.clone(),
                None => {
                    let (bytes, sha256) = self.store(File::open(&file.path)?)?;
                    Entry {
                        name: file.name,
                        bytes,
                        modified: file.modified,
                        sha256,
                    }
                }
            };
            files.push(entry);
        }
        if last.is_some_and(|last| last.has_same_contents(&files)) {
            return Ok(None);
        }
        self.add(reason, files).map(Some)
    }

    /// Keeps a content under its digest.
    fn store(&self, input: impl Read) -> Result<(u64, String), Error> {
        fs::create_dir_all(self.contents())?;
        let aside = self.contents().join("new");
        let mut file = File::create(&aside)?;
        let (bytes, digest) = copy_hashed(input, &mut file, LARGEST_FILE)?;
        file.sync_all()?;
        fs::rename(&aside, self.content(&digest))?;
        Ok((bytes, digest))
    }

    fn add(&self, reason: Reason, files: Vec<Entry>) -> Result<Summary, Error> {
        let (copies, is_complete) = self.copies();
        // Two copies within the same millisecond, or a clock that went back.
        let after = copies.first().map_or(0, |newest| newest.id + 1);
        let copy = Copy {
            schema: SCHEMA,
            id: milliseconds(SystemTime::now()).max(after),
            reason,
            files,
        };
        fs::create_dir_all(&self.root)?;
        let text = serde_json::to_vec(&copy).map_err(io::Error::from)?;
        replace(&self.root.join(format!("{}.json", copy.id)), |file| {
            Ok(file.write_all(&text)?)
        })?;
        // Contents of a copy that cannot be read must not be lost with it.
        if is_complete {
            self.forget_oldest(&copy, &copies)?;
        }
        Ok(copy.summary())
    }

    fn forget_oldest(&self, newest: &Copy, others: &[Copy]) -> Result<(), Error> {
        let (kept, forgotten) = others.split_at(others.len().min(KEPT - 1));
        for copy in forgotten {
            fs::remove_file(self.root.join(format!("{}.json", copy.id)))?;
        }
        let kept = kept.iter().chain([newest]);
        let needed: HashSet<&str> = kept
            .flat_map(|copy| &copy.files)
            .map(|file| file.sha256.as_str())
            .collect();
        for entry in fs::read_dir(self.contents())?.flatten() {
            if !entry
                .file_name()
                .to_str()
                .is_some_and(|name| needed.contains(name))
            {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    /// Goes back to a copy, after having copied what is there.
    pub fn restore(&self, place: &Place, id: u64) -> Result<(), Error> {
        let copy = self.copy(id)?;
        // Everything is checked first: saves are never half replaced by mistake.
        let mut targets = Vec::with_capacity(copy.files.len());
        for file in &copy.files {
            let damaged = || Error::Damaged(file.name.clone());
            let content = File::open(self.content(&file.sha256)).map_err(|_| damaged())?;
            let (_, digest) = copy_hashed(content, &mut io::sink(), LARGEST_FILE)?;
            if digest != file.sha256 {
                return Err(damaged());
            }
            // The folder of the game may be gone, or never have been known.
            if let Some(path) = place.path_of(&file.name) {
                targets.push((file, path));
            }
        }
        let present = place.scan().files;
        let paths: Vec<(String, PathBuf)> = present
            .iter()
            .map(|file| (file.name.clone(), file.path.clone()))
            .collect();
        self.keep_found(present, Reason::BeforeRestore)?;
        for (_, path) in &targets {
            place.prepare(path)?;
        }
        for (file, path) in &targets {
            replace(path, |output| {
                io::copy(&mut File::open(self.content(&file.sha256))?, output)?;
                // Some games compare the date with the one in their index.
                let modified = SystemTime::UNIX_EPOCH + Duration::from_millis(file.modified);
                Ok(output.set_modified(modified)?)
            })?;
        }
        // Files the game made since then would mix with those of the copy.
        for (name, path) in paths {
            if !copy.files.iter().any(|file| file.name == name) {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    /// Writes an archive for another phone.
    pub fn export(&self, id: u64, output: impl Write + Seek) -> Result<(), Error> {
        let copy = self.copy(id)?;
        let mut zip = zip::ZipWriter::new(output);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(LIST, options)?;
        zip.write_all(&serde_json::to_vec_pretty(&copy).map_err(io::Error::from)?)?;
        for file in &copy.files {
            zip.start_file(&file.name, options)?;
            io::copy(&mut File::open(self.content(&file.sha256))?, &mut zip)?;
        }
        zip.finish()?.flush()?;
        Ok(())
    }

    /// Adds the copy of an archive, without touching the saves of the game.
    pub fn import(&self, archive: impl Read + Seek) -> Result<Summary, Error> {
        let bad = |reason: &str| Error::BadArchive(reason.to_owned());
        let mut zip = zip::ZipArchive::new(archive)?;
        let mut text = Vec::new();
        let list = zip.by_name(LIST).map_err(|_| bad("no list of files"))?;
        list.take(16 << 20).read_to_end(&mut text)?;
        let copy: Copy = serde_json::from_slice(&text).map_err(|error| bad(&error.to_string()))?;
        if copy.schema != SCHEMA {
            return Err(bad("made by another version of DirectEC"));
        }
        let total = copy
            .files
            .iter()
            .try_fold(0u64, |sum, file| sum.checked_add(file.bytes));
        let is_reasonable = !copy.files.is_empty()
            && copy.files.len() <= MOST_FILES
            && total.is_some_and(|total| total <= LARGEST_COPY);
        if !is_reasonable {
            return Err(bad("empty or too large"));
        }
        // Any game has these folders: only the names are checked here.
        let anywhere = Place {
            prefix: PathBuf::new(),
            game: Some(PathBuf::new()),
        };
        let mut names = HashSet::new();
        for file in &copy.files {
            let is_known = anywhere.path_of(&file.name).is_some() && is_digest(&file.sha256);
            if !is_known || !names.insert(file.name.to_lowercase()) {
                return Err(bad(&format!("unexpected file {:?}", file.name)));
            }
        }
        for file in &copy.files {
            let content = zip.by_name(&file.name)?;
            let (bytes, digest) = self.store(content.take(file.bytes + 1))?;
            if (bytes, &digest) != (file.bytes, &file.sha256) {
                return Err(Error::Damaged(file.name.clone()));
            }
        }
        self.add(Reason::Imported, copy.files)
    }
}

#[cfg(test)]
mod tests;

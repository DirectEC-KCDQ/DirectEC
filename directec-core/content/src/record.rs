// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

#[derive(Debug, Default)]
pub struct Known {
    pub version: String,
    pub files: Vec<String>,
    pieces: BTreeSet<usize>,
    is_complete: bool,
}

impl Known {
    pub fn done(&self, pieces: usize) -> Vec<bool> {
        (0..pieces)
            .map(|at| self.is_complete || self.pieces.contains(&at))
            .collect()
    }
}

pub struct Record {
    file: Mutex<File>,
    path: std::path::PathBuf,
    version: String,
}

fn head<'a>(version: &str, files: impl Iterator<Item = &'a String>) -> String {
    let mut text = format!("version {version}\n");
    for name in files {
        text += &format!("file {name}\n");
    }
    text
}

fn replace(path: &Path, text: &str) -> io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, text)?;
    fs::rename(new, path)
}

impl Record {
    pub fn read(path: &Path) -> io::Result<Option<Known>> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let mut known = Known::default();
        let whole = text.rfind('\n').map_or("", |end| &text[..end]);
        for line in whole.lines() {
            match line.split_once(' ') {
                Some(("version", version)) => version.clone_into(&mut known.version),
                Some(("file", name)) => known.files.push(name.to_owned()),
                Some(("piece", at)) => known.pieces.extend(at.parse::<usize>()),
                None if line == "complete" => known.is_complete = true,
                _ => {}
            }
        }
        Ok(Some(known))
    }

    pub fn start(
        path: &Path,
        version: &str,
        old: &[String],
        new: &[String],
        done: &[bool],
    ) -> io::Result<Self> {
        let files: BTreeSet<&String> = old.iter().chain(new).collect();
        let mut text = head(version, files.into_iter());
        for (at, _) in done.iter().enumerate().filter(|(_, is_done)| **is_done) {
            text += &format!("piece {at}\n");
        }
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        replace(path, &text)?;
        Ok(Self {
            file: Mutex::new(OpenOptions::new().append(true).open(path)?),
            path: path.to_owned(),
            version: version.to_owned(),
        })
    }

    pub fn add(&self, piece: usize) -> io::Result<()> {
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        file.write_all(format!("piece {piece}\n").as_bytes())
    }

    pub fn finish(self, files: &[String]) -> io::Result<()> {
        drop(self.file);
        replace(
            &self.path,
            &(head(&self.version, files.iter()) + "complete\n"),
        )
    }
}

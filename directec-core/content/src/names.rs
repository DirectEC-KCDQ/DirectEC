// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Error, Result};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Names {
    pub files: Vec<PathBuf>,
    pub relative: Vec<String>,
    pub folders: Vec<PathBuf>,
}

struct Case<'a> {
    root: &'a Path,
    known: HashMap<String, String>,
    read: Vec<String>,
}

impl Case<'_> {
    fn settle(&mut self, name: &str) -> Result<String> {
        let mut settled = String::new();
        for part in name
            .split(['/', '\\'])
            .filter(|part| !part.is_empty() && *part != ".")
        {
            let is_safe = !part.trim_end_matches([' ', '.']).is_empty()
                && !part.contains([':', '\0', '*', '?', '"', '<', '>', '|']);
            if !is_safe {
                return Err(Error::UnsafeName(name.to_owned()));
            }
            self.look_at(&settled);
            let key = format!("{settled}/{}", part.to_lowercase());
            let real = self.known.entry(key).or_insert_with(|| part.to_owned());
            if !settled.is_empty() {
                settled.push('/');
            }
            settled.push_str(real);
        }
        if settled.is_empty() || name.starts_with(['/', '\\']) {
            return Err(Error::UnsafeName(name.to_owned()));
        }
        Ok(settled)
    }

    fn look_at(&mut self, folder: &str) {
        if self.read.iter().any(|read| read == folder) {
            return;
        }
        self.read.push(folder.to_owned());
        let entries = fs::read_dir(self.root.join(folder));
        for entry in entries.into_iter().flatten().flatten() {
            if let Ok(name) = entry.file_name().into_string() {
                let key = format!("{folder}/{}", name.to_lowercase());
                self.known.entry(key).or_insert(name);
            }
        }
    }
}

pub fn place<'a>(
    root: &Path,
    files: impl Iterator<Item = &'a str>,
    folders: impl Iterator<Item = &'a str>,
) -> Result<Names> {
    let mut case = Case {
        root,
        known: HashMap::new(),
        read: Vec::new(),
    };
    let relative = files
        .map(|name| case.settle(name))
        .collect::<Result<Vec<_>>>()?;
    let folders = folders
        .map(|name| case.settle(name))
        .collect::<Result<Vec<_>>>()?;
    Ok(Names {
        files: relative.iter().map(|name| root.join(name)).collect(),
        relative,
        folders: folders.iter().map(|name| root.join(name)).collect(),
    })
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::files::write;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::Path;

const JOURNAL: &str = "session.json";
const LOCK: &str = "session.lock";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Journal {
    pub game: String,
    pub settings: Map<String, Value>,
    pub started: u64,
    pub end: Option<End>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct End {
    pub seconds: u64,
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub error: Option<String>,
    pub has_shown: Option<bool>,
    pub is_closed: bool,
}

impl Journal {
    pub fn read(logs: &Path) -> Option<Self> {
        serde_json::from_slice(&fs::read(logs.join(JOURNAL)).ok()?).ok()
    }

    pub fn write(&self, logs: &Path) -> io::Result<()> {
        write(&logs.join(JOURNAL), self)
    }
}

#[derive(Debug)]
pub struct Playing(#[allow(dead_code)] File);

impl Playing {
    pub fn start(logs: &Path) -> io::Result<Self> {
        fs::create_dir_all(logs)?;
        let file = File::create(logs.join(LOCK))?;
        file.lock()?;
        Ok(Self(file))
    }
}

pub fn is_playing(logs: &Path) -> io::Result<bool> {
    let file = match File::open(logs.join(LOCK)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    match file.try_lock_shared() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

const MOST_OPEN: usize = 128;

pub struct OpenFiles<'a> {
    paths: &'a [PathBuf],
    open: Mutex<VecDeque<(usize, Arc<File>)>>,
}

impl<'a> OpenFiles<'a> {
    pub fn new(paths: &'a [PathBuf]) -> Self {
        Self {
            paths,
            open: Mutex::default(),
        }
    }

    pub fn write(&self, file: usize, at: u64, bytes: &[u8]) -> io::Result<()> {
        write_at(&*self.file(file)?, at, bytes)
    }

    fn file(&self, at: usize) -> io::Result<Arc<File>> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, file)) = open.iter().find(|(known, _)| *known == at) {
            return Ok(file.clone());
        }
        let file = Arc::new(OpenOptions::new().write(true).open(&self.paths[at])?);
        if open.len() == MOST_OPEN {
            open.pop_front();
        }
        open.push_back((at, file.clone()));
        Ok(file)
    }
}

#[cfg(unix)]
fn write_at(file: &File, at: u64, bytes: &[u8]) -> io::Result<()> {
    std::os::unix::fs::FileExt::write_all_at(file, bytes, at)
}

#[cfg(windows)]
fn write_at(file: &File, mut at: u64, mut bytes: &[u8]) -> io::Result<()> {
    while !bytes.is_empty() {
        let written = std::os::windows::fs::FileExt::seek_write(file, bytes, at)?;
        bytes = &bytes[written..];
        at += written as u64;
    }
    Ok(())
}

pub fn prepare<'a>(files: impl Iterator<Item = (u64, &'a PathBuf)>) -> io::Result<()> {
    let mut last = PathBuf::new();
    for (size, path) in files {
        if let Some(folder) = path.parent().filter(|folder| *folder != last) {
            fs::create_dir_all(folder)?;
            folder.clone_into(&mut last);
        }
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        if file.metadata()?.len() != size {
            file.set_len(size)?;
        }
    }
    Ok(())
}

pub fn remove_with_folders(root: &Path, name: &str) {
    let path = root.join(name);
    if fs::remove_file(&path).is_err() {
        return;
    }
    let folders = path
        .ancestors()
        .skip(1)
        .take_while(|folder| *folder != root);
    for folder in folders {
        if fs::remove_dir(folder).is_err() {
            return;
        }
    }
}

#[cfg(unix)]
pub fn free_room(folder: &Path) -> io::Result<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(folder.as_os_str().as_bytes())?;
    let mut room = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(path.as_ptr(), room.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let room = unsafe { room.assume_init() };
    #[allow(clippy::unnecessary_cast)]
    Ok(room.f_bavail as u64 * room.f_frsize as u64)
}

#[cfg(not(unix))]
pub fn free_room(_: &Path) -> io::Result<u64> {
    Ok(u64::MAX)
}

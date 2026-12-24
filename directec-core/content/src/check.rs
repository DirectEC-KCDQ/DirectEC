// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Plan, Progress, Result};
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

const READ_AT_ONCE: usize = 1 << 20;

pub fn what_is_there<K: Sync>(
    plan: &Plan<K>,
    paths: &[PathBuf],
    progress: &Progress,
) -> Result<Vec<bool>> {
    let mut parts: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
    for (piece, content) in plan.pieces.iter().enumerate() {
        for (at, part) in content.parts.iter().enumerate() {
            parts.entry(part.file).or_default().push((piece, at));
        }
    }
    let found: Vec<(usize, Vec<(usize, usize)>)> = parts
        .into_iter()
        .filter(|(file, _)| paths[*file].is_file())
        .collect();
    let is_there: Vec<AtomicUsize> = plan.pieces.iter().map(|_| AtomicUsize::new(0)).collect();
    let next = AtomicUsize::new(0);
    let failure = Mutex::new(None);
    let is_stopped = AtomicBool::new(false);
    let threads = std::thread::available_parallelism().map_or(2, |count| count.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((file, parts)) = found.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if is_stopped.load(Ordering::Relaxed) {
                        return;
                    }
                    match right_parts(plan, *file, &paths[*file], parts, progress) {
                        Ok(right) => {
                            for piece in right {
                                is_there[piece].fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        Err(error) => {
                            is_stopped.store(true, Ordering::Relaxed);
                            *failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
                        }
                    }
                }
            });
        }
    });
    if let Some(error) = failure.into_inner().unwrap_or_else(PoisonError::into_inner) {
        return Err(error);
    }
    Ok(plan
        .pieces
        .iter()
        .zip(is_there)
        .map(|(piece, count)| !piece.parts.is_empty() && count.into_inner() == piece.parts.len())
        .collect())
}

fn right_parts<K>(
    plan: &Plan<K>,
    file: usize,
    path: &PathBuf,
    parts: &[(usize, usize)],
    progress: &Progress,
) -> Result<Vec<usize>> {
    let mut content = File::open(path)?;
    let known = &plan.files[file];
    if let Some(sha1) = known.sha1 {
        if content.metadata()?.len() == known.size
            && sum(&mut content, known.size, progress)? == Some(sha1)
        {
            return Ok(parts.iter().map(|(piece, _)| *piece).collect());
        }
    }
    let mut right = Vec::new();
    for (piece, at) in parts {
        let part = &plan.pieces[*piece].parts[*at];
        let Some(wanted) = part.sum else { continue };
        content.seek(SeekFrom::Start(part.at))?;
        if sum(&mut content, part.length as u64, progress)? == Some(wanted) {
            right.push(*piece);
        }
    }
    Ok(right)
}

fn sum(content: &mut impl Read, length: u64, progress: &Progress) -> Result<Option<[u8; 20]>> {
    let mut hasher = Sha1::new();
    let mut buffer = vec![0; READ_AT_ONCE.min(length as usize)];
    let mut left = length;
    while left > 0 {
        progress.go_on()?;
        let wanted = left.min(buffer.len() as u64) as usize;
        match content.read_exact(&mut buffer[..wanted]) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(error) => return Err(error.into()),
        }
        hasher.update(&buffer[..wanted]);
        progress.written.fetch_add(wanted as u64, Ordering::Relaxed);
        left -= wanted as u64;
    }
    Ok(Some(hasher.finalize().into()))
}

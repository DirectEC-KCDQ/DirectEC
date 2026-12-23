// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::native::{self, DirectecPipeline, DirectecReplay, Pipelines};
use crate::recorder::{c_paths, pointers};
use std::ffi::c_void;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pipeline {
    pub kind: Pipelines,
    pub hash: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Compiled,
    /// This driver lacks something the pipeline needs.
    Unsupported,
    /// Refused by the driver, or damaged.
    Failed,
}

impl Outcome {
    fn from_native(value: u32) -> Self {
        match value {
            0 => Self::Compiled,
            1 => Self::Unsupported,
            _ => Self::Failed,
        }
    }
}

/// Follows a replay, from the threads that compile.
pub trait Watcher: Sync {
    /// The driver receives the pipeline: it may crash.
    fn begin(&self, thread: usize, index: usize);
    fn end(&self, thread: usize, index: usize, outcome: Outcome);
    fn is_cancelled(&self) -> bool;
}

pub struct Replay {
    pub archives: Vec<PathBuf>,
    /// Key of the description of the program that created the pipelines.
    pub application: Option<u64>,
    /// In the order they are compiled.
    pub pipelines: Vec<Pipeline>,
    pub threads: usize,
}

/// The driver cannot be used, or the archives cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplayError;

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("nothing can be compiled: no driver, or no readable archive")
    }
}

impl std::error::Error for ReplayError {}

/// # Safety
/// `user` must be the watcher given to `directec_replay`.
unsafe fn watcher<'a, W>(user: *mut c_void) -> &'a W {
    // SAFETY: according to the caller.
    unsafe { &*user.cast::<W>() }
}

unsafe extern "C" fn begin<W: Watcher>(user: *mut c_void, thread: u32, index: usize) {
    // SAFETY: called by `directec_replay` with the pointer given to it.
    unsafe { watcher::<W>(user) }.begin(thread as usize, index);
}

unsafe extern "C" fn end<W: Watcher>(user: *mut c_void, thread: u32, index: usize, outcome: u32) {
    // SAFETY: as above.
    unsafe { watcher::<W>(user) }.end(thread as usize, index, Outcome::from_native(outcome));
}

unsafe extern "C" fn is_cancelled<W: Watcher>(user: *mut c_void) -> bool {
    // SAFETY: as above.
    unsafe { watcher::<W>(user) }.is_cancelled()
}

/// Compiles the pipelines. A process does it once, for one program: the functions of the
/// driver are global. It must be made for this, as the driver may crash.
pub fn replay<W: Watcher>(replay: &Replay, watcher: &W) -> Result<(), ReplayError> {
    let archives = c_paths(&replay.archives);
    let archives = pointers(&archives);
    let pipelines: Vec<_> = replay
        .pipelines
        .iter()
        .map(|pipeline| DirectecPipeline {
            tag: pipeline.kind as u32,
            reserved: 0,
            hash: pipeline.hash,
        })
        .collect();
    let request = DirectecReplay {
        archives: archives.as_ptr(),
        archive_count: archives.len(),
        application: replay.application.unwrap_or_default(),
        pipelines: pipelines.as_ptr(),
        pipeline_count: pipelines.len(),
        threads: replay.threads.max(1) as u32,
        user: std::ptr::from_ref(watcher).cast_mut().cast(),
        begin: begin::<W>,
        end: end::<W>,
        is_cancelled: is_cancelled::<W>,
    };
    // SAFETY: everything lives during the call, and the watcher may be shared.
    if unsafe { native::directec_replay(&request) } {
        Ok(())
    } else {
        Err(ReplayError)
    }
}

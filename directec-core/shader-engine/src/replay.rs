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
    Unsupported,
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

pub trait Watcher: Sync {
    fn begin(&self, thread: usize, index: usize);
    fn end(&self, thread: usize, index: usize, outcome: Outcome);
    fn is_cancelled(&self) -> bool;
}

pub struct Replay {
    pub archives: Vec<PathBuf>,
    pub application: Option<u64>,
    pub pipelines: Vec<Pipeline>,
    pub threads: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplayError;

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("nothing can be compiled: no driver, or no readable archive")
    }
}

impl std::error::Error for ReplayError {}

unsafe fn watcher<'a, W>(user: *mut c_void) -> &'a W {
    unsafe { &*user.cast::<W>() }
}

unsafe extern "C" fn begin<W: Watcher>(user: *mut c_void, thread: u32, index: usize) {
    unsafe { watcher::<W>(user) }.begin(thread as usize, index);
}

unsafe extern "C" fn end<W: Watcher>(user: *mut c_void, thread: u32, index: usize, outcome: u32) {
    unsafe { watcher::<W>(user) }.end(thread as usize, index, Outcome::from_native(outcome));
}

unsafe extern "C" fn is_cancelled<W: Watcher>(user: *mut c_void) -> bool {
    unsafe { watcher::<W>(user) }.is_cancelled()
}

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
    if unsafe { native::directec_replay(&request) } {
        Ok(())
    } else {
        Err(ReplayError)
    }
}

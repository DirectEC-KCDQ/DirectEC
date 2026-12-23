// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The declarations of `native/engine.h`.

use std::ffi::{c_char, c_void};

#[repr(C)]
pub struct DirectecRecorder {
    _private: [u8; 0],
}

/// Structures given to [`crate::Recorder::record`].
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Object {
    Sampler = 0,
    YcbcrConversion = 1,
    SetLayout = 2,
    PipelineLayout = 3,
    ShaderModule = 4,
    RenderPass = 5,
    RenderPass2 = 6,
}

/// Numbered as in the archives.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pipelines {
    Graphics = 6,
    Compute = 7,
    RayTracing = 9,
}

#[repr(C)]
pub struct DirectecPipeline {
    pub tag: u32,
    pub reserved: u32,
    pub hash: u64,
}

#[repr(C)]
pub struct DirectecReplay {
    pub archives: *const *const c_char,
    pub archive_count: usize,
    pub application: u64,
    pub pipelines: *const DirectecPipeline,
    pub pipeline_count: usize,
    pub threads: u32,
    pub user: *mut c_void,
    pub begin: unsafe extern "C" fn(*mut c_void, u32, usize),
    /// The last argument is a `DirectecOutcome`.
    pub end: unsafe extern "C" fn(*mut c_void, u32, usize, u32),
    pub is_cancelled: unsafe extern "C" fn(*mut c_void) -> bool,
}

extern "C" {
    pub fn directec_recorder_new(
        path: *const c_char,
        used: *const c_char,
        known: *const *const c_char,
        known_count: usize,
        application: *const c_void,
        features: *const c_void,
        enabled_features: *const c_void,
    ) -> *mut DirectecRecorder;
    pub fn directec_recorder_free(recorder: *mut DirectecRecorder);
    pub fn directec_record(
        recorder: *mut DirectecRecorder,
        kind: Object,
        handle: u64,
        info: *const c_void,
    ) -> bool;
    pub fn directec_record_pipelines(
        recorder: *mut DirectecRecorder,
        kind: Pipelines,
        count: u32,
        infos: *const c_void,
        pipelines: *const u64,
        device: *mut c_void,
        identify: *const c_void,
    ) -> bool;
    pub fn directec_replay(replay: *const DirectecReplay) -> bool;
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::native::{self, DirectecRecorder, Object, Pipelines};
use std::ffi::{c_char, c_void, CString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};

pub struct Recorder(NonNull<DirectecRecorder>);

unsafe impl Send for Recorder {}
unsafe impl Sync for Recorder {}

pub(crate) fn c_paths(paths: &[PathBuf]) -> Vec<CString> {
    paths
        .iter()
        .filter_map(|path| CString::new(path.as_os_str().as_bytes()).ok())
        .collect()
}

pub(crate) fn pointers(texts: &[CString]) -> Vec<*const c_char> {
    texts.iter().map(|text| text.as_ptr()).collect()
}

impl Recorder {
    pub unsafe fn new(
        path: &Path,
        used: &Path,
        known: &[PathBuf],
        application: *const c_void,
        features: *const c_void,
        enabled_features: *const c_void,
    ) -> Option<Self> {
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        let used = CString::new(used.as_os_str().as_bytes()).ok()?;
        let known = c_paths(known);
        let known = pointers(&known);
        let recorder = unsafe {
            native::directec_recorder_new(
                path.as_ptr(),
                used.as_ptr(),
                known.as_ptr(),
                known.len(),
                application,
                features,
                enabled_features,
            )
        };
        NonNull::new(recorder).map(Self)
    }

    pub unsafe fn record(&self, kind: Object, object: u64, info: *const c_void) -> bool {
        unsafe { native::directec_record(self.0.as_ptr(), kind, object, info) }
    }

    pub unsafe fn record_pipelines(
        &self,
        kind: Pipelines,
        infos: *const c_void,
        pipelines: &[u64],
        device: *mut c_void,
        identify: *const c_void,
    ) -> bool {
        let device = if identify.is_null() {
            ptr::null_mut()
        } else {
            device
        };
        unsafe {
            native::directec_record_pipelines(
                self.0.as_ptr(),
                kind,
                pipelines.len() as u32,
                infos,
                pipelines.as_ptr(),
                device,
                identify,
            )
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        unsafe { native::directec_recorder_free(self.0.as_ptr()) };
    }
}

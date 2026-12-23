// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::native::{self, DirectecRecorder, Object, Pipelines};
use std::ffi::{c_char, c_void, CString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};

/// Writes the pipelines of a device to an archive, from a thread of its own.
pub struct Recorder(NonNull<DirectecRecorder>);

// SAFETY: the recorder of Fossilize has a lock for the calls that record.
unsafe impl Send for Recorder {}
// SAFETY: as above.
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
    /// Writes to `<path>.<number>.foz` what neither `<path>.foz` nor the `known` archives
    /// hold, and to `<used>.<number>.foz` the names of all the pipelines, even those already
    /// known. The new thread has the signal mask and the priority of the caller.
    ///
    /// # Safety
    /// `application` must be null or point to a `VkApplicationInfo`, `features` must be
    /// the `pNext` chain of a `VkDeviceCreateInfo` and `enabled_features` its
    /// `pEnabledFeatures`.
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
        // SAFETY: the texts live during the call, the rest is up to the caller.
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

    /// Whether the object could be recorded. The pipelines made of one that could not are
    /// not recorded either.
    ///
    /// # Safety
    /// `info` must point to the structure `object` was created from.
    pub unsafe fn record(&self, kind: Object, object: u64, info: *const c_void) -> bool {
        // SAFETY: the recorder is alive, the rest is up to the caller.
        unsafe { native::directec_record(self.0.as_ptr(), kind, object, info) }
    }

    /// `identify` is `vkGetShaderModuleCreateInfoIdentifierEXT`, null for a program that
    /// does not use the identifiers of shaders.
    ///
    /// # Safety
    /// `infos` must point to the structures `pipelines` were created from, on `device`.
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
        // SAFETY: the recorder is alive, the rest is up to the caller.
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
    /// Waits until everything is written.
    fn drop(&mut self) {
        // SAFETY: created by `directec_recorder_new`, and not used anymore.
        unsafe { native::directec_recorder_free(self.0.as_ptr()) };
    }
}

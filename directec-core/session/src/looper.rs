// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Waits for descriptors and for the display. Declarations follow `looper.h`
//! and `choreographer.h` of the NDK.

use std::cell::Cell;
use std::ffi::{c_int, c_void};
use std::io;
use std::marker::PhantomData;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::ptr::{self, NonNull};

#[repr(C)]
struct ALooper {
    _opaque: [u8; 0],
}

#[repr(C)]
struct AChoreographer {
    _opaque: [u8; 0],
}

type FrameCallback = unsafe extern "C" fn(i64, *mut c_void);

const PREPARE_ALLOW_NON_CALLBACKS: c_int = 1;
const EVENT_INPUT: c_int = 1;
const POLL_ERROR: c_int = -4;
/// The descriptors are all checked after each wait: which one woke the thread
/// does not matter.
const IDENT: c_int = 1;

#[link(name = "android")]
extern "C" {
    fn ALooper_prepare(options: c_int) -> *mut ALooper;
    fn ALooper_addFd(
        looper: *mut ALooper,
        fd: c_int,
        ident: c_int,
        events: c_int,
        callback: *const c_void,
        data: *mut c_void,
    ) -> c_int;
    fn ALooper_removeFd(looper: *mut ALooper, fd: c_int) -> c_int;
    fn ALooper_pollOnce(
        timeout: c_int,
        fd: *mut c_int,
        events: *mut c_int,
        data: *mut *mut c_void,
    ) -> c_int;
    fn AChoreographer_getInstance() -> *mut AChoreographer;
    fn AChoreographer_postFrameCallback64(
        choreographer: *mut AChoreographer,
        callback: FrameCallback,
        data: *mut c_void,
    );
}

/// The looper of the current thread, which must stay on it.
pub struct Looper {
    looper: NonNull<ALooper>,
    choreographer: NonNull<AChoreographer>,
    /// Written by the callback. Leaked, as the callback may still be posted when
    /// this is dropped.
    vsync: &'static Cell<Option<i64>>,
    is_posted: Cell<bool>,
    _not_send: PhantomData<*mut ()>,
}

impl Looper {
    pub fn new() -> Option<Self> {
        // SAFETY: creates the looper of this thread, which lives as long as it.
        let looper = NonNull::new(unsafe { ALooper_prepare(PREPARE_ALLOW_NON_CALLBACKS) })?;
        // SAFETY: this thread has a looper; the choreographer lives as long as it.
        let choreographer = NonNull::new(unsafe { AChoreographer_getInstance() })?;
        Some(Self {
            looper,
            choreographer,
            vsync: Box::leak(Box::default()),
            is_posted: Cell::new(false),
            _not_send: PhantomData,
        })
    }

    /// Wakes [`Self::wait`] while `fd` is readable. To be removed before it is
    /// closed.
    pub fn add(&self, fd: BorrowedFd<'_>) -> io::Result<()> {
        // SAFETY: the looper is alive; without callback, no pointer is kept.
        let status = unsafe {
            ALooper_addFd(
                self.looper.as_ptr(),
                fd.as_raw_fd(),
                IDENT,
                EVENT_INPUT,
                ptr::null(),
                ptr::null_mut(),
            )
        };
        if status == 1 {
            Ok(())
        } else {
            Err(io::Error::other("the looper refused a descriptor"))
        }
    }

    pub fn remove(&self, fd: BorrowedFd<'_>) {
        // SAFETY: the looper is alive.
        unsafe { ALooper_removeFd(self.looper.as_ptr(), fd.as_raw_fd()) };
    }

    /// Wakes [`Self::wait`] at the next refresh of the display.
    pub fn request_vsync(&self) {
        unsafe extern "C" fn callback(time: i64, vsync: *mut c_void) {
            // SAFETY: given below, never freed, and only used by this thread.
            unsafe { &*vsync.cast::<Cell<Option<i64>>>() }.set(Some(time));
        }
        if !self.is_posted.replace(true) {
            // SAFETY: the choreographer is alive, and calls back on this thread.
            unsafe {
                AChoreographer_postFrameCallback64(
                    self.choreographer.as_ptr(),
                    callback,
                    ptr::from_ref(self.vsync).cast_mut().cast(),
                );
            }
        }
    }

    /// Waits for something to do. Returns the time of the refresh, in
    /// nanoseconds, if it was requested and happened.
    pub fn wait(&self) -> io::Result<Option<i64>> {
        // SAFETY: this thread has a looper; the outputs may be null.
        let status =
            unsafe { ALooper_pollOnce(-1, ptr::null_mut(), ptr::null_mut(), ptr::null_mut()) };
        if status == POLL_ERROR {
            return Err(io::Error::other("waiting for events failed"));
        }
        let vsync = self.vsync.take();
        if vsync.is_some() {
            self.is_posted.set(false);
        }
        Ok(vsync)
    }
}

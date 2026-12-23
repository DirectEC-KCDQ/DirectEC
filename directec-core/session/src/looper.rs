// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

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

pub struct Looper {
    looper: NonNull<ALooper>,
    choreographer: NonNull<AChoreographer>,
    vsync: &'static Cell<Option<i64>>,
    is_posted: Cell<bool>,
    _not_send: PhantomData<*mut ()>,
}

impl Looper {
    pub fn new() -> Option<Self> {
        let looper = NonNull::new(unsafe { ALooper_prepare(PREPARE_ALLOW_NON_CALLBACKS) })?;
        let choreographer = NonNull::new(unsafe { AChoreographer_getInstance() })?;
        Some(Self {
            looper,
            choreographer,
            vsync: Box::leak(Box::default()),
            is_posted: Cell::new(false),
            _not_send: PhantomData,
        })
    }

    pub fn add(&self, fd: BorrowedFd<'_>) -> io::Result<()> {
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
        unsafe { ALooper_removeFd(self.looper.as_ptr(), fd.as_raw_fd()) };
    }

    pub fn request_vsync(&self) {
        unsafe extern "C" fn callback(time: i64, vsync: *mut c_void) {
            unsafe { &*vsync.cast::<Cell<Option<i64>>>() }.set(Some(time));
        }
        if !self.is_posted.replace(true) {
            unsafe {
                AChoreographer_postFrameCallback64(
                    self.choreographer.as_ptr(),
                    callback,
                    ptr::from_ref(self.vsync).cast_mut().cast(),
                );
            }
        }
    }

    pub fn wait(&self) -> io::Result<Option<i64>> {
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

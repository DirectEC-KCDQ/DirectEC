// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![allow(clippy::missing_const_for_thread_local)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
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

thread_local! {
    static NEXT: Cell<usize> = const { Cell::new(1) };
    static TIMES: RefCell<BTreeMap<usize, Option<i64>>> = const { RefCell::new(BTreeMap::new()) };
}

struct Ticket(usize, PhantomData<*mut ()>);

impl Ticket {
    fn new() -> Option<Self> {
        let id = NEXT.get();
        NEXT.set(id.checked_add(1)?);
        TIMES.with_borrow_mut(|slots| {
            slots.insert(id, None);
        });
        Some(Self(id, PhantomData))
    }

    fn take(&self) -> Option<i64> {
        TIMES.with_borrow_mut(|slots| slots.get_mut(&self.0)?.take())
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        let _ = TIMES.try_with(|slots| {
            let mut slots = slots.borrow_mut();
            slots.remove(&self.0);
            if slots.is_empty() {
                *slots = BTreeMap::new();
            }
        });
    }
}

unsafe extern "C" fn callback(time: i64, data: *mut c_void) {
    let _ = TIMES.try_with(|slots| {
        if let Ok(mut slots) = slots.try_borrow_mut() {
            if let Some(slot) = slots.get_mut(&(data as usize)) {
                *slot = Some(time);
            }
        }
    });
}

pub struct Looper {
    looper: NonNull<ALooper>,
    choreographer: NonNull<AChoreographer>,
    vsync: Ticket,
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
            vsync: Ticket::new()?,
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
        if !self.is_posted.replace(true) {
            unsafe {
                AChoreographer_postFrameCallback64(
                    self.choreographer.as_ptr(),
                    callback,
                    ptr::without_provenance_mut(self.vsync.0),
                );
            }
        }
    }

    pub fn wait(&self) -> io::Result<Option<i64>> {
        if let Some(time) = self.vsync.take() {
            self.is_posted.set(false);
            return Ok(Some(time));
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_one_ticket_preserves_the_other_and_each_time_is_consumed_once() {
        let first = Ticket::new().unwrap();
        let second = Ticket::new().unwrap();
        unsafe {
            callback(42, ptr::without_provenance_mut(second.0));
            callback(11, ptr::without_provenance_mut(first.0));
        }
        drop(first);
        assert_eq!(second.take(), Some(42));
        assert_eq!(second.take(), None);
        drop(second);
        TIMES.with_borrow(|slots| assert!(slots.is_empty()));
    }

    #[test]
    fn late_vsync_cannot_reach_a_new_display() {
        let old = Ticket::new().unwrap();
        let token = old.0;
        drop(old);
        let fresh = Ticket::new().unwrap();
        unsafe {
            callback(1, ptr::without_provenance_mut(token));
        }
        assert_eq!(fresh.take(), None);
        unsafe {
            callback(2, ptr::without_provenance_mut(fresh.0));
        }
        assert_eq!(fresh.take(), Some(2));
        let current = fresh.0;
        drop(fresh);
        TIMES.with_borrow(|slots| {
            assert!(!slots.contains_key(&token));
            assert!(!slots.contains_key(&current));
        });
    }
}

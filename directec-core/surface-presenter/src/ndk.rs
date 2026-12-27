// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_compositor::scene::Rect;
use directec_hardware_buffer::{AHardwareBuffer, HardwareBuffer};
use std::ffi::{c_char, c_int, c_void, CStr};
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd};
use std::ptr::{self, NonNull};

#[repr(C)]
pub struct ANativeWindow {
    _opaque: [u8; 0],
}

#[repr(C)]
struct ASurfaceControl {
    _opaque: [u8; 0],
}

#[repr(C)]
struct ASurfaceTransaction {
    _opaque: [u8; 0],
}

#[repr(C)]
struct ASurfaceTransactionStats {
    _opaque: [u8; 0],
}

#[repr(C)]
struct ARect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct SyncFileInfo {
    name: [c_char; 32],
    status: i32,
    flags: u32,
    fence_count: u32,
    padding: u32,
    fences: u64,
}

#[repr(C)]
struct SyncFenceInfo {
    object: [c_char; 32],
    driver: [c_char; 32],
    status: i32,
    flags: u32,
    timestamp: u64,
}

const TRANSPARENCY_TRANSLUCENT: i8 = 1;
const TRANSPARENCY_OPAQUE: i8 = 2;
const DATASPACE_SRGB: i32 = 142_671_872;
const DATASPACE_HDR10: i32 = 163_971_072;

type OnComplete = unsafe extern "C" fn(*mut c_void, *mut ASurfaceTransactionStats);

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut ANativeWindow;
    fn ANativeWindow_release(window: *mut ANativeWindow);

    fn ASurfaceControl_createFromWindow(
        parent: *mut ANativeWindow,
        name: *const c_char,
    ) -> *mut ASurfaceControl;
    fn ASurfaceControl_create(
        parent: *mut ASurfaceControl,
        name: *const c_char,
    ) -> *mut ASurfaceControl;
    fn ASurfaceControl_release(control: *mut ASurfaceControl);

    fn ASurfaceTransaction_create() -> *mut ASurfaceTransaction;
    fn ASurfaceTransaction_delete(transaction: *mut ASurfaceTransaction);
    fn ASurfaceTransaction_apply(transaction: *mut ASurfaceTransaction);
    fn ASurfaceTransaction_setOnComplete(
        transaction: *mut ASurfaceTransaction,
        context: *mut c_void,
        callback: OnComplete,
    );
    fn ASurfaceTransaction_reparent(
        transaction: *mut ASurfaceTransaction,
        control: *mut ASurfaceControl,
        parent: *mut ASurfaceControl,
    );
    fn ASurfaceTransaction_setVisibility(
        transaction: *mut ASurfaceTransaction,
        control: *mut ASurfaceControl,
        visibility: i8,
    );
    fn ASurfaceTransaction_setFrameRate(
        transaction: *mut ASurfaceTransaction,
        control: *mut ASurfaceControl,
        rate: f32,
        compatibility: i8,
    );
    fn ASurfaceTransaction_setZOrder(
        transaction: *mut ASurfaceTransaction,
        control: *mut ASurfaceControl,
        order: i32,
    );
    fn ASurfaceTransaction_setBuffer(
        transaction: *mut ASurfaceTransaction,
        control: *mut ASurfaceControl,
        buffer: *mut AHardwareBuffer,
        acquire: c_int,
    );
    fn ASurfaceTransaction_setBufferTransparency(
        transaction: *mut ASurfaceTransaction,
        control: *mut ASurfaceControl,
        transparency: i8,
    );
    fn ASurfaceTransaction_setBufferDataSpace(
        transaction: *mut ASurfaceTransaction,
        control: *mut ASurfaceControl,
        dataspace: i32,
    );
    fn ASurfaceTransaction_setColor(
        transaction: *mut ASurfaceTransaction,
        control: *mut ASurfaceControl,
        red: f32,
        green: f32,
        blue: f32,
        alpha: f32,
        dataspace: i32,
    );
    fn ASurfaceTransaction_setGeometry(
        transaction: *mut ASurfaceTransaction,
        control: *mut ASurfaceControl,
        source: *const ARect,
        destination: *const ARect,
        transform: i32,
    );
    fn ASurfaceTransaction_setCrop(
        transaction: *mut ASurfaceTransaction,
        control: *mut ASurfaceControl,
        crop: *const ARect,
    );
    fn ASurfaceTransaction_setDesiredPresentTime(transaction: *mut ASurfaceTransaction, time: i64);

    fn ASurfaceTransactionStats_getLatchTime(stats: *mut ASurfaceTransactionStats) -> i64;
    fn ASurfaceTransactionStats_getPresentFenceFd(stats: *mut ASurfaceTransactionStats) -> c_int;
    fn ASurfaceTransactionStats_getASurfaceControls(
        stats: *mut ASurfaceTransactionStats,
        controls: *mut *mut *mut ASurfaceControl,
        count: *mut usize,
    );
    fn ASurfaceTransactionStats_releaseASurfaceControls(controls: *mut *mut ASurfaceControl);
    fn ASurfaceTransactionStats_getPreviousReleaseFenceFd(
        stats: *mut ASurfaceTransactionStats,
        control: *mut ASurfaceControl,
    ) -> c_int;
}

#[link(name = "sync")]
extern "C" {
    fn sync_file_info(fd: i32) -> *mut SyncFileInfo;
    fn sync_file_info_free(info: *mut SyncFileInfo);
}

impl From<Rect> for ARect {
    fn from(rect: Rect) -> Self {
        Self {
            left: rect.x,
            top: rect.y,
            right: rect.x + rect.width,
            bottom: rect.y + rect.height,
        }
    }
}

fn owned(fd: c_int) -> Option<OwnedFd> {
    (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd) })
}

pub fn signal_time(fence: BorrowedFd<'_>) -> Option<u64> {
    const SIGNALLED: i32 = 1;
    let info = NonNull::new(unsafe { sync_file_info(fence.as_raw_fd()) })?;
    let header = unsafe { info.as_ref() };
    let fences = header.fences as usize as *const SyncFenceInfo;
    let time = if header.status == SIGNALLED && !fences.is_null() {
        let fences = unsafe { std::slice::from_raw_parts(fences, header.fence_count as usize) };
        fences.iter().map(|fence| fence.timestamp).max()
    } else {
        None
    };
    unsafe { sync_file_info_free(info.as_ptr()) };
    time
}

#[derive(Debug)]
pub struct Window(NonNull<ANativeWindow>);

unsafe impl Send for Window {}

impl Window {
    pub unsafe fn from_surface(env: *mut c_void, surface: *mut c_void) -> Option<Self> {
        NonNull::new(unsafe { ANativeWindow_fromSurface(env, surface) }).map(Self)
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe { ANativeWindow_release(self.0.as_ptr()) }
    }
}

#[derive(Debug)]
pub struct Control(NonNull<ASurfaceControl>);

unsafe impl Send for Control {}
unsafe impl Sync for Control {}

impl Control {
    pub fn in_window(window: &Window, name: &CStr) -> Option<Self> {
        let control = unsafe { ASurfaceControl_createFromWindow(window.0.as_ptr(), name.as_ptr()) };
        NonNull::new(control).map(Self)
    }

    pub fn in_control(parent: &Self, name: &CStr) -> Option<Self> {
        let control = unsafe { ASurfaceControl_create(parent.0.as_ptr(), name.as_ptr()) };
        NonNull::new(control).map(Self)
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        unsafe { ASurfaceControl_release(self.0.as_ptr()) }
    }
}

pub struct Stats {
    stats: *mut ASurfaceTransactionStats,
    controls: *mut *mut ASurfaceControl,
    count: usize,
}

impl Stats {
    unsafe fn new(stats: *mut ASurfaceTransactionStats) -> Self {
        let mut controls = ptr::null_mut();
        let mut count = 0;
        unsafe {
            ASurfaceTransactionStats_getASurfaceControls(stats, &mut controls, &mut count);
        }
        Self {
            stats,
            controls,
            count,
        }
    }

    pub fn latch_time(&self) -> u64 {
        let time = unsafe { ASurfaceTransactionStats_getLatchTime(self.stats) };
        u64::try_from(time).unwrap_or(0)
    }

    pub fn present_fence(&self) -> Option<OwnedFd> {
        owned(unsafe { ASurfaceTransactionStats_getPresentFenceFd(self.stats) })
    }

    pub fn release_fence(&self, control: &Control) -> Option<OwnedFd> {
        let is_listed = !self.controls.is_null()
            && unsafe { std::slice::from_raw_parts(self.controls, self.count) }
                .contains(&control.0.as_ptr());
        is_listed.then(|| unsafe {
            owned(ASurfaceTransactionStats_getPreviousReleaseFenceFd(
                self.stats,
                control.0.as_ptr(),
            ))
        })?
    }
}

impl Drop for Stats {
    fn drop(&mut self) {
        if !self.controls.is_null() {
            unsafe { ASurfaceTransactionStats_releaseASurfaceControls(self.controls) }
        }
    }
}

pub struct Transaction(NonNull<ASurfaceTransaction>);

impl Transaction {
    pub fn new() -> Self {
        let transaction = unsafe { ASurfaceTransaction_create() };
        Self(NonNull::new(transaction).expect("documented as never null"))
    }

    fn raw(&mut self) -> *mut ASurfaceTransaction {
        self.0.as_ptr()
    }

    pub fn reparent(&mut self, control: &Control, parent: Option<&Control>) {
        let parent = parent.map_or(ptr::null_mut(), |parent| parent.0.as_ptr());
        unsafe { ASurfaceTransaction_reparent(self.raw(), control.0.as_ptr(), parent) }
    }

    pub fn set_visible(&mut self, control: &Control, is_visible: bool) {
        unsafe {
            ASurfaceTransaction_setVisibility(self.raw(), control.0.as_ptr(), is_visible.into());
        }
    }

    pub fn frame_rate(&mut self, control: &Control, millihertz: u32) {
        let hz = millihertz as f32 / 1000.0;
        unsafe { ASurfaceTransaction_setFrameRate(self.raw(), control.0.as_ptr(), hz, 0) }
    }

    pub fn set_order(&mut self, control: &Control, order: i32) {
        unsafe { ASurfaceTransaction_setZOrder(self.raw(), control.0.as_ptr(), order) }
    }

    pub fn set_buffer(
        &mut self,
        control: &Control,
        buffer: &HardwareBuffer,
        acquire: Option<OwnedFd>,
        is_opaque: bool,
    ) {
        let transparency = if is_opaque {
            TRANSPARENCY_OPAQUE
        } else {
            TRANSPARENCY_TRANSLUCENT
        };
        let acquire = acquire.map_or(-1, IntoRawFd::into_raw_fd);
        unsafe {
            ASurfaceTransaction_setBuffer(self.raw(), control.0.as_ptr(), buffer.as_ptr(), acquire);
            ASurfaceTransaction_setBufferTransparency(self.raw(), control.0.as_ptr(), transparency);
        }
    }

    pub fn set_colours(&mut self, control: &Control, is_hdr10: bool) {
        let dataspace = if is_hdr10 {
            DATASPACE_HDR10
        } else {
            DATASPACE_SRGB
        };
        unsafe {
            ASurfaceTransaction_setBufferDataSpace(self.raw(), control.0.as_ptr(), dataspace);
        }
    }

    pub fn set_black(&mut self, control: &Control) {
        unsafe {
            ASurfaceTransaction_setColor(
                self.raw(),
                control.0.as_ptr(),
                0.0,
                0.0,
                0.0,
                1.0,
                DATASPACE_SRGB,
            );
        }
    }

    pub fn set_geometry(&mut self, control: &Control, source: Rect, target: Rect) {
        let (source, target) = (ARect::from(source), ARect::from(target));
        unsafe {
            ASurfaceTransaction_setGeometry(self.raw(), control.0.as_ptr(), &source, &target, 0);
        }
    }

    pub fn set_crop(&mut self, control: &Control, crop: Rect) {
        unsafe {
            ASurfaceTransaction_setCrop(self.raw(), control.0.as_ptr(), &ARect::from(crop));
        }
    }

    pub fn set_target_time(&mut self, time: u64) {
        let time = i64::try_from(time).unwrap_or(i64::MAX);
        unsafe { ASurfaceTransaction_setDesiredPresentTime(self.raw(), time) }
    }

    pub fn apply<F: FnOnce(&Stats) + Send + 'static>(mut self, report: Option<F>) {
        unsafe extern "C" fn completed<F: FnOnce(&Stats)>(
            context: *mut c_void,
            stats: *mut ASurfaceTransactionStats,
        ) {
            let report = unsafe { Box::from_raw(context.cast::<F>()) };
            report(&unsafe { Stats::new(stats) });
        }
        if let Some(report) = report {
            let context = Box::into_raw(Box::new(report)).cast();
            unsafe { ASurfaceTransaction_setOnComplete(self.raw(), context, completed::<F>) }
        }
        unsafe { ASurfaceTransaction_apply(self.raw()) }
    }
}

impl Drop for Transaction {
    fn drop(&mut self) {
        unsafe { ASurfaceTransaction_delete(self.raw()) }
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The part of the NDK used here. Declarations follow `surface_control.h`,
//! `hardware_buffer.h`, `native_window.h` and `sync.h`.

use directec_compositor::scene::Rect;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::io;
use std::mem::MaybeUninit;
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
struct AHardwareBuffer {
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
#[derive(Clone, Copy)]
struct Description {
    width: u32,
    height: u32,
    layers: u32,
    format: u32,
    usage: u64,
    stride: u32,
    reserved0: u32,
    reserved1: u64,
}

/// `struct sync_file_info` of `linux/sync_file.h`.
#[repr(C)]
struct SyncFileInfo {
    name: [c_char; 32],
    status: i32,
    flags: u32,
    fence_count: u32,
    padding: u32,
    /// Address of an array of `fence_count` [`SyncFenceInfo`].
    fences: u64,
}

/// `struct sync_fence_info` of `linux/sync_file.h`.
#[repr(C)]
struct SyncFenceInfo {
    object: [c_char; 32],
    driver: [c_char; 32],
    status: i32,
    flags: u32,
    timestamp: u64,
}

const FORMAT_R8G8B8A8: u32 = 1;
const USAGE_CPU_WRITE_OFTEN: u64 = 3 << 4;
const USAGE_GPU_SAMPLED_IMAGE: u64 = 1 << 8;
const USAGE_COMPOSER_OVERLAY: u64 = 1 << 11;
const TRANSPARENCY_TRANSLUCENT: i8 = 1;
const TRANSPARENCY_OPAQUE: i8 = 2;
const DATASPACE_SRGB: i32 = 142_671_872;

type OnComplete = unsafe extern "C" fn(*mut c_void, *mut ASurfaceTransactionStats);

#[link(name = "android")]
extern "C" {
    fn ANativeWindow_acquire(window: *mut ANativeWindow);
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

#[link(name = "nativewindow")]
extern "C" {
    fn AHardwareBuffer_allocate(
        description: *const Description,
        buffer: *mut *mut AHardwareBuffer,
    ) -> c_int;
    fn AHardwareBuffer_release(buffer: *mut AHardwareBuffer);
    fn AHardwareBuffer_describe(buffer: *const AHardwareBuffer, description: *mut Description);
    fn AHardwareBuffer_lock(
        buffer: *mut AHardwareBuffer,
        usage: u64,
        fence: i32,
        rect: *const ARect,
        address: *mut *mut c_void,
    ) -> c_int;
    fn AHardwareBuffer_unlock(buffer: *mut AHardwareBuffer, fence: *mut i32) -> c_int;
    fn AHardwareBuffer_recvHandleFromUnixSocket(
        socket: c_int,
        buffer: *mut *mut AHardwareBuffer,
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

/// Takes the ownership of a descriptor returned by the NDK, -1 meaning none.
fn owned(fd: c_int) -> Option<OwnedFd> {
    // SAFETY: the functions this is used with give their caller an open
    // descriptor to close, or a negative number.
    (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd) })
}

/// When a signalled fence was, in nanoseconds on `CLOCK_MONOTONIC`. `None` if
/// it is not signalled yet or failed.
pub fn signal_time(fence: BorrowedFd<'_>) -> Option<u64> {
    const SIGNALLED: i32 = 1;
    // SAFETY: the descriptor is open; the result is null or to be freed below.
    let info = NonNull::new(unsafe { sync_file_info(fence.as_raw_fd()) })?;
    // SAFETY: libsync returned an initialised structure.
    let header = unsafe { info.as_ref() };
    let fences = header.fences as usize as *const SyncFenceInfo;
    let time = if header.status == SIGNALLED && !fences.is_null() {
        // SAFETY: the kernel filled `fence_count` entries at this address, which
        // belongs to the same allocation as the header.
        let fences = unsafe { std::slice::from_raw_parts(fences, header.fence_count as usize) };
        fences.iter().map(|fence| fence.timestamp).max()
    } else {
        None
    };
    // SAFETY: allocated by `sync_file_info`, and no longer borrowed.
    unsafe { sync_file_info_free(info.as_ptr()) };
    time
}

/// A reference to the window of a `SurfaceView`.
#[derive(Debug)]
pub struct Window(NonNull<ANativeWindow>);

// SAFETY: `ANativeWindow` is reference counted and usable from any thread.
unsafe impl Send for Window {}

impl Window {
    /// Shares a window, usually given by `ANativeWindow_fromSurface`.
    ///
    /// # Safety
    /// `window` must be valid during the call.
    pub unsafe fn share(window: NonNull<ANativeWindow>) -> Self {
        // SAFETY: valid according to the caller.
        unsafe { ANativeWindow_acquire(window.as_ptr()) };
        Self(window)
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: `share` acquired this reference.
        unsafe { ANativeWindow_release(self.0.as_ptr()) }
    }
}

/// An image in graphics memory.
#[derive(Debug)]
pub struct HardwareBuffer(NonNull<AHardwareBuffer>);

// SAFETY: `AHardwareBuffer` is reference counted and usable from any thread.
unsafe impl Send for HardwareBuffer {}
// SAFETY: as above; the methods writing to it take `&self`, but the NDK allows
// concurrent locks.
unsafe impl Sync for HardwareBuffer {}

impl HardwareBuffer {
    /// An image the processor writes and the display reads.
    pub fn for_uploads(size: (i32, i32)) -> Option<Self> {
        let description = Description {
            width: u32::try_from(size.0).ok()?,
            height: u32::try_from(size.1).ok()?,
            layers: 1,
            format: FORMAT_R8G8B8A8,
            usage: USAGE_CPU_WRITE_OFTEN | USAGE_GPU_SAMPLED_IMAGE | USAGE_COMPOSER_OVERLAY,
            stride: 0,
            reserved0: 0,
            reserved1: 0,
        };
        let mut buffer = ptr::null_mut();
        // SAFETY: both pointers are valid for the call.
        let status = unsafe { AHardwareBuffer_allocate(&description, &mut buffer) };
        (status == 0).then(|| NonNull::new(buffer).map(Self))?
    }

    /// Receives an image shared by another process. The socket must not block.
    pub fn receive(socket: BorrowedFd<'_>) -> Option<Self> {
        let mut buffer = ptr::null_mut();
        // SAFETY: the descriptor is open and the pointer valid for the call. On
        // success, the caller owns a reference.
        let status =
            unsafe { AHardwareBuffer_recvHandleFromUnixSocket(socket.as_raw_fd(), &mut buffer) };
        (status == 0).then(|| NonNull::new(buffer).map(Self))?
    }

    fn describe(&self) -> Description {
        let mut description = MaybeUninit::uninit();
        // SAFETY: the buffer is alive, and the function fills the structure.
        unsafe {
            AHardwareBuffer_describe(self.0.as_ptr(), description.as_mut_ptr());
            description.assume_init()
        }
    }

    /// Whether SurfaceFlinger can show it as an image of this size.
    pub fn is_displayable(&self, size: (i32, i32)) -> bool {
        let description = self.describe();
        (
            i32::try_from(description.width),
            i32::try_from(description.height),
        ) == (Ok(size.0), Ok(size.1))
            && description.layers == 1
            && description.usage & USAGE_GPU_SAMPLED_IMAGE != 0
    }

    /// Lets `write` fill the pixels of an image made by [`Self::for_uploads`],
    /// given with the length of a line in bytes. Nothing may be reading it.
    pub fn write(&self, write: impl FnOnce(&mut [u8], usize)) -> io::Result<()> {
        let description = self.describe();
        let stride = description.stride as usize * 4;
        let mut address = ptr::null_mut();
        // SAFETY: the buffer is alive, was allocated with this usage, and the
        // pointers are valid for the call.
        let status = unsafe {
            AHardwareBuffer_lock(
                self.0.as_ptr(),
                USAGE_CPU_WRITE_OFTEN,
                -1,
                ptr::null(),
                &mut address,
            )
        };
        if status != 0 || address.is_null() {
            return Err(io::Error::from_raw_os_error(-status));
        }
        let length = stride * description.height as usize;
        // SAFETY: while locked, the buffer is mapped at `address`, `height`
        // lines of `stride` pixels of four bytes.
        write(
            unsafe { std::slice::from_raw_parts_mut(address.cast(), length) },
            stride,
        );
        // SAFETY: locked above; without a fence pointer, the call waits until
        // the pixels are visible to the display.
        match unsafe { AHardwareBuffer_unlock(self.0.as_ptr(), ptr::null_mut()) } {
            0 => Ok(()),
            status => Err(io::Error::from_raw_os_error(-status)),
        }
    }
}

impl Drop for HardwareBuffer {
    fn drop(&mut self) {
        // SAFETY: this type owns one reference.
        unsafe { AHardwareBuffer_release(self.0.as_ptr()) }
    }
}

/// A node of the tree displayed by SurfaceFlinger.
#[derive(Debug)]
pub struct Control(NonNull<ASurfaceControl>);

// SAFETY: `ASurfaceControl` is reference counted; it is only modified through
// transactions, from any thread.
unsafe impl Send for Control {}
// SAFETY: as above.
unsafe impl Sync for Control {}

impl Control {
    pub fn in_window(window: &Window, name: &CStr) -> Option<Self> {
        // SAFETY: both pointers are valid for the call.
        let control = unsafe { ASurfaceControl_createFromWindow(window.0.as_ptr(), name.as_ptr()) };
        NonNull::new(control).map(Self)
    }

    pub fn in_control(parent: &Self, name: &CStr) -> Option<Self> {
        // SAFETY: both pointers are valid for the call.
        let control = unsafe { ASurfaceControl_create(parent.0.as_ptr(), name.as_ptr()) };
        NonNull::new(control).map(Self)
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        // SAFETY: this type owns one reference.
        unsafe { ASurfaceControl_release(self.0.as_ptr()) }
    }
}

/// Results of a transaction, valid during its callback.
pub struct Stats {
    stats: *mut ASurfaceTransactionStats,
    controls: *mut *mut ASurfaceControl,
    count: usize,
}

impl Stats {
    /// # Safety
    /// `stats` must be the argument of the callback being executed.
    unsafe fn new(stats: *mut ASurfaceTransactionStats) -> Self {
        let mut controls = ptr::null_mut();
        let mut count = 0;
        // SAFETY: valid according to the caller, like both local pointers.
        unsafe {
            ASurfaceTransactionStats_getASurfaceControls(stats, &mut controls, &mut count);
        }
        Self {
            stats,
            controls,
            count,
        }
    }

    /// When the picture was taken over by SurfaceFlinger, in nanoseconds.
    pub fn latch_time(&self) -> u64 {
        // SAFETY: `stats` is valid as long as `self`.
        let time = unsafe { ASurfaceTransactionStats_getLatchTime(self.stats) };
        u64::try_from(time).unwrap_or(0)
    }

    pub fn present_fence(&self) -> Option<OwnedFd> {
        // SAFETY: `stats` is valid as long as `self`.
        owned(unsafe { ASurfaceTransactionStats_getPresentFenceFd(self.stats) })
    }

    /// Fence of the image `control` displayed before the transaction.
    pub fn release_fence(&self, control: &Control) -> Option<OwnedFd> {
        // Android aborts the process when asked about a control missing from the
        // statistics.
        let is_listed = !self.controls.is_null()
            // SAFETY: the NDK returned `count` pointers at this address.
            && unsafe { std::slice::from_raw_parts(self.controls, self.count) }
                .contains(&control.0.as_ptr());
        // SAFETY: `stats` is valid as long as `self` and knows this control.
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
            // SAFETY: allocated by `getASurfaceControls`, released once.
            unsafe { ASurfaceTransactionStats_releaseASurfaceControls(self.controls) }
        }
    }
}

/// Changes applied together.
pub struct Transaction(NonNull<ASurfaceTransaction>);

impl Transaction {
    pub fn new() -> Self {
        // SAFETY: no precondition.
        let transaction = unsafe { ASurfaceTransaction_create() };
        Self(NonNull::new(transaction).expect("documented as never null"))
    }

    fn raw(&mut self) -> *mut ASurfaceTransaction {
        self.0.as_ptr()
    }

    /// Without a parent, `control` and its children leave the screen.
    pub fn reparent(&mut self, control: &Control, parent: Option<&Control>) {
        let parent = parent.map_or(ptr::null_mut(), |parent| parent.0.as_ptr());
        // SAFETY: all objects are alive, and the parent may be null.
        unsafe { ASurfaceTransaction_reparent(self.raw(), control.0.as_ptr(), parent) }
    }

    pub fn set_visible(&mut self, control: &Control, is_visible: bool) {
        // SAFETY: all objects are alive.
        unsafe {
            ASurfaceTransaction_setVisibility(self.raw(), control.0.as_ptr(), is_visible.into());
        }
    }

    pub fn set_order(&mut self, control: &Control, order: i32) {
        // SAFETY: all objects are alive.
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
        // SAFETY: all objects are alive, and Android closes the fence.
        unsafe {
            ASurfaceTransaction_setBuffer(
                self.raw(),
                control.0.as_ptr(),
                buffer.0.as_ptr(),
                acquire,
            );
            ASurfaceTransaction_setBufferTransparency(self.raw(), control.0.as_ptr(), transparency);
        }
    }

    /// Fills the background of `control` with black.
    pub fn set_black(&mut self, control: &Control) {
        // SAFETY: all objects are alive.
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

    /// Draws the `source` part of the image over `target`. Neither may be empty.
    pub fn set_geometry(&mut self, control: &Control, source: Rect, target: Rect) {
        let (source, target) = (ARect::from(source), ARect::from(target));
        // SAFETY: all objects are alive and the references valid for the call.
        unsafe {
            ASurfaceTransaction_setGeometry(self.raw(), control.0.as_ptr(), &source, &target, 0);
        }
    }

    /// Clips `control` and its children.
    pub fn set_crop(&mut self, control: &Control, crop: Rect) {
        // SAFETY: all objects are alive and the reference valid for the call.
        unsafe {
            ASurfaceTransaction_setCrop(self.raw(), control.0.as_ptr(), &ARect::from(crop));
        }
    }

    /// Does not show the result before `time`, on `CLOCK_MONOTONIC`.
    pub fn set_target_time(&mut self, time: u64) {
        let time = i64::try_from(time).unwrap_or(i64::MAX);
        // SAFETY: the transaction is alive.
        unsafe { ASurfaceTransaction_setDesiredPresentTime(self.raw(), time) }
    }

    /// Applies the changes. `report` runs once, on another thread, when their
    /// result is displayed.
    pub fn apply<F: FnOnce(&Stats) + Send + 'static>(mut self, report: Option<F>) {
        /// # Safety
        /// `context` comes from `Box::<F>::into_raw` and is used only once.
        unsafe extern "C" fn completed<F: FnOnce(&Stats)>(
            context: *mut c_void,
            stats: *mut ASurfaceTransactionStats,
        ) {
            // SAFETY: Android calls back once per applied transaction, with the
            // context registered below.
            let report = unsafe { Box::from_raw(context.cast::<F>()) };
            // SAFETY: argument of the callback being executed.
            report(&unsafe { Stats::new(stats) });
        }
        if let Some(report) = report {
            let context = Box::into_raw(Box::new(report)).cast();
            // SAFETY: the transaction is alive, and the context is `Send` and
            // lives until the callback.
            unsafe { ASurfaceTransaction_setOnComplete(self.raw(), context, completed::<F>) }
        }
        // SAFETY: the transaction is alive; it is deleted when dropped.
        unsafe { ASurfaceTransaction_apply(self.raw()) }
    }
}

impl Drop for Transaction {
    fn drop(&mut self) {
        // SAFETY: created by `new`, deleted once.
        unsafe { ASurfaceTransaction_delete(self.raw()) }
    }
}

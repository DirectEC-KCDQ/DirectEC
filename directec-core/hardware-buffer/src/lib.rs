// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Images shared between processes. Declarations follow `hardware_buffer.h`.
#![cfg(target_os = "android")]

use std::ffi::{c_int, c_void};
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::ptr::{self, NonNull};

#[repr(C)]
pub struct AHardwareBuffer {
    _opaque: [u8; 0],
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

pub const FORMAT_R8G8B8A8: u32 = 1;
pub const FORMAT_R16G16B16A16_FLOAT: u32 = 0x16;
pub const FORMAT_R10G10B10A2: u32 = 0x2b;

/// SurfaceFlinger mixes the images that the display cannot show alone, and stops Android
/// itself when it cannot read one. This was seen with blue first (5), which can be
/// allocated and shown until something covers it.
const DISPLAYABLE: [u32; 3] = [
    FORMAT_R8G8B8A8,
    FORMAT_R16G16B16A16_FLOAT,
    FORMAT_R10G10B10A2,
];

pub const USAGE_CPU_READ_OFTEN: u64 = 3;
pub const USAGE_CPU_WRITE_OFTEN: u64 = 3 << 4;
const USAGE_GPU_SAMPLED_IMAGE: u64 = 1 << 8;
pub const USAGE_GPU_COLOR_OUTPUT: u64 = 1 << 9;
const USAGE_COMPOSER_OVERLAY: u64 = 1 << 11;
/// Read by SurfaceFlinger, or by the display itself.
pub const USAGE_DISPLAY: u64 = USAGE_GPU_SAMPLED_IMAGE | USAGE_COMPOSER_OVERLAY;

#[link(name = "nativewindow")]
extern "C" {
    fn AHardwareBuffer_allocate(
        description: *const Description,
        buffer: *mut *mut AHardwareBuffer,
    ) -> c_int;
    fn AHardwareBuffer_isSupported(description: *const Description) -> c_int;
    fn AHardwareBuffer_release(buffer: *mut AHardwareBuffer);
    fn AHardwareBuffer_describe(buffer: *const AHardwareBuffer, description: *mut Description);
    fn AHardwareBuffer_lock(
        buffer: *mut AHardwareBuffer,
        usage: u64,
        fence: i32,
        rect: *const c_void,
        address: *mut *mut c_void,
    ) -> c_int;
    fn AHardwareBuffer_unlock(buffer: *mut AHardwareBuffer, fence: *mut i32) -> c_int;
    fn AHardwareBuffer_sendHandleToUnixSocket(
        buffer: *const AHardwareBuffer,
        socket: c_int,
    ) -> c_int;
    fn AHardwareBuffer_recvHandleFromUnixSocket(
        socket: c_int,
        buffer: *mut *mut AHardwareBuffer,
    ) -> c_int;
}

/// Android returns negated error numbers.
fn check(status: c_int) -> io::Result<()> {
    match status {
        0 => Ok(()),
        status => Err(io::Error::from_raw_os_error(status.saturating_neg())),
    }
}

fn description(size: (i32, i32), format: u32, usage: u64) -> Option<Description> {
    Some(Description {
        width: u32::try_from(size.0).ok()?,
        height: u32::try_from(size.1).ok()?,
        layers: 1,
        format,
        usage,
        stride: 0,
        reserved0: 0,
        reserved1: 0,
    })
}

/// Whether images of this kind can be allocated.
pub fn is_supported(size: (i32, i32), format: u32, usage: u64) -> bool {
    description(size, format, usage)
        // SAFETY: the reference is valid for the call.
        .is_some_and(|description| unsafe { AHardwareBuffer_isSupported(&description) } != 0)
}

/// An image in graphics memory.
#[derive(Debug)]
pub struct HardwareBuffer(NonNull<AHardwareBuffer>);

// SAFETY: `AHardwareBuffer` is reference counted and usable from any thread.
unsafe impl Send for HardwareBuffer {}
// SAFETY: as above; `write` takes `&self`, but the NDK allows concurrent locks.
unsafe impl Sync for HardwareBuffer {}

impl HardwareBuffer {
    pub fn allocate(size: (i32, i32), format: u32, usage: u64) -> Option<Self> {
        let description = description(size, format, usage)?;
        let mut buffer = ptr::null_mut();
        // SAFETY: both pointers are valid for the call. On success, the caller
        // owns a reference.
        check(unsafe { AHardwareBuffer_allocate(&description, &mut buffer) }).ok()?;
        NonNull::new(buffer).map(Self)
    }

    /// Sends the image to the process holding the other end of `socket`.
    pub fn send(&self, socket: BorrowedFd<'_>) -> io::Result<()> {
        // SAFETY: the buffer is alive and the descriptor open.
        check(unsafe {
            AHardwareBuffer_sendHandleToUnixSocket(self.0.as_ptr(), socket.as_raw_fd())
        })
    }

    /// Receives an image shared by another process. If nothing was sent, this
    /// waits unless the socket is non-blocking.
    pub fn receive(socket: BorrowedFd<'_>) -> io::Result<Self> {
        let mut buffer = ptr::null_mut();
        // SAFETY: the descriptor is open and the pointer valid for the call. On
        // success, the caller owns a reference.
        check(unsafe {
            AHardwareBuffer_recvHandleFromUnixSocket(socket.as_raw_fd(), &mut buffer)
        })?;
        NonNull::new(buffer)
            .map(Self)
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    pub fn as_ptr(&self) -> *mut AHardwareBuffer {
        self.0.as_ptr()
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
        let actual = self.describe();
        description(size, actual.format, actual.usage)
            .is_some_and(|wanted| (wanted.width, wanted.height) == (actual.width, actual.height))
            && DISPLAYABLE.contains(&actual.format)
            && actual.layers == 1
            && actual.usage & USAGE_GPU_SAMPLED_IMAGE != 0
    }

    /// Lets `write` fill the pixels, given with the length of a line in bytes.
    /// Only for images of four bytes per pixel allocated with
    /// [`USAGE_CPU_WRITE_OFTEN`]. Nothing may be reading the image.
    pub fn write(&self, write: impl FnOnce(&mut [u8], usize)) -> io::Result<()> {
        let format = self.describe().format;
        if format != FORMAT_R8G8B8A8 {
            return Err(io::ErrorKind::Unsupported.into());
        }
        self.lock(USAGE_CPU_WRITE_OFTEN, |address, length, stride| {
            // SAFETY: see `lock`; nothing else uses the pixels.
            write(
                unsafe { std::slice::from_raw_parts_mut(address, length) },
                stride,
            );
        })
    }

    /// Gives the pixels to `read`, with the length of a line in bytes and the
    /// format. Only for images allocated with [`USAGE_CPU_READ_OFTEN`]. Nothing may
    /// be writing the image.
    pub fn read(&self, read: impl FnOnce(&[u8], usize, u32)) -> io::Result<()> {
        let format = self.describe().format;
        self.lock(USAGE_CPU_READ_OFTEN, |address, length, stride| {
            // SAFETY: see `lock`; nothing writes the pixels.
            read(
                unsafe { std::slice::from_raw_parts(address, length) },
                stride,
                format,
            );
        })
    }

    /// Calls `access` with the address of the pixels, valid until it returns, their
    /// number of bytes and that of a line.
    fn lock(&self, usage: u64, access: impl FnOnce(*mut u8, usize, usize)) -> io::Result<()> {
        let description = self.describe();
        let pixel = match description.format {
            FORMAT_R16G16B16A16_FLOAT => 8,
            _ => 4,
        };
        let stride = description.stride as usize * pixel;
        let mut address = ptr::null_mut();
        // SAFETY: the buffer is alive and the pointers valid for the call; Android
        // refuses the lock if the image was allocated without this usage.
        check(unsafe {
            AHardwareBuffer_lock(self.0.as_ptr(), usage, -1, ptr::null(), &mut address)
        })?;
        if !address.is_null() {
            access(address.cast(), stride * description.height as usize, stride);
        }
        // SAFETY: locked above; without a fence pointer, the call waits until the
        // pixels are visible to the display.
        check(unsafe { AHardwareBuffer_unlock(self.0.as_ptr(), ptr::null_mut()) })
    }
}

impl Drop for HardwareBuffer {
    fn drop(&mut self) {
        // SAFETY: this type owns one reference.
        unsafe { AHardwareBuffer_release(self.0.as_ptr()) }
    }
}

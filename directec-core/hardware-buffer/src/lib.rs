// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(any(target_os = "android", directec_guest))]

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
pub const USAGE_DISPLAY: u64 = USAGE_GPU_SAMPLED_IMAGE | USAGE_COMPOSER_OVERLAY;

macro_rules! native {
    ($(fn $name:ident($($argument:ident: $type:ty),* $(,)?) $(-> $result:ty)?;)*) => {
        #[cfg(target_os = "android")]
        #[link(name = "nativewindow")]
        extern "C" {
            $(fn $name($($argument: $type),*) $(-> $result)?;)*
        }

        $(
            #[cfg(not(target_os = "android"))]
            #[allow(non_snake_case)]
            unsafe fn $name($($argument: $type),*) $(-> $result)? {
                static FOUND: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
                let found = *FOUND.get_or_init(|| guest::find(concat!(stringify!($name), "\0")));
                let function = unsafe {
                    std::mem::transmute::<
                        usize,
                        unsafe extern "C" fn($($type),*) $(-> $result)?,
                    >(found)
                };
                unsafe { function($($argument),*) }
            }
        )*
    };
}

#[cfg(not(target_os = "android"))]
mod guest {
    use directec_passage::{reach, Library};
    use std::ffi::CStr;
    use std::sync::OnceLock;

    pub fn find(name: &'static str) -> usize {
        static LIBRARY: OnceLock<Library> = OnceLock::new();
        let library = LIBRARY.get_or_init(|| {
            Library::open(c"libnativewindow.so").expect("Android has this library")
        });
        let name = CStr::from_bytes_with_nul(name.as_bytes()).expect("ends with a zero");
        let address = library.symbol(name);
        assert!(!address.is_null(), "Android has {name:?}");
        unsafe { reach(address) as usize }
    }
}

native! {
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

pub fn is_supported(size: (i32, i32), format: u32, usage: u64) -> bool {
    description(size, format, usage)
        .is_some_and(|description| unsafe { AHardwareBuffer_isSupported(&description) } != 0)
}

#[derive(Debug)]
pub struct HardwareBuffer(NonNull<AHardwareBuffer>);

unsafe impl Send for HardwareBuffer {}
unsafe impl Sync for HardwareBuffer {}

impl HardwareBuffer {
    pub fn allocate(size: (i32, i32), format: u32, usage: u64) -> Option<Self> {
        let description = description(size, format, usage)?;
        let mut buffer = ptr::null_mut();
        check(unsafe { AHardwareBuffer_allocate(&description, &mut buffer) }).ok()?;
        NonNull::new(buffer).map(Self)
    }

    pub fn send(&self, socket: BorrowedFd<'_>) -> io::Result<()> {
        check(unsafe {
            AHardwareBuffer_sendHandleToUnixSocket(self.0.as_ptr(), socket.as_raw_fd())
        })
    }

    pub fn receive(socket: BorrowedFd<'_>) -> io::Result<Self> {
        let mut buffer = ptr::null_mut();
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
        unsafe {
            AHardwareBuffer_describe(self.0.as_ptr(), description.as_mut_ptr());
            description.assume_init()
        }
    }

    pub fn is_displayable(&self, size: (i32, i32)) -> bool {
        let actual = self.describe();
        description(size, actual.format, actual.usage)
            .is_some_and(|wanted| (wanted.width, wanted.height) == (actual.width, actual.height))
            && DISPLAYABLE.contains(&actual.format)
            && actual.layers == 1
            && actual.usage & USAGE_GPU_SAMPLED_IMAGE != 0
    }

    pub fn write(&self, write: impl FnOnce(&mut [u8], usize)) -> io::Result<()> {
        let format = self.describe().format;
        if format != FORMAT_R8G8B8A8 {
            return Err(io::ErrorKind::Unsupported.into());
        }
        self.lock(USAGE_CPU_WRITE_OFTEN, |address, length, stride| {
            write(
                unsafe { std::slice::from_raw_parts_mut(address, length) },
                stride,
            );
        })
    }

    pub fn read(&self, read: impl FnOnce(&[u8], usize, u32)) -> io::Result<()> {
        let format = self.describe().format;
        self.lock(USAGE_CPU_READ_OFTEN, |address, length, stride| {
            read(
                unsafe { std::slice::from_raw_parts(address, length) },
                stride,
                format,
            );
        })
    }

    fn lock(&self, usage: u64, access: impl FnOnce(*mut u8, usize, usize)) -> io::Result<()> {
        let description = self.describe();
        let pixel = match description.format {
            FORMAT_R16G16B16A16_FLOAT => 8,
            _ => 4,
        };
        let stride = description.stride as usize * pixel;
        let mut address = ptr::null_mut();
        check(unsafe {
            AHardwareBuffer_lock(self.0.as_ptr(), usage, -1, ptr::null(), &mut address)
        })?;
        if !address.is_null() {
            access(address.cast(), stride * description.height as usize, stride);
        }
        check(unsafe { AHardwareBuffer_unlock(self.0.as_ptr(), ptr::null_mut()) })
    }
}

impl Drop for HardwareBuffer {
    fn drop(&mut self) {
        unsafe { AHardwareBuffer_release(self.0.as_ptr()) }
    }
}

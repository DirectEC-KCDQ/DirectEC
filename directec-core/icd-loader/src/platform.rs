// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Memory shared with the compositor, and threads added to the game.

use ash::vk;
use std::io;
use std::os::fd::BorrowedFd;

#[cfg(target_os = "android")]
mod imp {
    use super::{io, vk, BorrowedFd};
    use directec_hardware_buffer as ahb;

    fn format(format: vk::Format) -> Option<u32> {
        Some(match format {
            vk::Format::R8G8B8A8_UNORM | vk::Format::R8G8B8A8_SRGB => ahb::FORMAT_R8G8B8A8,
            vk::Format::B8G8R8A8_UNORM | vk::Format::B8G8R8A8_SRGB => ahb::FORMAT_B8G8R8A8,
            vk::Format::A2B10G10R10_UNORM_PACK32 => ahb::FORMAT_R10G10B10A2,
            vk::Format::R16G16B16A16_SFLOAT => ahb::FORMAT_R16G16B16A16_FLOAT,
            _ => return None,
        })
    }

    const USAGE: u64 = ahb::USAGE_DISPLAY | ahb::USAGE_GPU_COLOR_OUTPUT;

    pub struct Buffer(ahb::HardwareBuffer);

    impl Buffer {
        pub fn is_supported(wanted: vk::Format) -> bool {
            format(wanted).is_some_and(|format| ahb::is_supported((64, 64), format, USAGE))
        }

        /// `usage` holds the flags asked by the driver.
        pub fn allocate(size: (i32, i32), wanted: vk::Format, usage: u64) -> Option<Self> {
            ahb::HardwareBuffer::allocate(size, format(wanted)?, USAGE | usage).map(Self)
        }

        pub fn send(&self, socket: BorrowedFd<'_>) -> io::Result<()> {
            self.0.send(socket)
        }

        pub fn as_ptr(&self) -> *mut vk::AHardwareBuffer {
            self.0.as_ptr().cast()
        }
    }
}

/// Stands for graphics memory in the tests: each buffer is one numbered byte.
#[cfg(not(target_os = "android"))]
mod imp {
    use super::{io, vk, BorrowedFd};
    use std::sync::atomic::{AtomicU8, Ordering};

    static NEXT: AtomicU8 = AtomicU8::new(1);

    pub struct Buffer(u8);

    impl Buffer {
        pub fn is_supported(format: vk::Format) -> bool {
            format != vk::Format::B8G8R8A8_UNORM && format != vk::Format::B8G8R8A8_SRGB
        }

        pub fn allocate(_: (i32, i32), format: vk::Format, _: u64) -> Option<Self> {
            Self::is_supported(format).then(|| Self(NEXT.fetch_add(1, Ordering::Relaxed)))
        }

        pub fn send(&self, socket: BorrowedFd<'_>) -> io::Result<()> {
            rustix::io::write(socket, &[self.0])?;
            Ok(())
        }

        pub fn as_ptr(&self) -> *mut vk::AHardwareBuffer {
            usize::from(self.0) as *mut vk::AHardwareBuffer
        }
    }
}

pub use imp::Buffer;

/// Signals are for the threads of Wine, which has handlers that only work there.
pub fn block_signals() {
    // SAFETY: the set is initialised by `sigfillset` before being used, and only
    // the mask of this thread changes.
    unsafe {
        let mut signals = std::mem::MaybeUninit::uninit();
        libc::sigfillset(signals.as_mut_ptr());
        libc::pthread_sigmask(libc::SIG_SETMASK, signals.as_ptr(), std::ptr::null_mut());
    }
}

/// Lets the game go first.
pub fn lower_priority() {
    // SAFETY: only concerns this thread.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10) };
}

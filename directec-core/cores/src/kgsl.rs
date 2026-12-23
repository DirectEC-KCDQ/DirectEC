// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Asks the kernel for the highest frequency of an Adreno, whatever Vulkan driver the game
//! uses. `VK_QCOM_queue_perf_hint` does the same, but only exists in Qualcomm's.
//!
//! Follows the public interface of the kernel, `msm_kgsl.h`, as the Pico Engine of GHLP Cores
//! validated it on a phone. A context of our own carries the wish: that of the game is never
//! touched, and everything ends with this process.

use crate::pico::Gpu;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;

const DEVICE: &str = "/dev/kgsl-3d0";

/// `struct kgsl_device_getproperty`.
#[repr(C)]
struct Property {
    kind: u32,
    value: *mut libc::c_void,
    size: usize,
}

/// `struct kgsl_device_constraint`.
#[repr(C)]
struct Constraint {
    kind: u32,
    context: u32,
    data: *const u32,
    size: usize,
}

/// `struct kgsl_drawctxt_create`.
#[repr(C)]
struct Create {
    flags: u32,
    context: u32,
}

/// `struct kgsl_drawctxt_destroy`.
#[repr(C)]
struct Destroy {
    context: u32,
}

/// `struct kgsl_gpu_command`. Without commands nor memory, only its flags matter.
#[repr(C)]
#[derive(Default)]
struct Command {
    flags: u64,
    commands: u64,
    command_size: u32,
    command_count: u32,
    objects: u64,
    object_size: u32,
    object_count: u32,
    syncs: u64,
    sync_size: u32,
    sync_count: u32,
    context: u32,
    timestamp: u32,
}

const fn request(direction: u32, number: u32, size: usize) -> u32 {
    direction << 30 | (size as u32) << 16 | 0x09 << 8 | number
}

const WRITE: u32 = 1;
const READ_WRITE: u32 = 3;
const SET_PROPERTY: u32 = request(WRITE, 0x32, size_of::<Property>());
const CREATE_CONTEXT: u32 = request(READ_WRITE, 0x13, size_of::<Create>());
const DESTROY_CONTEXT: u32 = request(WRITE, 0x14, size_of::<Destroy>());
const GPU_COMMAND: u32 = request(READ_WRITE, 0x4a, size_of::<Command>());

const PROPERTY_CONSTRAINT: u32 = 0x12;
const CONSTRAINT_NONE: u32 = 0;
const CONSTRAINT_LEVEL: u32 = 1;
const LEVEL_MAX: u32 = 1;

/// Those of a Vulkan context: timestamps given by the user (0x80), a constraint (0x800)...
const CONTEXT_FLAGS: u32 = 0x4050_88d2;
/// A command that draws nothing, and starts the time of the constraint again.
const MARKER: u64 = 0x2;
const RENEW_CONSTRAINT: u64 = 0x800;

/// Refusals in a row after which the kernel is left alone.
const MOST_REFUSALS: u32 = 5;

struct Context {
    device: File,
    number: u32,
    is_constrained: bool,
    timestamp: u32,
}

impl Context {
    fn open() -> io::Result<Self> {
        let device = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(DEVICE)?;
        let mut create = Create {
            flags: CONTEXT_FLAGS,
            context: 0,
        };
        call(&device, CREATE_CONTEXT, &mut create)?;
        if create.context == 0 {
            // It would be that of everybody.
            return Err(io::Error::other("no context of our own"));
        }
        Ok(Self {
            device,
            number: create.context,
            is_constrained: false,
            timestamp: 0,
        })
    }

    fn constrain(&mut self, is_wanted: bool) -> io::Result<()> {
        let level = LEVEL_MAX;
        let mut constraint = Constraint {
            kind: CONSTRAINT_NONE,
            context: self.number,
            data: std::ptr::null(),
            size: 0,
        };
        if is_wanted {
            constraint.kind = CONSTRAINT_LEVEL;
            constraint.data = &level;
            constraint.size = size_of_val(&level);
        }
        let mut property = Property {
            kind: PROPERTY_CONSTRAINT,
            value: std::ptr::from_mut(&mut constraint).cast(),
            size: size_of::<Constraint>(),
        };
        call(&self.device, SET_PROPERTY, &mut property)?;
        self.is_constrained = is_wanted;
        Ok(())
    }

    /// The kernel forgets a constraint after some eighty milliseconds.
    fn renew(&mut self) -> io::Result<()> {
        self.timestamp = self.timestamp.wrapping_add(1);
        let mut command = Command {
            flags: MARKER | RENEW_CONSTRAINT,
            context: self.number,
            timestamp: self.timestamp,
            ..Default::default()
        };
        match call(&self.device, GPU_COMMAND, &mut command) {
            // An earlier fault of the context, told once.
            Err(error) if error.raw_os_error() == Some(libc::EPROTO) => Ok(()),
            result => result,
        }
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        if self.is_constrained {
            let _ = self.constrain(false);
        }
        let mut destroy = Destroy {
            context: self.number,
        };
        let _ = call(&self.device, DESTROY_CONTEXT, &mut destroy);
    }
}

fn call<T>(device: &File, request: u32, argument: &mut T) -> io::Result<()> {
    // SAFETY: `request` holds the size of `T`, the structure that the kernel expects. What it
    // points to outlives the call.
    let result = unsafe {
        libc::ioctl(
            device.as_raw_fd(),
            request as _,
            std::ptr::from_mut(argument),
        )
    };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// The graphics processor of a phone with an Adreno.
#[derive(Default)]
pub struct Adreno {
    context: Option<Context>,
    /// In a row.
    refusals: u32,
    was_held: bool,
}

impl Adreno {
    /// `None` on the other phones.
    pub fn find() -> Option<Self> {
        std::path::Path::new(DEVICE).exists().then(Self::default)
    }

    fn try_hold(&mut self) -> io::Result<()> {
        let context = match &mut self.context {
            Some(context) => context,
            None => self.context.insert(Context::open()?),
        };
        if !context.is_constrained {
            context.constrain(true)?;
        }
        context.renew()
    }
}

impl Gpu for Adreno {
    fn hold(&mut self) -> bool {
        let Err(error) = self.try_hold() else {
            self.refusals = 0;
            if !std::mem::replace(&mut self.was_held, true) {
                eprintln!(
                    "directec-cores: the graphics processor is held at its highest frequency"
                );
            }
            return true;
        };
        self.refusals += 1;
        let is_final = self.refusals >= MOST_REFUSALS;
        if is_final {
            eprintln!("directec-cores: the graphics processor keeps its own pace: {error}");
            self.context = None;
        }
        !is_final
    }

    fn release(&mut self) {
        self.context = None;
    }
}

#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use super::*;

    #[test]
    fn a_kernel_that_keeps_refusing_is_left_alone() {
        if Adreno::find().is_some() {
            return;
        }
        let mut gpu = Adreno::default();
        let held = (0..MOST_REFUSALS).map(|_| gpu.hold());
        assert_eq!(held.collect::<Vec<_>>(), [true, true, true, true, false]);
    }

    /// Sizes and numbers of `msm_kgsl.h` on 64 bits.
    #[test]
    fn requests_are_those_of_the_kernel() {
        assert_eq!(SET_PROPERTY, 0x4018_0932);
        assert_eq!(CREATE_CONTEXT, 0xc008_0913);
        assert_eq!(DESTROY_CONTEXT, 0x4004_0914);
        assert_eq!(GPU_COMMAND, 0xc040_094a);
        assert_eq!(size_of::<Constraint>(), 24);
    }
}

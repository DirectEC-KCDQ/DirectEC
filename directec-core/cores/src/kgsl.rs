// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::pico::Gpu;
use directec_flux::tell;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;

const DEVICE: &str = "/dev/kgsl-3d0";

#[repr(C)]
struct Property {
    kind: u32,
    value: *mut libc::c_void,
    size: usize,
}

#[repr(C)]
struct Constraint {
    kind: u32,
    context: u32,
    data: *const u32,
    size: usize,
}

#[repr(C)]
struct Create {
    flags: u32,
    context: u32,
}

#[repr(C)]
struct Destroy {
    context: u32,
}

#[repr(C)]
#[derive(Default)]
struct Allocate {
    size: u64,
    flags: u64,
    address_size: u64,
    mapped_size: u64,
    number: u32,
    metadata_size: u32,
    metadata: u64,
}

#[repr(C)]
#[derive(Default)]
struct Describe {
    address: u64,
    flags: u64,
    size: u64,
    address_size: u64,
    mapped_at: u64,
    number: u32,
}

#[repr(C)]
#[derive(Default)]
struct Free {
    flags: u64,
    private: u64,
    number: u32,
    kind: u32,
    length: u32,
}

#[repr(C)]
struct End {
    context: u32,
    timestamp: u32,
}

#[repr(C)]
#[derive(Default)]
struct Commands {
    offset: u64,
    address: u64,
    size: u64,
    flags: u32,
    number: u32,
}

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
const ALLOCATE: u32 = request(READ_WRITE, 0x45, size_of::<Allocate>());
const FREE: u32 = request(WRITE, 0x46, size_of::<Free>());
const DESCRIBE: u32 = request(READ_WRITE, 0x47, size_of::<Describe>());
const GPU_COMMAND: u32 = request(READ_WRITE, 0x4a, size_of::<Command>());

const PROPERTY_CONSTRAINT: u32 = 0x12;
const CONSTRAINT_NONE: u32 = 0;
const CONSTRAINT_LEVEL: u32 = 1;
const LEVEL_MAX: u32 = 1;

const CONTEXT_FLAGS: u32 = 0x4050_88d2;
const MARKER: u64 = 0x2;
const HAS_COMMANDS: u64 = 0x4;
const RENEW_CONSTRAINT: u64 = 0x800;
const FREE_ON_EVENT: u64 = 0x1;
const EVENT_TIMESTAMP: u32 = 1;
const LIST_OF_COMMANDS: u32 = 0x1;
const NOTHING: [u32; 2] = [0x7010_0001, 0];

const MOST_REFUSALS: u32 = 5;

struct Context {
    device: File,
    number: u32,
    is_constrained: bool,
    timestamp: u32,
    accepted: u32,
    nothing: Option<Commands>,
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
            return Err(io::Error::other("no context of our own"));
        }
        let nothing = nothing(&device).ok();
        Ok(Self {
            device,
            number: create.context,
            is_constrained: false,
            timestamp: 0,
            accepted: 0,
            nothing,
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

    fn renew(&mut self) -> io::Result<()> {
        self.timestamp = self.timestamp.wrapping_add(1);
        let mut command = Command {
            flags: MARKER | RENEW_CONSTRAINT,
            context: self.number,
            timestamp: self.timestamp,
            ..Default::default()
        };
        if let Some(nothing) = &self.nothing {
            command.flags = HAS_COMMANDS | RENEW_CONSTRAINT;
            command.commands = std::ptr::from_ref(nothing) as u64;
            command.command_size = size_of::<Commands>() as u32;
            command.command_count = 1;
        }
        match call(&self.device, GPU_COMMAND, &mut command) {
            Err(error) if error.raw_os_error() == Some(libc::EPROTO) => Ok(()),
            Err(error) => Err(error),
            Ok(()) => {
                self.accepted = self.timestamp;
                Ok(())
            }
        }
    }

    fn free_commands(&mut self) -> io::Result<()> {
        let Some(nothing) = self.nothing.take() else {
            return Ok(());
        };
        if self.accepted == 0 {
            return free(&self.device, nothing.number);
        }
        let mut end = End {
            context: self.number,
            timestamp: self.accepted,
        };
        let mut free = Free {
            flags: FREE_ON_EVENT,
            private: std::ptr::from_mut(&mut end) as u64,
            number: nothing.number,
            kind: EVENT_TIMESTAMP,
            length: size_of::<End>() as u32,
        };
        call(&self.device, FREE, &mut free)
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        if self.is_constrained {
            let _ = self.constrain(false);
        }
        let _ = self.free_commands();
        let mut destroy = Destroy {
            context: self.number,
        };
        let _ = call(&self.device, DESTROY_CONTEXT, &mut destroy);
    }
}

fn free(device: &File, number: u32) -> io::Result<()> {
    let mut free = Free {
        number,
        ..Default::default()
    };
    call(device, FREE, &mut free)
}

fn nothing(device: &File) -> io::Result<Commands> {
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
    let mut memory = Allocate {
        size: page,
        ..Default::default()
    };
    call(device, ALLOCATE, &mut memory)?;
    fill(device, &memory, page).inspect_err(|_| {
        let _ = free(device, memory.number);
    })
}

fn fill(device: &File, memory: &Allocate, page: u64) -> io::Result<Commands> {
    let mut described = Describe {
        number: memory.number,
        ..Default::default()
    };
    call(device, DESCRIBE, &mut described)?;
    unsafe {
        let place = libc::mmap(
            std::ptr::null_mut(),
            memory.mapped_size as usize,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            device.as_raw_fd(),
            (u64::from(memory.number) * page) as _,
        );
        if place == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        place.cast::<[u32; 2]>().write_volatile(NOTHING);
        libc::munmap(place, memory.mapped_size as usize);
    }
    Ok(Commands {
        address: described.address,
        size: size_of_val(&NOTHING) as u64,
        flags: LIST_OF_COMMANDS,
        number: memory.number,
        ..Default::default()
    })
}

fn call<T>(device: &File, request: u32, argument: &mut T) -> io::Result<()> {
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

fn context_has_commands(context: &Option<Context>) -> bool {
    context
        .as_ref()
        .is_some_and(|context| context.nothing.is_some())
}

#[derive(Default)]
pub struct Adreno {
    context: Option<Context>,
    refusals: u32,
    was_held: bool,
}

impl Adreno {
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
                tell!("gpu", commands = context_has_commands(&self.context));
            }
            return true;
        };
        self.refusals += 1;
        tell!("gpu", refused = &error.to_string(), times = self.refusals);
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

    #[test]
    fn an_adreno_takes_the_commands_and_gives_their_memory_back() {
        let Some(mut gpu) = Adreno::find() else {
            return;
        };
        for _ in 0..3 {
            gpu.try_hold().unwrap();
            gpu.try_hold().unwrap();
            let context = gpu.context.as_mut().unwrap();
            assert_eq!((context.timestamp, context.accepted), (2, 2));
            let number = context.nothing.as_ref().unwrap().number;
            context.free_commands().unwrap();
            assert!(free(&context.device, number).is_err());
            gpu.release();
        }
        println!("tried on an Adreno");
    }

    #[test]
    fn requests_are_those_of_the_kernel() {
        assert_eq!(SET_PROPERTY, 0x4018_0932);
        assert_eq!(CREATE_CONTEXT, 0xc008_0913);
        assert_eq!(DESTROY_CONTEXT, 0x4004_0914);
        assert_eq!(ALLOCATE, 0xc030_0945);
        assert_eq!(FREE, 0x4020_0946);
        assert_eq!(DESCRIBE, 0xc030_0947);
        assert_eq!(GPU_COMMAND, 0xc040_094a);
        assert_eq!(size_of::<Commands>(), 32);
        assert_eq!(size_of::<End>(), 8);
        assert_eq!(size_of::<Constraint>(), 24);
    }
}

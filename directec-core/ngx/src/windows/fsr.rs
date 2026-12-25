// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use super::com::{Outcome, Own, Raw};
use super::direct3d12::{describe, device_of, Textures};
use super::system::{now, say, Library};
use crate::frame::{Frame, Shape};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ffi::{c_char, c_void, CStr};
use core::mem::transmute;
use core::ptr;

const LIBRARY: &str = r"C:\directec\upscaler\amd_fidelityfx_upscaler_dx12.dll";

const UPSCALE: u64 = 0x0001_0000;
const UPSCALE_IMAGE: u64 = 0x0001_0001;
const DIRECT3D_12: u64 = 2;
const VERSIONS: u64 = 4;
const CHOSEN_VERSION: u64 = 5;

const TO_READ: u32 = 1 << 2;
const TO_WRITE: u32 = 1 << 1;

#[repr(C)]
struct Header {
    kind: u64,
    next: *const Header,
}

#[repr(C)]
struct Device {
    header: Header,
    device: Raw,
}

#[repr(C)]
struct Version {
    header: Header,
    id: u64,
}

#[repr(C)]
struct Create {
    header: Header,
    flags: u32,
    drawn: [u32; 2],
    shown: [u32; 2],
    message: *const c_void,
}

#[repr(C)]
struct Query {
    header: Header,
    kind: u64,
    device: Raw,
    count: *mut u64,
    ids: *mut u64,
    names: *mut *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Resource {
    resource: Raw,
    kind: u32,
    format: u32,
    width: u32,
    height: u32,
    depth: u32,
    levels: u32,
    flags: u32,
    usage: u32,
    state: u32,
}

#[repr(C)]
struct Dispatch {
    header: Header,
    commands: Raw,
    color: Resource,
    depth: Resource,
    motion: Resource,
    exposure: Resource,
    reactive: Resource,
    composition: Resource,
    output: Resource,
    jitter: [f32; 2],
    motion_scale: [f32; 2],
    drawn: [u32; 2],
    shown: [u32; 2],
    is_sharpened: bool,
    sharpness: f32,
    milliseconds: f32,
    exposure_before: f32,
    is_reset: bool,
    near: f32,
    far: f32,
    angle: f32,
    metres: f32,
    flags: u32,
}

type CreateContext = unsafe extern "C" fn(*mut Raw, *const Header, *const c_void) -> u32;
type DestroyContext = unsafe extern "C" fn(*mut Raw, *const c_void) -> u32;
type Ask = unsafe extern "C" fn(*mut Raw, *mut Header) -> u32;
type Run = unsafe extern "C" fn(*mut Raw, *const Header) -> u32;

pub struct Fsr {
    context: Raw,
    destroy: DestroyContext,
    run: Run,
    _device: Own,
    shape: Shape,
    last: u64,
}

impl Fsr {
    pub unsafe fn new(commands: Raw, shape: Shape, family: u8) -> Result<Self, String> {
        let library = Library::open(LIBRARY).ok_or("the library of AMD is not there")?;
        let find = |name: &CStr| {
            library
                .find(name)
                .ok_or("the library of AMD is another one")
        };
        let (create, destroy, ask, run) = unsafe {
            (
                transmute::<*const c_void, CreateContext>(find(c"ffxCreateContext")?),
                transmute::<*const c_void, DestroyContext>(find(c"ffxDestroyContext")?),
                transmute::<*const c_void, Ask>(find(c"ffxQuery")?),
                transmute::<*const c_void, Run>(find(c"ffxDispatch")?),
            )
        };
        let device =
            unsafe { device_of(commands) }.map_err(|error| format!("no device: {error:#x}"))?;
        unsafe {
            let (id, name) = version(ask, device.raw(), family)
                .ok_or_else(|| format!("FSR {family} is not offered to this graphics processor"))?;
            let version = Version {
                header: Header {
                    kind: CHOSEN_VERSION,
                    next: ptr::null(),
                },
                id,
            };
            let backend = Device {
                header: Header {
                    kind: DIRECT3D_12,
                    next: &version.header,
                },
                device: device.raw(),
            };
            let wanted = Create {
                header: Header {
                    kind: UPSCALE,
                    next: &backend.header,
                },
                flags: flags(&shape),
                drawn: [shape.drawn.0, shape.drawn.1],
                shown: [shape.shown.0, shape.shown.1],
                message: ptr::null(),
            };
            let mut context = ptr::null_mut();
            let code = create(&mut context, &wanted.header, ptr::null());
            if code != 0 || context.is_null() {
                return Err(format!("FSR {name} does not start: {code}"));
            }
            say(&format!("FSR {name}"));
            Ok(Self {
                context,
                destroy,
                run,
                _device: device,
                shape,
                last: now(),
            })
        }
    }

    pub unsafe fn record(
        &mut self,
        commands: Raw,
        textures: Textures,
        frame: Frame,
    ) -> Result<(), Outcome> {
        let time = now();
        let passed = time.saturating_sub(self.last).clamp(1, 200) as f32;
        self.last = time;
        unsafe {
            let none = resource(ptr::null_mut(), TO_READ);
            let order = Dispatch {
                header: Header {
                    kind: UPSCALE_IMAGE,
                    next: ptr::null(),
                },
                commands,
                color: resource(textures.color, TO_READ),
                depth: resource(textures.depth, TO_READ),
                motion: resource(textures.motion, TO_READ),
                exposure: resource(textures.exposure, TO_READ),
                reactive: none,
                composition: none,
                output: resource(textures.output, TO_WRITE),
                jitter: [frame.jitter.0, frame.jitter.1],
                motion_scale: [frame.motion_scale.0, frame.motion_scale.1],
                drawn: [frame.drawn.0, frame.drawn.1],
                shown: [self.shape.shown.0, self.shape.shown.1],
                is_sharpened: false,
                sharpness: 0.0,
                milliseconds: passed,
                exposure_before: frame.exposure,
                is_reset: frame.is_reset,
                near: 0.1,
                far: 100_000.0,
                angle: 1.05,
                metres: 1.0,
                flags: 0,
            };
            match (self.run)(&mut self.context, &order.header) {
                0 => Ok(()),
                code => Err(code as Outcome),
            }
        }
    }
}

impl Drop for Fsr {
    fn drop(&mut self) {
        unsafe { (self.destroy)(&mut self.context, ptr::null()) };
    }
}

fn flags(shape: &Shape) -> u32 {
    let flag = |is_on: bool, bit: u32| if is_on { 1 << bit } else { 0 };
    flag(shape.is_hdr(), 0)
        | flag(!shape.has_small_motion(), 1)
        | flag(shape.has_shaken_motion(), 2)
        | flag(shape.has_inverted_depth(), 3)
        | flag(shape.exposes_itself(), 5)
        | flag(true, 6)
}

unsafe fn version(ask: Ask, device: Raw, family: u8) -> Option<(u64, String)> {
    let mut count = 0u64;
    let query = |count: *mut u64, ids, names| Query {
        header: Header {
            kind: VERSIONS,
            next: ptr::null(),
        },
        kind: UPSCALE,
        device,
        count,
        ids,
        names,
    };
    unsafe {
        let mut first = query(&mut count, ptr::null_mut(), ptr::null_mut());
        if ask(ptr::null_mut(), &mut first.header) != 0 || count == 0 {
            return None;
        }
        let mut ids = alloc::vec![0u64; count as usize];
        let mut names = alloc::vec![ptr::null(); count as usize];
        let mut all = query(&mut count, ids.as_mut_ptr(), names.as_mut_ptr());
        if ask(ptr::null_mut(), &mut all.header) != 0 {
            return None;
        }
        let known = ids.into_iter().zip(names).take(count as usize);
        let known: Vec<_> = known
            .filter(|(_, name)| !name.is_null())
            .map(|(id, name)| (id, CStr::from_ptr(name).to_string_lossy().into_owned()))
            .collect();
        let start = [family + b'0', b'.'];
        let is_of_family = |name: &String| {
            name.trim_start_matches(['v', 'V'])
                .as_bytes()
                .starts_with(&start)
        };
        let names: Vec<_> = known.iter().map(|(_, name)| name.as_str()).collect();
        say(&format!("AMD offers FSR {}", names.join(", ")));
        known.into_iter().find(|(_, name)| is_of_family(name))
    }
}

unsafe fn resource(resource: Raw, state: u32) -> Resource {
    let mut found = Resource {
        resource,
        kind: 2,
        format: 0,
        width: 0,
        height: 0,
        depth: 0,
        levels: 0,
        flags: 0,
        usage: 0,
        state,
    };
    if !resource.is_null() {
        let of = unsafe { describe(resource) };
        found.format = named(of.format);
        (found.width, found.height) = (of.width as u32, of.height);
        (found.depth, found.levels) = (of.layers.into(), of.levels.into());
        let usages = [(1, 1), (2, 4), (4, 2)];
        let known = usages.iter().filter(|(flag, _)| of.flags & flag != 0);
        found.usage = known.fold(0, |all, (_, usage)| all | usage);
    }
    found
}

fn named(format: u32) -> u32 {
    match format {
        1 => 1,
        3 => 2,
        2 => 3,
        10 => 4,
        6 => 5,
        16 => 6,
        62 => 7,
        42 => 8,
        27 => 9,
        28 => 10,
        31 => 11,
        29 => 12,
        90 => 13,
        87 => 14,
        91 => 15,
        26 => 16,
        24 => 17,
        34 => 18,
        36 => 19,
        38 => 20,
        54 => 21,
        57 => 22,
        55 | 56 => 23,
        58 => 24,
        61 => 25,
        49 => 26,
        50 => 27,
        19..=21 | 40 | 41 | 44..=46 => 28,
        67 => 29,
        9 => 30,
        15 => 31,
        23 => 32,
        33 => 33,
        53 => 34,
        60 => 35,
        48 => 36,
        39 => 37,
        17 => 38,
        _ => 0,
    }
}

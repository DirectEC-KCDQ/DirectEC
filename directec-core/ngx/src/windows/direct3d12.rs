// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use super::com::{call, readable, writable, Guid, Outcome, Own, Raw};
use super::com::{CONVERT, R32_UINT, RGBA16_FLOAT, UPSCALE};
use crate::frame::{Frame, Shape};
use alloc::vec::Vec;
use core::ffi::c_void;
use core::ptr;

const DEVICE: Guid = Guid(
    0x189819f1,
    0x1db6,
    0x4b57,
    [0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7],
);
const RESOURCE: Guid = Guid(
    0x696442be,
    0xa72e,
    0x4059,
    [0xbc, 0x79, 0x5b, 0x5c, 0x98, 0x04, 0x0f, 0xad],
);
const ROOT: Guid = Guid(
    0xc54a6b66,
    0x72df,
    0x4ee8,
    [0x8b, 0xe5, 0xa9, 0x46, 0xa1, 0x42, 0x92, 0x14],
);
const PIPELINE: Guid = Guid(
    0x765a30f3,
    0xf624,
    0x4c6f,
    [0xa8, 0x28, 0xac, 0xe9, 0x48, 0x62, 0x24, 0x45],
);
const HEAP: Guid = Guid(
    0x8efb471d,
    0x616c,
    0x4f49,
    [0x90, 0xf7, 0x12, 0x7b, 0xb7, 0x63, 0xfa, 0x51],
);

const TURNS: u32 = 8;
const SLOTS: u32 = 6;

const TO_READ: u32 = 0x40;
const TO_WRITE: u32 = 0x8;

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Description {
    pub dimension: u32,
    pub alignment: u64,
    pub width: u64,
    pub height: u32,
    pub layers: u16,
    pub levels: u16,
    pub format: u32,
    pub samples: [u32; 2],
    pub layout: u32,
    pub flags: u32,
}

#[repr(C)]
struct ReadView {
    format: u32,
    dimension: u32,
    mapping: u32,
    aligned: u32,
    first_level: u32,
    levels: u32,
    plane: u32,
    least_level: f32,
    room: [u32; 3],
}

#[repr(C)]
struct WriteView {
    format: u32,
    dimension: u32,
    level: u32,
    plane: u32,
    room: [u64; 4],
}

#[repr(C)]
struct Barrier {
    kind: u32,
    flags: u32,
    resource: Raw,
    part: u32,
    before: u32,
    after: u32,
}

#[repr(C)]
struct Compute {
    root: Raw,
    code: *const c_void,
    size: usize,
    node: u32,
    cached: *const c_void,
    cached_size: usize,
    flags: u32,
}

#[derive(Clone, Copy)]
pub struct Textures {
    pub color: Raw,
    pub depth: Raw,
    pub motion: Raw,
    pub exposure: Raw,
    pub output: Raw,
}

pub unsafe fn device_of(child: Raw) -> Result<Own, Outcome> {
    unsafe {
        Own::made(|device| {
            call!(
                child,
                7,
                fn(*const Guid, *mut Raw) -> Outcome,
                &DEVICE,
                device
            )
        })
    }
}

pub unsafe fn describe(resource: Raw) -> Description {
    let mut found = Description::default();
    unsafe {
        call!(
            resource,
            10,
            fn(*mut Description) -> *mut Description,
            &mut found
        );
    }
    found
}

struct Sizes {
    drawn: (u32, u32),
    made: [Own; 2],
}

pub struct Upscaler {
    device: Own,
    root: Own,
    passes: [Own; 2],
    heap: Own,
    step: u32,
    shape: Shape,
    history: [Own; 2],
    sizes: Sizes,
    old: Vec<Sizes>,
    turn: u32,
    jitter: (f32, f32),
    is_new: bool,
}

impl Upscaler {
    pub unsafe fn new(commands: Raw, shape: Shape) -> Result<Self, Outcome> {
        unsafe {
            let device = device_of(commands)?;
            let root = Own::made(|root| {
                call!(
                    device.raw(),
                    16,
                    fn(u32, *const u8, usize, *const Guid, *mut Raw) -> Outcome,
                    0,
                    CONVERT.as_ptr(),
                    CONVERT.len(),
                    &ROOT,
                    root
                )
            })?;
            let pass = |code: &[u8]| {
                let compute = Compute {
                    root: root.raw(),
                    code: code.as_ptr().cast(),
                    size: code.len(),
                    node: 0,
                    cached: ptr::null(),
                    cached_size: 0,
                    flags: 0,
                };
                Own::made(|pipeline| {
                    call!(
                        device.raw(),
                        11,
                        fn(*const Compute, *const Guid, *mut Raw) -> Outcome,
                        &compute,
                        &PIPELINE,
                        pipeline
                    )
                })
            };
            let passes = [pass(CONVERT)?, pass(UPSCALE)?];
            let wanted = [0, TURNS * 2 * SLOTS, 1, 0];
            let heap = Own::made(|heap| {
                call!(
                    device.raw(),
                    14,
                    fn(*const [u32; 4], *const Guid, *mut Raw) -> Outcome,
                    &wanted,
                    &HEAP,
                    heap
                )
            })?;
            let step = call!(device.raw(), 15, fn(u32) -> u32, 0);
            let history = [
                texture(&device, shape.shown, RGBA16_FLOAT, TO_WRITE)?,
                texture(&device, shape.shown, RGBA16_FLOAT, TO_READ)?,
            ];
            let sizes = Sizes::new(&device, shape.drawn)?;
            Ok(Self {
                device,
                root,
                passes,
                heap,
                step,
                shape,
                history,
                sizes,
                old: Vec::new(),
                turn: 0,
                jitter: (0.0, 0.0),
                is_new: true,
            })
        }
    }

    pub unsafe fn record(
        &mut self,
        commands: Raw,
        textures: Textures,
        mut frame: Frame,
    ) -> Result<(), Outcome> {
        let (width, height) = self.sizes.drawn;
        if frame.drawn.0 > width || frame.drawn.1 > height {
            let larger = (frame.drawn.0.max(width), frame.drawn.1.max(height));
            let sizes = unsafe { Sizes::new(&self.device, larger)? };
            self.old.push(core::mem::replace(&mut self.sizes, sizes));
        }
        frame.is_reset |= self.is_new;
        self.is_new = false;
        let constants = frame.constants(&self.shape, self.jitter, !textures.exposure.is_null());
        self.jitter = frame.jitter;
        let now = self.turn as usize % 2;
        let [moved, colors] = self.sizes.made.each_ref().map(Own::raw);
        let [newest, oldest] = [self.history[now].raw(), self.history[1 - now].raw()];
        let exposure = if textures.exposure.is_null() {
            textures.color
        } else {
            textures.exposure
        };
        let passes = [
            (
                [textures.color, textures.depth, textures.motion, exposure],
                [moved, colors],
                frame.drawn,
            ),
            (
                [oldest, moved, colors, colors],
                [textures.output, newest],
                self.shape.shown,
            ),
        ];
        unsafe {
            let heap = self.heap.raw();
            let (mut at, mut seen) = (0u64, 0u64);
            call!(heap, 9, fn(*mut u64) -> *mut u64, &mut at);
            call!(heap, 10, fn(*mut u64) -> *mut u64, &mut seen);
            call!(commands, 28, fn(u32, *const Raw), 1, &heap);
            call!(commands, 29, fn(Raw), self.root.raw());
            call!(
                commands,
                35,
                fn(u32, u32, *const u32, u32),
                0,
                32,
                constants.as_ptr(),
                0
            );
            for (index, (read, written, size)) in passes.into_iter().enumerate() {
                let first = (self.turn % TURNS * 2 + index as u32) * SLOTS;
                let place = |slot: u32| at + u64::from((first + slot) * self.step);
                for (slot, texture) in (0..).zip(read) {
                    self.read(texture, place(slot));
                }
                for (slot, texture) in (4..).zip(written) {
                    self.write(texture, place(slot));
                }
                call!(commands, 25, fn(Raw), self.passes[index].raw());
                call!(
                    commands,
                    31,
                    fn(u32, u64),
                    1,
                    seen + u64::from(first * self.step)
                );
                call!(
                    commands,
                    14,
                    fn(u32, u32, u32),
                    size.0.div_ceil(8),
                    size.1.div_ceil(8),
                    1
                );
                if index == 0 {
                    change(commands, &[moved, colors], TO_WRITE, TO_READ);
                } else {
                    change(commands, &[moved, colors], TO_READ, TO_WRITE);
                    change(commands, &[newest], TO_WRITE, TO_READ);
                    change(commands, &[oldest], TO_READ, TO_WRITE);
                }
            }
        }
        self.turn = self.turn.wrapping_add(1);
        Ok(())
    }

    unsafe fn read(&self, texture: Raw, place: u64) {
        const AS_IT_IS: u32 = 0x1688;
        unsafe {
            let view = ReadView {
                format: readable(describe(texture).format),
                dimension: 4,
                mapping: AS_IT_IS,
                aligned: 0,
                first_level: 0,
                levels: 1,
                plane: 0,
                least_level: 0.0,
                room: [0; 3],
            };
            call!(
                self.device.raw(),
                18,
                fn(Raw, *const ReadView, u64),
                texture,
                &view,
                place
            );
        }
    }

    unsafe fn write(&self, texture: Raw, place: u64) {
        unsafe {
            let view = WriteView {
                format: writable(describe(texture).format),
                dimension: 4,
                level: 0,
                plane: 0,
                room: [0; 4],
            };
            call!(
                self.device.raw(),
                19,
                fn(Raw, Raw, *const WriteView, u64),
                texture,
                ptr::null_mut(),
                &view,
                place
            );
        }
    }
}

impl Sizes {
    unsafe fn new(device: &Own, drawn: (u32, u32)) -> Result<Self, Outcome> {
        let made = unsafe {
            [
                texture(device, drawn, RGBA16_FLOAT, TO_WRITE)?,
                texture(device, drawn, R32_UINT, TO_WRITE)?,
            ]
        };
        Ok(Self { drawn, made })
    }
}

unsafe fn texture(
    device: &Own,
    (width, height): (u32, u32),
    format: u32,
    state: u32,
) -> Result<Own, Outcome> {
    let wanted = Description {
        dimension: 3,
        width: width.into(),
        height,
        layers: 1,
        levels: 1,
        format,
        samples: [1, 0],
        flags: 4,
        ..Default::default()
    };
    let place = [1u32, 0, 0, 1, 1];
    unsafe {
        Own::made(|made| {
            call!(
                device.raw(),
                27,
                fn(
                    *const [u32; 5],
                    u32,
                    *const Description,
                    u32,
                    *const c_void,
                    *const Guid,
                    *mut Raw,
                ) -> Outcome,
                &place,
                0,
                &wanted,
                state,
                ptr::null(),
                &RESOURCE,
                made
            )
        })
    }
}

unsafe fn change(commands: Raw, resources: &[Raw], before: u32, after: u32) {
    let barriers: Vec<_> = (resources.iter())
        .map(|&resource| Barrier {
            kind: 0,
            flags: 0,
            resource,
            part: u32::MAX,
            before,
            after,
        })
        .collect();
    unsafe {
        call!(
            commands,
            26,
            fn(u32, *const Barrier),
            barriers.len() as u32,
            barriers.as_ptr()
        )
    };
}

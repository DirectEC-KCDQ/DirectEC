// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use super::com::{call, readable, writable, Outcome, Own, Raw};
use super::com::{CONVERT, R32_UINT, RGBA16_FLOAT, UPSCALE};
use super::direct3d12::Textures;
use crate::frame::{Frame, Shape};
use core::ffi::c_void;
use core::ptr;

const READ: usize = 4;
const WRITTEN: usize = 2;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Description {
    width: u32,
    height: u32,
    levels: u32,
    layers: u32,
    format: u32,
    samples: [u32; 2],
    usage: u32,
    bound: u32,
    access: u32,
    other: u32,
}

struct Sizes {
    drawn: (u32, u32),
    made: [Own; 2],
}

pub struct Upscaler {
    device: Own,
    passes: [Own; 2],
    sampler: Own,
    constants: Own,
    shape: Shape,
    history: [Own; 2],
    sizes: Sizes,
    turn: usize,
    jitter: (f32, f32),
    is_new: bool,
}

impl Upscaler {
    pub unsafe fn new(context: Raw, shape: Shape) -> Result<Self, Outcome> {
        unsafe {
            let device = Own::made(|device| {
                call!(context, 3, fn(*mut Raw), device);
                0
            })?;
            let pass = |code: &[u8]| {
                Own::made(|shader| {
                    call!(
                        device.raw(),
                        18,
                        fn(*const u8, usize, Raw, *mut Raw) -> Outcome,
                        code.as_ptr(),
                        code.len(),
                        ptr::null_mut(),
                        shader
                    )
                })
            };
            let passes = [pass(CONVERT)?, pass(UPSCALE)?];
            let wanted = [0x14u32, 3, 3, 3, 0, 0, 1, 0, 0, 0, 0, 0, 0];
            let sampler = Own::made(|sampler| {
                call!(
                    device.raw(),
                    23,
                    fn(*const [u32; 13], *mut Raw) -> Outcome,
                    &wanted,
                    sampler
                )
            })?;
            let wanted = [128u32, 0, 4, 0, 0, 0];
            let constants = Own::made(|buffer| {
                call!(
                    device.raw(),
                    3,
                    fn(*const [u32; 6], *const c_void, *mut Raw) -> Outcome,
                    &wanted,
                    ptr::null(),
                    buffer
                )
            })?;
            let history = [
                texture(&device, shape.shown, RGBA16_FLOAT)?,
                texture(&device, shape.shown, RGBA16_FLOAT)?,
            ];
            let sizes = Sizes::new(&device, shape.drawn)?;
            Ok(Self {
                device,
                passes,
                sampler,
                constants,
                shape,
                history,
                sizes,
                turn: 0,
                jitter: (0.0, 0.0),
                is_new: true,
            })
        }
    }

    pub unsafe fn record(
        &mut self,
        context: Raw,
        textures: Textures,
        mut frame: Frame,
    ) -> Result<(), Outcome> {
        let (width, height) = self.sizes.drawn;
        if frame.drawn.0 > width || frame.drawn.1 > height {
            let larger = (frame.drawn.0.max(width), frame.drawn.1.max(height));
            self.sizes = unsafe { Sizes::new(&self.device, larger)? };
        }
        frame.is_reset |= self.is_new;
        self.is_new = false;
        let constants = frame.constants(&self.shape, self.jitter, !textures.exposure.is_null());
        self.jitter = frame.jitter;
        let now = self.turn % 2;
        self.turn = self.turn.wrapping_add(1);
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
            let kept = Kept::take(context);
            call!(
                context,
                48,
                fn(Raw, u32, *const c_void, *const u32, u32, u32),
                self.constants.raw(),
                0,
                ptr::null(),
                constants.as_ptr(),
                0,
                0
            );
            call!(
                context,
                71,
                fn(u32, u32, *const Raw),
                0,
                1,
                &self.constants.raw()
            );
            call!(
                context,
                70,
                fn(u32, u32, *const Raw),
                0,
                1,
                &self.sampler.raw()
            );
            let mut result = Ok(());
            for (index, (read, written, size)) in passes.into_iter().enumerate() {
                bind(
                    context,
                    &[ptr::null_mut(); READ],
                    &[ptr::null_mut(); WRITTEN],
                );
                let (read, written) = match (self.views(read), self.targets(written)) {
                    (Ok(read), Ok(written)) => (read, written),
                    (Err(error), _) | (_, Err(error)) => {
                        result = Err(error);
                        break;
                    }
                };
                bind(
                    context,
                    &read.each_ref().map(Own::raw),
                    &written.each_ref().map(Own::raw),
                );
                call!(
                    context,
                    69,
                    fn(Raw, *const Raw, u32),
                    self.passes[index].raw(),
                    ptr::null(),
                    0
                );
                call!(
                    context,
                    41,
                    fn(u32, u32, u32),
                    size.0.div_ceil(8),
                    size.1.div_ceil(8),
                    1
                );
            }
            kept.put_back(context);
            result
        }
    }

    unsafe fn views(&self, textures: [Raw; READ]) -> Result<[Own; READ], Outcome> {
        let view = |texture: Raw| unsafe {
            let wanted = [readable(format_of(texture)), 4, 0, 1, 0, 0];
            Own::made(|view| {
                call!(
                    self.device.raw(),
                    7,
                    fn(Raw, *const [u32; 6], *mut Raw) -> Outcome,
                    texture,
                    &wanted,
                    view
                )
            })
        };
        let [a, b, c, d] = textures;
        Ok([view(a)?, view(b)?, view(c)?, view(d)?])
    }

    unsafe fn targets(&self, textures: [Raw; WRITTEN]) -> Result<[Own; WRITTEN], Outcome> {
        let target = |texture: Raw| unsafe {
            let wanted = [writable(format_of(texture)), 4, 0, 0, 0];
            Own::made(|view| {
                call!(
                    self.device.raw(),
                    8,
                    fn(Raw, *const [u32; 5], *mut Raw) -> Outcome,
                    texture,
                    &wanted,
                    view
                )
            })
        };
        let [a, b] = textures;
        Ok([target(a)?, target(b)?])
    }
}

impl Sizes {
    unsafe fn new(device: &Own, drawn: (u32, u32)) -> Result<Self, Outcome> {
        let made = unsafe {
            [
                texture(device, drawn, RGBA16_FLOAT)?,
                texture(device, drawn, R32_UINT)?,
            ]
        };
        Ok(Self { drawn, made })
    }
}

unsafe fn texture(device: &Own, (width, height): (u32, u32), format: u32) -> Result<Own, Outcome> {
    let wanted = Description {
        width,
        height,
        levels: 1,
        layers: 1,
        format,
        samples: [1, 0],
        bound: 0x88,
        ..Default::default()
    };
    unsafe {
        Own::made(|made| {
            call!(
                device.raw(),
                5,
                fn(*const Description, *const c_void, *mut Raw) -> Outcome,
                &wanted,
                ptr::null(),
                made
            )
        })
    }
}

unsafe fn format_of(texture: Raw) -> u32 {
    let mut found = Description::default();
    unsafe { call!(texture, 10, fn(*mut Description), &mut found) };
    found.format
}

unsafe fn bind(context: Raw, read: &[Raw; READ], written: &[Raw; WRITTEN]) {
    unsafe {
        call!(
            context,
            68,
            fn(u32, u32, *const Raw, *const u32),
            0,
            WRITTEN as u32,
            written.as_ptr(),
            ptr::null()
        );
        call!(
            context,
            67,
            fn(u32, u32, *const Raw),
            0,
            READ as u32,
            read.as_ptr()
        );
    }
}

struct Kept {
    read: [Raw; READ],
    written: [Raw; WRITTEN],
    shader: Raw,
    sampler: Raw,
    constants: Raw,
}

impl Kept {
    unsafe fn take(context: Raw) -> Self {
        let mut kept = Self {
            read: [ptr::null_mut(); READ],
            written: [ptr::null_mut(); WRITTEN],
            shader: ptr::null_mut(),
            sampler: ptr::null_mut(),
            constants: ptr::null_mut(),
        };
        unsafe {
            call!(
                context,
                105,
                fn(u32, u32, *mut Raw),
                0,
                READ as u32,
                kept.read.as_mut_ptr()
            );
            call!(
                context,
                106,
                fn(u32, u32, *mut Raw),
                0,
                WRITTEN as u32,
                kept.written.as_mut_ptr()
            );
            call!(
                context,
                107,
                fn(*mut Raw, *mut Raw, *mut u32),
                &mut kept.shader,
                ptr::null_mut(),
                ptr::null_mut()
            );
            call!(
                context,
                108,
                fn(u32, u32, *mut Raw),
                0,
                1,
                &mut kept.sampler
            );
            call!(
                context,
                109,
                fn(u32, u32, *mut Raw),
                0,
                1,
                &mut kept.constants
            );
        }
        kept
    }

    unsafe fn put_back(self, context: Raw) {
        unsafe {
            bind(
                context,
                &[ptr::null_mut(); READ],
                &[ptr::null_mut(); WRITTEN],
            );
            bind(context, &self.read, &self.written);
            call!(
                context,
                69,
                fn(Raw, *const Raw, u32),
                self.shader,
                ptr::null(),
                0
            );
            call!(context, 70, fn(u32, u32, *const Raw), 0, 1, &self.sampler);
            call!(context, 71, fn(u32, u32, *const Raw), 0, 1, &self.constants);
            let all = self.read.into_iter().chain(self.written);
            for object in all.chain([self.shader, self.sampler, self.constants]) {
                if !object.is_null() {
                    call!(object, 2, fn() -> u32,);
                }
            }
        }
    }
}

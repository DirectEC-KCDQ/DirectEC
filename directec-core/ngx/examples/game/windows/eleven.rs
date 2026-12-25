// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use super::*;

#[repr(C)]
#[derive(Default)]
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

pub struct Eleven {
    device: Own,
    context: Own,
    inputs: Vec<Own>,
    output: Own,
}

fn texture(device: Raw, wanted: &Description) -> Own {
    unsafe {
        Own::made(|out| {
            call!(
                device,
                5,
                fn(*const Description, *const c_void, *mut Raw) -> Outcome,
                wanted,
                ptr::null(),
                out
            )
        })
    }
    .unwrap_or_else(|error| panic!("Direct3D 11: {error:#x}"))
}

impl Eleven {
    pub fn new() -> Self {
        type Create = unsafe extern "system" fn(
            Raw,
            u32,
            Raw,
            u32,
            *const u32,
            u32,
            u32,
            *mut Raw,
            *mut u32,
            *mut Raw,
        ) -> Outcome;
        unsafe {
            let create: Create = transmute(find("d3d11.dll", "D3D11CreateDevice"));
            let mut context = ptr::null_mut();
            let device = Own::made(|out| {
                create(
                    ptr::null_mut(),
                    1,
                    ptr::null_mut(),
                    0,
                    ptr::null(),
                    0,
                    7,
                    out,
                    ptr::null_mut(),
                    &mut context,
                )
            })
            .unwrap_or_else(|error| panic!("Direct3D 11: {error:#x}"));
            let context = Own::made(|out| {
                out.write(context);
                0
            })
            .unwrap();
            let wanted = |size: (usize, usize), format, bound| Description {
                width: size.0 as u32,
                height: size.1 as u32,
                levels: 1,
                layers: 1,
                format,
                samples: [1, 0],
                bound,
                ..Default::default()
            };
            let inputs =
                [10, 41, 34].map(|format| texture(device.raw(), &wanted(DRAWN, format, 8)));
            let output = texture(device.raw(), &wanted(SHOWN, 10, 0x80));
            Self {
                device,
                context,
                inputs: inputs.into(),
                output,
            }
        }
    }
}

impl Screen for Eleven {
    fn upload(&mut self, image: &Image) {
        for (texture, pixels) in self
            .inputs
            .iter()
            .zip([&image.color, &image.depth, &image.motion])
        {
            let line = (pixels.len() / DRAWN.1) as u32;
            unsafe {
                call!(
                    self.context.raw(),
                    48,
                    fn(Raw, u32, *const c_void, *const u8, u32, u32),
                    texture.raw(),
                    0,
                    ptr::null(),
                    pixels.as_ptr(),
                    line,
                    0
                );
            }
        }
    }

    fn textures(&self) -> [Raw; 4] {
        [
            self.inputs[0].raw(),
            self.inputs[1].raw(),
            self.inputs[2].raw(),
            self.output.raw(),
        ]
    }

    fn target(&self) -> Raw {
        self.context.raw()
    }

    fn submit(&mut self) {
        unsafe { call!(self.context.raw(), 111, fn(),) };
    }

    fn pixels(&mut self) -> Vec<u8> {
        let wanted = Description {
            width: SHOWN.0 as u32,
            height: SHOWN.1 as u32,
            levels: 1,
            layers: 1,
            format: 10,
            samples: [1, 0],
            usage: 3,
            access: 0x20000,
            ..Default::default()
        };
        let copy = texture(self.device.raw(), &wanted);
        let mut found = (ptr::null_mut::<u8>(), 0u32, 0u32);
        unsafe {
            call!(
                self.context.raw(),
                47,
                fn(Raw, Raw),
                copy.raw(),
                self.output.raw()
            );
            let code = call!(
                self.context.raw(),
                14,
                fn(Raw, u32, u32, u32, *mut (*mut u8, u32, u32)) -> Outcome,
                copy.raw(),
                0,
                1,
                0,
                &mut found
            );
            assert!(code >= 0, "Direct3D 11: {code:#x}");
            let line = found.1 as usize;
            let all = std::slice::from_raw_parts(found.0, line * SHOWN.1);
            all.chunks(line)
                .flat_map(|row| row[..SHOWN.0 * 8].to_vec())
                .collect()
        }
    }
}

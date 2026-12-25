// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use super::*;

const COPIED: u32 = 0x400;
const TO_COPY: u32 = 0x800;
const TO_READ: u32 = 0x40;
const TO_WRITE: u32 = 0x8;

#[repr(C)]
#[derive(Default)]
struct Description {
    dimension: u32,
    alignment: u64,
    width: u64,
    height: u32,
    layers: u16,
    levels: u16,
    format: u32,
    samples: [u32; 2],
    layout: u32,
    flags: u32,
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
struct Place {
    resource: Raw,
    kind: u32,
    offset: u64,
    format: u32,
    width: u32,
    height: u32,
    depth: u32,
    pitch: u32,
}

pub struct Twelve {
    device: Own,
    queue: Own,
    allocator: Own,
    list: Own,
    fence: Own,
    count: u64,
    inputs: Vec<(Own, Own, usize, u32)>,
    output: Own,
    is_filled: bool,
}

fn make(call: impl FnOnce(*mut Raw) -> Outcome) -> Own {
    unsafe { Own::made(call) }.unwrap_or_else(|error| panic!("Direct3D 12: {error:#x}"))
}

impl Twelve {
    pub fn new() -> Self {
        unsafe {
            let create: unsafe extern "system" fn(Raw, u32, *const Guid, *mut Raw) -> Outcome =
                transmute(find("d3d12.dll", "D3D12CreateDevice"));
            let id = guid("189819f1-1db6-4b57-be54-1821339b85f7");
            let device = make(|out| create(ptr::null_mut(), 0xb000, &id, out));
            let raw = device.raw();
            let id = guid("0ec870a6-5d7e-4c22-8cfc-5baae07616ed");
            let queue = make(|out| {
                call!(
                    raw,
                    8,
                    fn(*const [u32; 4], *const Guid, *mut Raw) -> Outcome,
                    &[0; 4],
                    &id,
                    out
                )
            });
            let id = guid("6102dee4-af59-4b09-b999-b44d73f09b24");
            let allocator = make(|out| {
                call!(
                    raw,
                    9,
                    fn(u32, *const Guid, *mut Raw) -> Outcome,
                    0,
                    &id,
                    out
                )
            });
            let id = guid("5b160d0f-ac1b-4185-8ba8-b3ae42a5a455");
            let list = make(|out| {
                call!(
                    raw,
                    12,
                    fn(u32, u32, Raw, Raw, *const Guid, *mut Raw) -> Outcome,
                    0,
                    0,
                    allocator.raw(),
                    ptr::null_mut(),
                    &id,
                    out
                )
            });
            let id = guid("0a753dcf-c4d8-4b91-adf6-be5a60d95a76");
            let fence = make(|out| {
                call!(
                    raw,
                    36,
                    fn(u64, u32, *const Guid, *mut Raw) -> Outcome,
                    0,
                    0,
                    &id,
                    out
                )
            });
            let inputs = [(10, 8), (41, 4), (34, 4)].map(|(format, bytes)| {
                let line = (DRAWN.0 * bytes).next_multiple_of(256);
                let texture = texture(raw, DRAWN, format, 0, TO_READ);
                (texture, buffer(raw, 2, line * DRAWN.1, 0xac3), line, format)
            });
            let output = texture(raw, SHOWN, 10, 4, TO_WRITE);
            Self {
                queue,
                allocator,
                list,
                fence,
                count: 0,
                inputs: inputs.into(),
                output,
                is_filled: false,
                device,
            }
        }
    }

    fn change(&self, resource: Raw, before: u32, after: u32) {
        let part = u32::MAX;
        let barrier = Barrier {
            kind: 0,
            flags: 0,
            resource,
            part,
            before,
            after,
        };
        unsafe { call!(self.list.raw(), 26, fn(u32, *const Barrier), 1, &barrier) };
    }

    fn copy(&self, to: &Place, from: &Place) {
        unsafe {
            call!(
                self.list.raw(),
                16,
                fn(*const Place, u32, u32, u32, *const Place, *const c_void),
                to,
                0,
                0,
                0,
                from,
                ptr::null()
            );
        }
    }
}

unsafe fn resource(device: Raw, kind: u32, wanted: &Description, state: u32) -> Own {
    let id = guid("696442be-a72e-4059-bc79-5b5c98040fad");
    let place = [kind, 0, 0, 1, 1];
    make(|out| unsafe {
        call!(
            device,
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
            wanted,
            state,
            ptr::null(),
            &id,
            out
        )
    })
}

unsafe fn texture(device: Raw, size: (usize, usize), format: u32, flags: u32, state: u32) -> Own {
    let wanted = Description {
        dimension: 3,
        width: size.0 as u64,
        height: size.1 as u32,
        layers: 1,
        levels: 1,
        format,
        samples: [1, 0],
        flags,
        ..Default::default()
    };
    unsafe { resource(device, 1, &wanted, state) }
}

unsafe fn buffer(device: Raw, kind: u32, size: usize, state: u32) -> Own {
    let wanted = Description {
        dimension: 1,
        width: size as u64,
        height: 1,
        layers: 1,
        levels: 1,
        samples: [1, 0],
        layout: 1,
        ..Default::default()
    };
    unsafe { resource(device, kind, &wanted, state) }
}

fn in_buffer(resource: Raw, format: u32, size: (usize, usize), line: usize) -> Place {
    let (width, height, pitch) = (size.0 as u32, size.1 as u32, line as u32);
    Place {
        resource,
        kind: 1,
        offset: 0,
        format,
        width,
        height,
        depth: 1,
        pitch,
    }
}

fn in_texture(resource: Raw) -> Place {
    Place {
        resource,
        kind: 0,
        offset: 0,
        format: 0,
        width: 0,
        height: 0,
        depth: 0,
        pitch: 0,
    }
}

impl Screen for Twelve {
    fn upload(&mut self, image: &Image) {
        for ((texture, buffer, line, format), pixels) in
            self.inputs
                .iter()
                .zip([&image.color, &image.depth, &image.motion])
        {
            let mut place = ptr::null_mut::<u8>();
            unsafe {
                call!(
                    buffer.raw(),
                    8,
                    fn(u32, *const c_void, *mut *mut u8) -> Outcome,
                    0,
                    ptr::null(),
                    &mut place
                );
                let own = pixels.len() / DRAWN.1;
                for (row, data) in pixels.chunks(own).enumerate() {
                    ptr::copy_nonoverlapping(data.as_ptr(), place.add(row * line), own);
                }
                call!(buffer.raw(), 9, fn(u32, *const c_void), 0, ptr::null());
            }
            self.change(texture.raw(), TO_READ, COPIED);
            self.copy(
                &in_texture(texture.raw()),
                &in_buffer(buffer.raw(), *format, DRAWN, *line),
            );
            self.change(texture.raw(), COPIED, TO_READ);
        }
        self.is_filled = true;
    }

    fn textures(&self) -> [Raw; 4] {
        [
            self.inputs[0].0.raw(),
            self.inputs[1].0.raw(),
            self.inputs[2].0.raw(),
            self.output.raw(),
        ]
    }

    fn target(&self) -> Raw {
        self.list.raw()
    }

    fn submit(&mut self) {
        unsafe {
            let list = self.list.raw();
            assert!(
                call!(list, 9, fn() -> Outcome,) >= 0,
                "the commands are refused"
            );
            call!(self.queue.raw(), 10, fn(u32, *const Raw), 1, &list);
            self.count += 1;
            call!(
                self.queue.raw(),
                14,
                fn(Raw, u64) -> Outcome,
                self.fence.raw(),
                self.count
            );
            while call!(self.fence.raw(), 8, fn() -> u64,) < self.count {
                std::thread::yield_now();
            }
            let lost = call!(self.device.raw(), 37, fn() -> Outcome,);
            assert!(lost >= 0, "the device is lost: {lost:#x}");
            call!(self.allocator.raw(), 8, fn() -> Outcome,);
            call!(
                list,
                10,
                fn(Raw, Raw) -> Outcome,
                self.allocator.raw(),
                ptr::null_mut()
            );
        }
    }

    fn pixels(&mut self) -> Vec<u8> {
        let line = (SHOWN.0 * 8).next_multiple_of(256);
        unsafe {
            let buffer = buffer(self.device.raw(), 3, line * SHOWN.1, COPIED);
            self.change(self.output.raw(), TO_WRITE, TO_COPY);
            self.copy(
                &in_buffer(buffer.raw(), 10, SHOWN, line),
                &in_texture(self.output.raw()),
            );
            self.change(self.output.raw(), TO_COPY, TO_WRITE);
            self.submit();
            let mut place = ptr::null_mut::<u8>();
            call!(
                buffer.raw(),
                8,
                fn(u32, *const c_void, *mut *mut u8) -> Outcome,
                0,
                ptr::null(),
                &mut place
            );
            let all = std::slice::from_raw_parts(place, line * SHOWN.1);
            all.chunks(line)
                .flat_map(|row| row[..SHOWN.0 * 8].to_vec())
                .collect()
        }
    }
}

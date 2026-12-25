// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::com::{call, Guid, Outcome, Own, Raw};
use std::ffi::{c_char, c_void, CStr, CString};
use std::mem::transmute;
use std::ptr;
use std::time::{Duration, Instant};

const DRAWN: (usize, usize) = (640, 360);
const SHOWN: (usize, usize) = (1280, 720);
const SPEED: (f32, f32) = (2.6, -1.4);
const DONE: u32 = 1;
const CHOICE: &str = r"C:\directec\upscaler-choice";
const STATE: &str = r"C:\directec\upscaler-state";

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(name: *const c_char) -> *mut c_void;
    fn GetProcAddress(library: *mut c_void, name: *const c_char) -> *const c_void;
}

fn find(library: &str, name: &str) -> *const c_void {
    let (library, name) = (CString::new(library).unwrap(), CString::new(name).unwrap());
    let found = unsafe { GetProcAddress(LoadLibraryA(library.as_ptr()), name.as_ptr()) };
    assert!(!found.is_null(), "{name:?} is not in {library:?}");
    found
}

fn guid(text: &str) -> Guid {
    let digits: String = text.chars().filter(|c| *c != '-').collect();
    let part = |from: usize, to: usize| u64::from_str_radix(&digits[from..to], 16).unwrap();
    let mut rest = [0; 8];
    for (index, byte) in rest.iter_mut().enumerate() {
        *byte = part(16 + 2 * index, 18 + 2 * index) as u8;
    }
    Guid(
        part(0, 8) as u32,
        part(8, 12) as u16,
        part(12, 16) as u16,
        rest,
    )
}

fn noise(x: f32, y: f32) -> f32 {
    let hash = |x: i32, y: i32| {
        let mut h = (x.wrapping_mul(374_761_393)).wrapping_add(y.wrapping_mul(668_265_263)) as u32;
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    };
    let (cell_x, cell_y) = (x.floor(), y.floor());
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (smooth(x - cell_x), smooth(y - cell_y));
    let (i, j) = (cell_x as i32, cell_y as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(
        mix(hash(i, j), hash(i + 1, j), u),
        mix(hash(i, j + 1), hash(i + 1, j + 1), u),
        v,
    )
}

fn landscape(x: f32, y: f32, image: usize) -> [f32; 3] {
    let (x, y) = (x - SPEED.0 * image as f32, y - SPEED.1 * image as f32);
    let hills = 0.6 * noise(x / 47.0, y / 31.0) + 0.4 * noise(x / 6.0, y / 5.0);
    let line = if ((x * 0.21 + y * 0.13).sin() > 0.93) || ((y * 0.17).sin() > 0.97) {
        0.35
    } else {
        0.0
    };
    [
        (hills * 0.8 + line).min(1.0),
        (hills * 0.6 + 0.2 * noise(x / 19.0, y / 23.0) + line).min(1.0),
        (0.3 + 0.5 * hills).min(1.0),
    ]
}

fn halton(mut index: usize, base: usize) -> f32 {
    let (mut result, mut share) = (0.0, 1.0);
    while index > 0 {
        share /= base as f32;
        result += share * (index % base) as f32;
        index /= base;
    }
    result
}

fn half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let exponent = (bits >> 23 & 0xff) as i32 - 112;
    match exponent {
        ..=0 => sign,
        1..=30 => sign | (exponent as u16) << 10 | (bits >> 13 & 0x3ff) as u16,
        _ => sign | 0x7c00,
    }
}

fn whole(half: u16) -> f32 {
    let exponent = u32::from(half >> 10 & 31);
    let fraction = u32::from(half & 0x3ff);
    let size = match exponent {
        0 => fraction as f32 / 16_777_216.0,
        31 => f32::INFINITY,
        _ => f32::from_bits((exponent + 112) << 23 | fraction << 13),
    };
    if half & 0x8000 != 0 {
        -size
    } else {
        size
    }
}

struct Image {
    jitter: (f32, f32),
    color: Vec<u8>,
    depth: Vec<u8>,
    motion: Vec<u8>,
}

fn draw(image: usize) -> Image {
    let jitter = (
        halton(image % 32 + 1, 2) - 0.5,
        halton(image % 32 + 1, 3) - 0.5,
    );
    let ratio = (
        SHOWN.0 as f32 / DRAWN.0 as f32,
        SHOWN.1 as f32 / DRAWN.1 as f32,
    );
    let moved = [half(-SPEED.0 / ratio.0), half(-SPEED.1 / ratio.1)];
    let mut made = Image {
        jitter,
        color: Vec::new(),
        depth: Vec::new(),
        motion: Vec::new(),
    };
    for y in 0..DRAWN.1 {
        for x in 0..DRAWN.0 {
            let place = (x as f32 + 0.5 - jitter.0, y as f32 + 0.5 - jitter.1);
            let color = landscape(place.0 * ratio.0, place.1 * ratio.1, image);
            for value in color.into_iter().chain([1.0]) {
                made.color.extend(half(value).to_le_bytes());
            }
            made.depth.extend(0.5f32.to_le_bytes());
            for value in moved {
                made.motion.extend(value.to_le_bytes());
            }
        }
    }
    made
}

fn likeness(pixel: impl Fn(usize, usize) -> [f32; 3], image: usize) -> f64 {
    let (mut sum, mut count) = (0.0, 0);
    for y in 40..SHOWN.1 - 40 {
        for x in 40..SHOWN.0 - 40 {
            let wanted = landscape(x as f32 + 0.5, y as f32 + 0.5, image);
            for (a, b) in pixel(x, y).into_iter().zip(wanted) {
                sum += f64::from(a - b).powi(2);
                count += 1;
            }
        }
    }
    -10.0 * (sum / f64::from(count)).log10()
}

fn stretched(drawn: &Image, x: usize, y: usize) -> [f32; 3] {
    let at = |x: f32, limit: usize| {
        let place = (x + 0.5) * 0.5 - 0.5;
        let first = (place.floor().max(0.0) as usize).min(limit - 1);
        (
            first,
            (first + 1).min(limit - 1),
            (place - place.floor()).clamp(0.0, 1.0),
        )
    };
    let (x0, x1, u) = at(x as f32, DRAWN.0);
    let (y0, y1, v) = at(y as f32, DRAWN.1);
    let read = |x: usize, y: usize, part: usize| {
        let place = (y * DRAWN.0 + x) * 8 + part * 2;
        whole(u16::from_le_bytes([
            drawn.color[place],
            drawn.color[place + 1],
        ]))
    };
    [0, 1, 2].map(|part| {
        let top = read(x0, y0, part) * (1.0 - u) + read(x1, y0, part) * u;
        let bottom = read(x0, y1, part) * (1.0 - u) + read(x1, y1, part) * u;
        top * (1.0 - v) + bottom * v
    })
}

struct Parameters(Raw);

impl Parameters {
    fn whole(&self, name: &CStr, value: u32) {
        unsafe { call!(self.0, 4, fn(*const c_char, u32), name.as_ptr(), value) }
    }
    fn real(&self, name: &CStr, value: f32) {
        unsafe { call!(self.0, 6, fn(*const c_char, f32), name.as_ptr(), value) }
    }
    fn address(&self, name: &CStr, value: Raw) {
        unsafe { call!(self.0, 1, fn(*const c_char, Raw), name.as_ptr(), value) }
    }
    fn read(&self, name: &CStr) -> Option<u32> {
        let mut value = 0;
        let code = unsafe {
            call!(
                self.0,
                12,
                fn(*const c_char, *mut u32) -> u32,
                name.as_ptr(),
                &mut value
            )
        };
        (code == DONE).then_some(value)
    }
}

type Give = unsafe extern "system" fn(*mut Raw) -> u32;
type Create = unsafe extern "system" fn(Raw, u32, Raw, *mut Raw) -> u32;
type Evaluate = unsafe extern "system" fn(Raw, Raw, Raw, *const c_void) -> u32;
type Release = unsafe extern "system" fn(Raw) -> u32;
type Advise = unsafe extern "system" fn(Raw) -> u32;

trait Screen {
    fn upload(&mut self, image: &Image);
    fn textures(&self) -> [Raw; 4];
    fn target(&self) -> Raw;
    fn submit(&mut self);
    fn pixels(&mut self) -> Vec<u8>;
}

pub fn play() -> i32 {
    let arguments: Vec<String> = std::env::args().collect();
    let [_, library, version, rest @ ..] = &arguments[..] else {
        eprintln!("game.exe <nvngx.dll> <12 or 11> [images]");
        return 2;
    };
    let images: usize = rest
        .first()
        .and_then(|text| text.parse().ok())
        .unwrap_or(24);
    let mut screen: Box<dyn Screen> = match version.as_str() {
        "11" => Box::new(eleven::Eleven::new()),
        _ => Box::new(twelve::Twelve::new()),
    };
    let name = |end: &str| find(library, &format!("NVSDK_NGX_D3D{version}_{end}"));
    unsafe {
        let mut object = ptr::null_mut();
        assert_eq!(
            transmute::<*const c_void, Give>(name("GetCapabilityParameters"))(&mut object),
            DONE
        );
        let known = Parameters(object);
        assert_eq!(known.read(c"SuperSampling.Available"), Some(1));
        let mut advise = 0usize;
        call!(
            object,
            8,
            fn(*const c_char, *mut usize) -> u32,
            c"DLSSOptimalSettingsCallback".as_ptr(),
            &mut advise
        );
        known.whole(c"Width", SHOWN.0 as u32);
        known.whole(c"Height", SHOWN.1 as u32);
        known.whole(c"PerfQualityValue", 0);
        assert_eq!(transmute::<usize, Advise>(advise)(object), DONE);
        assert_eq!(known.read(c"OutWidth"), Some(DRAWN.0 as u32));

        let mut object = ptr::null_mut();
        assert_eq!(
            transmute::<*const c_void, Give>(name("AllocateParameters"))(&mut object),
            DONE
        );
        let values = Parameters(object);
        for (name, value) in [
            (c"Width", DRAWN.0),
            (c"Height", DRAWN.1),
            (c"OutWidth", SHOWN.0),
            (c"OutHeight", SHOWN.1),
            (c"DLSS.Feature.Create.Flags", 2),
        ] {
            values.whole(name, value as u32);
        }
        let mut feature = ptr::null_mut();
        let code = transmute::<*const c_void, Create>(name("CreateFeature"))(
            screen.target(),
            1,
            object,
            &mut feature,
        );
        assert_eq!(code, DONE, "{code:#x}");
        screen.submit();
        let evaluate = transmute::<*const c_void, Evaluate>(name("EvaluateFeature"));
        let mut next = 0;
        let mut enlarge = |screen: &mut dyn Screen| {
            let drawn = draw(next);
            screen.upload(&drawn);
            let [color, depth, motion, output] = screen.textures();
            values.address(c"Color", color);
            values.address(c"Depth", depth);
            values.address(c"MotionVectors", motion);
            values.address(c"Output", output);
            values.real(c"Jitter.Offset.X", drawn.jitter.0);
            values.real(c"Jitter.Offset.Y", drawn.jitter.1);
            values.real(c"MV.Scale.X", 1.0);
            values.real(c"MV.Scale.Y", 1.0);
            values.whole(c"Reset", 0);
            let start = Instant::now();
            let code = evaluate(screen.target(), feature, object, ptr::null());
            let waited = start.elapsed();
            assert_eq!(code, DONE, "{code:#x}");
            screen.submit();
            next += 1;
            (next - 1, drawn, waited)
        };
        let mut is_good = true;
        let measure = |screen: &mut dyn Screen, what: &str, (image, drawn): (usize, Image)| {
            let pixels = screen.pixels();
            let read = |x: usize, y: usize| {
                let place = (y * SHOWN.0 + x) * 8;
                [0, 2, 4].map(|part| {
                    whole(u16::from_le_bytes([
                        pixels[place + part],
                        pixels[place + part + 1],
                    ]))
                })
            };
            let made = likeness(read, image);
            let usual = likeness(|x, y| stretched(&drawn, x, y), image);
            println!("Direct3D {version}{what}: {made:.2} dB, stretched {usual:.2} dB");
            made > usual + 1.5
        };
        let last = (0..images).map(|_| enlarge(&mut *screen)).last();
        let last = last.map(|(image, drawn, _)| (image, drawn));
        is_good &= measure(&mut *screen, "", last.unwrap());
        let changes = std::env::var("GAME_CHANGES").unwrap_or_default();
        for choice in changes.split(',').filter(|choice| !choice.is_empty()) {
            std::fs::write(CHOICE, choice).unwrap();
            let start = Instant::now();
            let mut longest = Duration::ZERO;
            let state = loop {
                longest = longest.max(enlarge(&mut *screen).2);
                std::thread::sleep(Duration::from_millis(16));
                let state = std::fs::read_to_string(STATE).unwrap_or_default();
                if state.starts_with(&format!("{choice} ")) {
                    break state;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(60),
                    "{choice}: {state}"
                );
            };
            println!(
                "{choice} asked: {state} after {:.1?}, longest wait of the game {longest:.1?}",
                start.elapsed()
            );
            let last = (0..images).map(|_| enlarge(&mut *screen)).last();
            let last = last.map(|(image, drawn, _)| (image, drawn));
            is_good &= measure(&mut *screen, &format!(", {choice}"), last.unwrap());
        }
        let start = Instant::now();
        let mut count = 0;
        while !changes.is_empty() && (start.elapsed() < Duration::from_secs(7) || count < 70) {
            enlarge(&mut *screen);
            count += 1;
        }
        assert_eq!(
            transmute::<*const c_void, Release>(name("ReleaseFeature"))(feature),
            DONE
        );
        i32::from(!is_good)
    }
}

#[path = "windows/eleven.rs"]
mod eleven;
#[path = "windows/twelve.rs"]
mod twelve;

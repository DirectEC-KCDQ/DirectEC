// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Images enlarged by a real driver, compared with those drawn at once in the right size.

mod bench;

use ash::vk;
use bench::{bytes, hash, keep_picture, landscape, likeness};
use bench::{Color, Exchange, Gpu, FORMAT, IDLE, ONE_AT_A_TIME};
use directec_optiframegen::{Enlarger, Enlarging, INPUT, OUTPUT};

const SMALL: vk::Extent2D = vk::Extent2D {
    width: 427,
    height: 240,
};
const LARGE: vk::Extent2D = vk::Extent2D {
    width: 640,
    height: 360,
};

/// What is at a place, in pixels of the large image.
type Scene = fn(f32, f32) -> Color;

fn nature(x: f32, y: f32) -> Color {
    landscape(x, y, 9)
}

/// Shapes with clean edges in all directions, as in most games.
fn shapes(x: f32, y: f32) -> Color {
    let mut color = [0.25, 0.3, 0.4];
    for index in 0..40 {
        let at = |seed| hash(index, 0, seed);
        let (left, top) = (x - 640.0 * at(1), y - 360.0 * at(2));
        let (sin, cos) = (at(3) * 6.3).sin_cos();
        let (along, across) = (cos * left + sin * top, cos * top - sin * left);
        let is_in = match index % 3 {
            0 => left.hypot(top) < 8.0 + 30.0 * at(4),
            1 => along.abs() < 60.0 && across.abs() < 1.0 + 6.0 * at(4),
            _ => along.abs() < 30.0 * at(4) + 6.0 && across.abs() < 20.0,
        };
        if is_in {
            color = [at(5), at(6), at(7)];
        }
    }
    color
}

/// Each pixel is the mean of what it covers, as with antialiasing.
fn draw(scene: Scene, size: vk::Extent2D) -> Vec<u8> {
    let scale = LARGE.width as f32 / size.width as f32;
    let mut pixels = Vec::with_capacity(bytes(size));
    for y in 0..size.height {
        for x in 0..size.width {
            let mut sum = [0.0; 3];
            for index in 0..16 {
                let (dx, dy) = (
                    (index % 4) as f32 / 4.0 + 0.125,
                    (index / 4) as f32 / 4.0 + 0.125,
                );
                let color = scene((x as f32 + dx) * scale, (y as f32 + dy) * scale);
                for (sum, value) in sum.iter_mut().zip(color) {
                    *sum += value / 16.0;
                }
            }
            pixels.extend(sum.map(|value: f32| (value * 255.0 + 0.5) as u8));
            pixels.push(255);
        }
    }
    pixels
}

/// What the display of a phone does by itself.
fn stretch(small: &[u8]) -> Vec<u8> {
    let (width, height) = (SMALL.width as usize, SMALL.height as usize);
    let mut pixels = Vec::with_capacity(bytes(LARGE));
    for y in 0..LARGE.height {
        for x in 0..LARGE.width {
            let place = |at: u32, large: u32, small: usize| {
                let at = (at as f32 + 0.5) * small as f32 / large as f32 - 0.5;
                let at = at.clamp(0.0, small as f32 - 1.0);
                (at as usize, (at as usize + 1).min(small - 1), at.fract())
            };
            let (left, right, u) = place(x, LARGE.width, width);
            let (top, bottom, v) = place(y, LARGE.height, height);
            for channel in 0..4 {
                let at = |x, y| f32::from(small[(y * width + x) * 4 + channel]);
                let up = at(left, top) * (1.0 - u) + at(right, top) * u;
                let down = at(left, bottom) * (1.0 - u) + at(right, bottom) * u;
                pixels.push((up * (1.0 - v) + down * v + 0.5) as u8);
            }
        }
    }
    pixels
}

fn enlarge(gpu: &Gpu, small: &[u8], sharpness: f32) -> Vec<u8> {
    let (input, input_memory) = gpu.image(SMALL, vk::ImageUsageFlags::TRANSFER_DST | INPUT);
    let (output, output_memory) = gpu.image(LARGE, vk::ImageUsageFlags::TRANSFER_SRC | OUTPUT);
    let exchange = Exchange::new(gpu, bytes(LARGE));
    exchange.upload(input, SMALL, small);
    let setup = Enlarging {
        format: FORMAT,
        inputs: &[input],
        size: SMALL,
        own: 1,
        outputs: &[output],
        output_size: LARGE,
        idle: IDLE,
    };
    // SAFETY: the images are those of the device, destroyed last, and `run` waits for the
    // end.
    let enlarger = unsafe { Enlarger::new(&gpu.device, gpu.memory, &setup) }.unwrap();
    assert_eq!(enlarger.own().len(), 1);
    // SAFETY: as above.
    gpu.run(|commands| unsafe { enlarger.record(commands, 0, 0, sharpness) });
    let result = exchange.download(output, LARGE);
    drop(enlarger);
    gpu.destroy(input, input_memory);
    gpu.destroy(output, output_memory);
    result
}

#[test]
fn enlarged_images_are_closer_to_large_ones_than_stretched_ones() {
    let _guard = ONE_AT_A_TIME.lock();
    let Some(gpu) = Gpu::new() else { return };
    for (name, scene) in [("nature", nature as Scene), ("shapes", shapes)] {
        let (small, right) = (draw(scene, SMALL), draw(scene, LARGE));
        let measure = |image: &[u8]| likeness(image, &right, LARGE.width as usize, |_, _| true);
        let stretched = stretch(&small);
        keep_picture(&format!("{name}-right"), &right, LARGE);
        keep_picture(&format!("{name}-stretched"), &stretched, LARGE);
        let usual = measure(&stretched);
        let mut results = Vec::new();
        for sharpness in [0.0, 0.3, 1.0] {
            let made = enlarge(&gpu, &small, sharpness);
            keep_picture(&format!("{name}-{sharpness}"), &made, LARGE);
            let found = measure(&made);
            eprintln!("{name}, sharpness {sharpness}: {found:.1} dB, stretched {usual:.1} dB");
            results.push(found);
        }
        assert!(results[0] > usual + 1.0, "{name}");
        // More than the original has is a matter of taste, but edges gain from it.
        assert!(name != "shapes" || results[1] > usual + 1.0);
    }
}

#[test]
fn a_plain_area_stays_plain() {
    let _guard = ONE_AT_A_TIME.lock();
    let Some(gpu) = Gpu::new() else { return };
    let small = [90, 140, 200, 255].repeat((SMALL.width * SMALL.height) as usize);
    let made = enlarge(&gpu, &small, 1.0);
    assert!(made == [90, 140, 200, 255].repeat((LARGE.width * LARGE.height) as usize));
}

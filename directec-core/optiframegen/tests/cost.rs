// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod bench;

use ash::vk;
use bench::{bytes, followed, landscape, Exchange, Gpu, FORMAT, IDLE, ONE_AT_A_TIME};
use directec_optiframegen::{Generator, Motion, Setup, Turn, INPUT, OUTPUT};
use std::time::Instant;

const TURNS: usize = 60;

fn measure(gpu: &Gpu, size: vk::Extent2D, wanted: usize, has_npu: bool) -> f64 {
    let way = followed(size);
    let small = way.size;
    let motion = Motion {
        x: -9.0 * small.width as f32 / size.width as f32,
        ..Default::default()
    };
    let motions = vec![motion; small.blocks().texels()];
    let with = Turn {
        index: 0,
        follow: has_npu.then_some(0),
        motions: has_npu.then_some(&motions),
    };
    let usage = vk::ImageUsageFlags::TRANSFER_DST | INPUT;
    let inputs = [0; 2].map(|_| gpu.image(size, usage));
    let outputs: Vec<_> = (0..wanted.max(1))
        .map(|_| gpu.image(size, OUTPUT))
        .collect();
    let exchange = Exchange::new(gpu, bytes(size));
    for (turn, (image, _)) in inputs.iter().enumerate() {
        let mut pixels = Vec::with_capacity(bytes(size));
        for y in 0..size.height {
            for x in 0..size.width {
                let color = landscape(x as f32 + 9.0 * turn as f32, y as f32, 3);
                pixels.extend(color.map(|value| (value * 255.0) as u8));
                pixels.push(255);
            }
        }
        exchange.upload(*image, size, &pixels);
    }
    let setup = Setup {
        format: FORMAT,
        size,
        inputs: &inputs.map(|(image, _)| image),
        outputs: &outputs.iter().map(|&(image, _)| image).collect::<Vec<_>>(),
        idle: IDLE,
        followed: &[way],
        turns: 1,
    };
    let mut generator = unsafe { Generator::new(&gpu.device, gpu.memory, &setup) }.unwrap();
    let plan: Vec<_> = (0..wanted)
        .map(|index| (index, (index + 1) as f32 / (wanted + 1) as f32))
        .collect();
    let mut least = f64::MAX;
    for _ in 0..4 {
        let start = Instant::now();
        gpu.run(|commands| {
            for turn in 0..TURNS {
                unsafe { generator.record(commands, turn % 2, &plan, &with) };
            }
        });
        least = least.min(start.elapsed().as_secs_f64() * 1000.0 / TURNS as f64);
    }
    drop(generator);
    for (image, memory) in inputs.into_iter().chain(outputs) {
        gpu.destroy(image, memory);
    }
    least
}

#[test]
fn the_time_of_the_images() {
    let _guard = ONE_AT_A_TIME.lock();
    if std::env::var_os("DIRECTEC_COST").is_none() {
        return;
    }
    let Some(gpu) = Gpu::new() else { return };
    for (width, height) in [(1280, 720), (1920, 1080)] {
        let size = vk::Extent2D { width, height };
        for wanted in [0, 1, 2] {
            let [alone, helped] = [false, true].map(|has| measure(&gpu, size, wanted, has));
            eprintln!(
                "{width}x{height}, {wanted} drawn: {alone:.2} ms, {helped:.2} ms with a neural processor"
            );
        }
    }
}

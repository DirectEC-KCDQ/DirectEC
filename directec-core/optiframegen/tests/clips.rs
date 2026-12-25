// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod bench;

use ash::vk;
use bench::{
    bytes, follow_lumas, followed, keep_picture, likeness, Exchange, Gpu, FORMAT, IDLE,
    ONE_AT_A_TIME,
};
use directec_optiframegen::{Generator, Setup, Turn, INPUT, OUTPUT};

const SIZE: vk::Extent2D = vk::Extent2D {
    width: 1280,
    height: 720,
};

fn mix(one: &[u8], other: &[u8]) -> Vec<u8> {
    (one.iter().zip(other))
        .map(|(&a, &b)| u8::midpoint(a, b))
        .collect()
}

fn measure(gpu: &Gpu, name: &str, frames: &[&[u8]], step: usize, has_npu: bool) -> (f64, f64) {
    let usage = vk::ImageUsageFlags::TRANSFER_DST | INPUT;
    let inputs = [0; 3].map(|_| gpu.image(SIZE, usage));
    let output = gpu.image(SIZE, vk::ImageUsageFlags::TRANSFER_SRC | OUTPUT);
    let exchange = Exchange::new(gpu, bytes(SIZE));
    let way = followed(SIZE);
    let setup = Setup {
        format: FORMAT,
        size: SIZE,
        inputs: &inputs.map(|(image, _)| image),
        outputs: &[output.0],
        idle: IDLE,
        followed: &[way],
        turns: 3,
    };
    let mut generator = unsafe { Generator::new(&gpu.device, gpu.memory, &setup) }.unwrap();
    let (mut found, mut mixed, mut count) = (0.0, 0.0, 0.0);
    let mut lumas: Vec<Vec<u8>> = Vec::new();
    for (turn, index) in (0..frames.len()).step_by(2 * step).enumerate() {
        exchange.upload(inputs[turn % 3].0, SIZE, frames[index]);
        let motions = match lumas.as_slice() {
            [.., before, last] if has_npu => Some(follow_lumas(way.size, before, last)),
            _ => None,
        };
        let wanted = [(0, 0.5)];
        let with = Turn {
            index: turn % 3,
            follow: has_npu.then_some(0),
            motions: motions.as_deref(),
        };
        gpu.run(|commands| unsafe { generator.record(commands, turn % 3, &wanted, &with) });
        lumas.push(unsafe { generator.luma(0, turn % 3).read() });
        if turn > 0 {
            let made = exchange.download(output.0, SIZE);
            let right = frames[index - step];
            let width = SIZE.width as usize;
            keep_picture(&format!("{name}-{step}-{turn}"), &made, SIZE);
            found += likeness(&made, right, width, |_, _| true);
            let mean = mix(frames[index - 2 * step], frames[index]);
            mixed += likeness(&mean, right, width, |_, _| true);
            count += 1.0;
        }
    }
    drop(generator);
    for (image, memory) in inputs.into_iter().chain([output]) {
        gpu.destroy(image, memory);
    }
    (found / count, mixed / count)
}

#[test]
fn clips_look_like_the_images_that_were_hidden() {
    let _guard = ONE_AT_A_TIME.lock();
    let Some(folder) = std::env::var_os("DIRECTEC_CLIPS") else {
        return;
    };
    let Some(gpu) = Gpu::new() else { return };
    let mut paths: Vec<_> = (std::fs::read_dir(folder).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "rgba"))
        .collect();
    paths.sort();
    for (step, has_npu) in [1, 2, 4]
        .into_iter()
        .flat_map(|step| [(step, false), (step, true)])
    {
        let (mut all, mut mixes) = (0.0, 0.0);
        for path in &paths {
            let content = std::fs::read(path).unwrap();
            let frames: Vec<_> = content.chunks_exact(bytes(SIZE)).collect();
            let name = path.file_stem().unwrap().to_string_lossy();
            let (found, mix) = measure(&gpu, &name, &frames, step, has_npu);
            eprintln!("{name}, {step} between: {found:.2} dB, a mix {mix:.2} dB");
            all += found / paths.len() as f64;
            mixes += mix / paths.len() as f64;
        }
        let who = if has_npu { ", neural processor" } else { "" };
        eprintln!("all, {step} between{who}: {all:.2} dB, a mix {mixes:.2} dB");
        assert!(all > mixes);
    }
}

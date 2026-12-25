// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod bench;

use ash::vk;
use bench::{
    bytes, follow_lumas, followed, followed_at, hash, keep_picture, landscape, Color, Exchange,
    Gpu, FORMAT, IDLE, ONE_AT_A_TIME,
};
use directec_optiframegen::{Followed, Generator, Setup, Turn, INPUT, OUTPUT};

const WIDTH: usize = 640;
const HEIGHT: usize = 360;
const SIZE: vk::Extent2D = vk::Extent2D {
    width: WIDTH as u32,
    height: HEIGHT as u32,
};

type Scene = fn(f32, f32, f32) -> Color;

fn slow(x: f32, y: f32, time: f32) -> Color {
    landscape(x + 7.0 * time, y + 3.0 * time, 1)
}

fn fast(x: f32, y: f32, time: f32) -> Color {
    landscape(x - 58.0 * time, y + 21.0 * time, 1)
}

fn turning(x: f32, y: f32, time: f32) -> Color {
    let (x, y) = (x - 320.0, y - 180.0);
    let (sin, cos) = (0.05 * time).sin_cos();
    let zoom = 1.0 - 0.05 * time;
    landscape(zoom * (cos * x - sin * y), zoom * (sin * x + cos * y), 1)
}

fn character(x: f32, y: f32, time: f32) -> Color {
    let (left, top) = (x - 250.0 - 26.0 * time, y - 180.0);
    if (left / 45.0).powi(2) + (top / 90.0).powi(2) < 1.0 {
        let [r, g, b] = landscape(left, top, 77);
        return [0.4 + 0.6 * b, 0.5 * r, 0.2 * g];
    }
    slow(x, y, time)
}

fn interface(x: f32, y: f32, time: f32) -> Color {
    if is_text(x, y) {
        return [0.95, 0.95, 0.9];
    }
    landscape(x - 24.0 * time, y, 1)
}

fn is_text(x: f32, y: f32) -> bool {
    let (column, row) = ((x / 3.0) as i32, (y / 3.0) as i32);
    (40.0..220.0).contains(&x) && (30.0..60.0).contains(&y) && hash(column, row, 5) > 0.5
}

fn cut(x: f32, y: f32, time: f32) -> Color {
    if time < 0.5 {
        landscape(x, y, 1)
    } else {
        landscape(x, y, 500)
    }
}

fn draw(scene: Scene, time: f32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(WIDTH * HEIGHT * 4);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let color = scene(x as f32 + 0.5, y as f32 + 0.5, time);
            pixels.extend(color.map(|value| (value * 255.0 + 0.5) as u8));
            pixels.push(255);
        }
    }
    pixels
}

fn likeness(one: &[u8], other: &[u8], within: impl Fn(f32, f32) -> bool) -> f64 {
    bench::likeness(one, other, WIDTH, within)
}

fn generate(gpu: &Gpu, before: &[u8], after: &[u8], times: &[f32]) -> Vec<Vec<u8>> {
    generate_after(gpu, &[before, after], times, followed(SIZE))
}

fn generate_after(gpu: &Gpu, images: &[&[u8]], times: &[f32], way: Followed) -> Vec<Vec<u8>> {
    let usage = vk::ImageUsageFlags::TRANSFER_DST | INPUT;
    let inputs: Vec<_> = images.iter().map(|_| gpu.image(SIZE, usage)).collect();
    let outputs: Vec<_> = (times.iter())
        .map(|_| gpu.image(SIZE, vk::ImageUsageFlags::TRANSFER_SRC | OUTPUT))
        .collect();
    let exchange = Exchange::new(gpu, bytes(SIZE));
    let handles = |list: &[(vk::Image, _)]| list.iter().map(|&(image, _)| image).collect();
    let (all_inputs, all_outputs): (Vec<_>, Vec<_>) = (handles(&inputs), handles(&outputs));
    let setup = Setup {
        format: FORMAT,
        size: SIZE,
        inputs: &all_inputs,
        outputs: &all_outputs,
        idle: IDLE,
        followed: &[way],
        turns: images.len(),
    };
    let mut generator = unsafe { Generator::new(&gpu.device, gpu.memory, &setup) }.unwrap();
    let mut lumas: Vec<Vec<u8>> = Vec::new();
    for (index, pixels) in images.iter().enumerate() {
        exchange.upload(inputs[index].0, SIZE, pixels);
        let wanted: Vec<_> = times.iter().copied().enumerate().collect();
        assert_eq!(generator.is_ready(), index > 0);
        let motions = match lumas.as_slice() {
            [.., before, last] => Some(follow_lumas(way.size, before, last)),
            _ => None,
        };
        let turn = Turn {
            index,
            follow: (images.len() > 2).then_some(0),
            motions: motions.as_deref(),
        };
        gpu.run(|commands| unsafe { generator.record(commands, index, &wanted, &turn) });
        lumas.push(unsafe { generator.luma(0, index).read() });
    }
    let results = (outputs.iter())
        .map(|&(image, _)| exchange.download(image, SIZE))
        .collect();
    drop(generator);
    for (image, memory) in inputs.into_iter().chain(outputs) {
        gpu.destroy(image, memory);
    }
    results
}

fn measure(gpu: &Gpu, name: &str, scene: Scene, time: f32, flow: Option<f32>) -> (f64, f64) {
    let (before, after, right) = (draw(scene, 0.0), draw(scene, 1.0), draw(scene, time));
    let earlier = flow.map(|_| draw(scene, -1.0));
    let images: Vec<&[u8]> = (earlier.iter().map(Vec::as_slice))
        .chain([before.as_slice(), &after])
        .collect();
    let way = flow.map_or_else(|| followed(SIZE), |flow| followed_at(SIZE, flow));
    let made = generate_after(gpu, &images, &[time], way).remove(0);
    let mixed: Vec<u8> = (before.iter().zip(&after))
        .map(|(&a, &b)| (f32::from(a) * (1.0 - time) + f32::from(b) * time) as u8)
        .collect();
    keep_picture(&format!("{name}-{time:.2}"), &made, SIZE);
    let inside = |x: f32, y: f32| {
        (60.0..WIDTH as f32 - 60.0).contains(&x) && (40.0..HEIGHT as f32 - 40.0).contains(&y)
    };
    let found = likeness(&made, &right, inside);
    let mix = likeness(&mixed, &right, inside);
    eprintln!("{name} at {time:.2}: {found:.1} dB, a mix {mix:.1} dB, neural processor: {flow:?}");
    (found, mix)
}

#[test]
fn generated_images_look_like_those_of_the_game() {
    let _guard = ONE_AT_A_TIME.lock();
    let Some(gpu) = Gpu::new() else { return };
    let scenes: [(&str, Scene, f64); 5] = [
        ("slow", slow, 38.0),
        ("fast", fast, 36.0),
        ("turning", turning, 36.0),
        ("character", character, 30.0),
        ("interface", interface, 28.0),
    ];
    let mut bad = Vec::new();
    for (name, scene, least) in scenes {
        for flow in [None, Some(0.2), Some(0.6), Some(0.8)] {
            let (least, gain) = match flow {
                Some(0.2) => (least - 2.0, 4.0),
                _ => (least, 6.0),
            };
            for time in [0.5, 1.0 / 3.0] {
                let (found, mix) = measure(&gpu, name, scene, time, flow);
                if found < least || found < mix + gain {
                    bad.push((name, time, flow, found, mix));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn texts_that_do_not_move_stay_sharp() {
    let _guard = ONE_AT_A_TIME.lock();
    let Some(gpu) = Gpu::new() else { return };
    let (before, after) = (draw(interface, 0.0), draw(interface, 1.0));
    let made = generate(&gpu, &before, &after, &[0.5]).remove(0);
    let text = likeness(&made, &draw(interface, 0.5), is_text);
    eprintln!("texts: {text:.1} dB");
    assert!(text > 30.0, "{text}");
}

#[test]
fn an_image_that_does_not_change_is_kept_as_it_is() {
    let _guard = ONE_AT_A_TIME.lock();
    let Some(gpu) = Gpu::new() else { return };
    let still = draw(character, 0.0);
    for made in generate(&gpu, &still, &still, &[0.25, 0.5, 0.75]) {
        assert!(made == still);
    }
}

#[test]
fn two_scenes_are_never_mixed() {
    let _guard = ONE_AT_A_TIME.lock();
    let Some(gpu) = Gpu::new() else { return };
    let (before, after) = (draw(cut, 0.0), draw(cut, 1.0));
    let made = generate(&gpu, &before, &after, &[0.25, 0.75]);
    for (made, scene) in made.iter().zip([&before, &after]) {
        let found = likeness(made, scene, |_, _| true);
        eprintln!("cut: {found:.1} dB");
        assert!(found > 35.0, "{found}");
    }
}

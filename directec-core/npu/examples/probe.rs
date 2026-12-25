// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[cfg(target_os = "android")]
fn main() {
    use directec_npu::follow::Reference;
    use directec_npu::{follow, searches, size_for, Engine, Processor};
    use std::time::{Duration, Instant};

    struct Timed(Processor, Duration);
    impl Engine for Timed {
        fn costs(&mut self, level: usize, here: &[u8], there: &[u8]) -> Result<Vec<u8>, String> {
            let start = Instant::now();
            let costs = self.0.costs(level, here, there);
            self.1 += start.elapsed();
            costs
        }
    }

    println!("neural processor: {}", directec_npu::is_there());
    let flows: Vec<f32> = (std::env::args().skip(1))
        .filter_map(|text| text.parse().ok())
        .collect();
    let flows = if flows.is_empty() {
        vec![0.2, 0.6, 0.8]
    } else {
        flows
    };
    for flow in flows {
        let size = size_for(1280, 720, flow);
        let searches = searches(size);
        let picture = |left: f64, top: f64| -> Vec<u8> {
            let value = |x: f64, y: f64| {
                let wave = (x * 0.13 + (y * 0.07).sin() * 3.0).sin()
                    + (y * 0.11 + (x * 0.05).cos() * 4.0).sin();
                ((wave + 2.5) * 50.0) as u8
            };
            let rows = 0..size.height;
            rows.flat_map(|y| (0..size.width).map(move |x| value(x as f64 - left, y as f64 - top)))
                .collect()
        };
        let (here, there) = (picture(0.0, 0.0), picture(9.0, -5.0));
        let start = Instant::now();
        let mut processor = match Processor::new(&searches) {
            Ok(processor) => processor,
            Err(error) => {
                println!("{flow}: {error}");
                continue;
            }
        };
        let built = start.elapsed();
        let mut each = [Duration::MAX; 3];
        for (level, search) in searches.iter().enumerate() {
            let content = vec![90u8; search.size.texels()];
            for _ in 0..20 {
                let start = Instant::now();
                if let Err(error) = processor.costs(level, &content, &content) {
                    println!("{flow}, {level}: {error}");
                    return;
                }
                each[level] = each[level].min(start.elapsed());
            }
        }
        let mut processor = Timed(processor, Duration::ZERO);
        let mut times = Vec::new();
        let mut found = Vec::new();
        for _ in 0..180 {
            let start = Instant::now();
            match follow(&mut processor, &searches, &here, &there) {
                Ok(motions) => found = motions,
                Err(error) => {
                    println!("{flow}: {error}");
                    return;
                }
            }
            times.push(start.elapsed());
            std::thread::sleep(Duration::from_millis(16).saturating_sub(start.elapsed()));
        }
        times.sort();
        let expected =
            follow(&mut Reference(searches), &searches, &here, &there).unwrap_or_default();
        let near = found.iter().zip(&expected);
        let near = near
            .filter(|(a, b)| (a.x - b.x).hypot(a.y - b.y) < 0.5)
            .count();
        println!(
            "{flow}: {}x{}, built in {built:?}, median {:?}, 99 % under {:?}, of which {:?} on the processor, each search {each:?}, {near} of {} blocks as expected",
            size.width, size.height, times[times.len() / 2], times[times.len() * 99 / 100], processor.1 / times.len() as u32, expected.len()
        );
    }
}

#[cfg(not(target_os = "android"))]
fn main() {
    println!("neural processor: {}", directec_npu::is_there());
}

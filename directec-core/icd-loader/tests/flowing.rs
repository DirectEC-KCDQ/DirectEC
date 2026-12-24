// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(target_os = "linux")]

mod game;

use ash::vk;
use directec_compositor::server::Frame;
use game::*;
use std::time::{Duration, Instant};

const REFRESH: u64 = 6_944_444;
const PACE: Duration = Duration::from_micros(26_300);

#[test]
fn a_game_at_any_rate_fills_the_monitor() {
    std::env::set_var("DIRECTEC_FRAMEGEN", "0");
    let game = Game::new();
    let swapchain = game.swapchain(vk::PresentModeKHR::IMMEDIATE, vk::SwapchainKHR::null());
    let mut shown: Vec<u64> = Vec::new();
    let start = Instant::now();
    for id in 1..=40 {
        let index = game.acquire(swapchain, u64::MAX).unwrap();
        std::thread::sleep((start + PACE * id as u32).saturating_duration_since(Instant::now()));
        assert_eq!(game.present(swapchain, index, id), vk::Result::SUCCESS);
        let mut frames: Vec<Frame<u8>> = vec![game.session.frame()];
        std::thread::sleep(Duration::from_millis(5));
        frames.extend(
            game.session
                .run(|server| std::mem::take(&mut server.presenter().frames)),
        );
        for frame in &frames {
            let (surface, commit) = (frame.surface, frame.commit);
            let time = frame.target_time.unwrap();
            shown.push(time);
            game.session.run(move |server| {
                server.retired(surface, Some(fence("scan-out")));
                server.presented(surface, commit, time + REFRESH / 2);
            });
        }
        assert_eq!(game.wait(swapchain, id, SECOND), vk::Result::SUCCESS);
    }
    let settled = &shown[shown.len() / 2..];
    let gaps: Vec<_> = (settled.windows(2))
        .map(|pair| pair[1].saturating_sub(pair[0]))
        .collect();
    assert!(gaps.iter().all(|&gap| gap > REFRESH / 2), "{gaps:?}");
    let filled = gaps.iter().filter(|&&gap| gap < REFRESH * 3 / 2).count();
    assert!(filled * 10 > gaps.len() * 8, "{gaps:?}");
    assert!(shown.len() > 40 * 3, "{}", shown.len());
    game.destroy_swapchain(swapchain);
    game.finish();
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(target_os = "linux")]

mod game;

use ash::vk;
use game::*;
use std::time::{Duration, Instant};

#[test]
fn generated_images_never_slow_a_game_down() {
    const FRAMES: u64 = 120;
    let pause = Duration::from_millis(2);
    std::env::set_var("DIRECTEC_FRAMEGEN", "2");
    let game = Game::new();
    game.session
        .run(|server| server.presenter().is_still = true);
    let swapchain = game.swapchain(vk::PresentModeKHR::FIFO, vk::SwapchainKHR::null());
    game.session.run(|server| server.take_made());
    let start = Instant::now();
    for id in 1..=FRAMES {
        let index = game.acquire(swapchain, SECOND.as_nanos() as u64).unwrap();
        assert_eq!(game.present(swapchain, index, id), vk::Result::SUCCESS);
        assert_eq!(
            game.wait(swapchain, id, Duration::ZERO),
            vk::Result::SUCCESS
        );
        std::thread::sleep(pause);
    }
    let took = start.elapsed();
    assert!(took < Duration::from_millis(1_200), "{took:?}");
    std::thread::sleep(Duration::from_millis(20));
    let made = game.session.run(|server| server.take_made()).len() as u64;
    assert_eq!(made, 2 * FRAMES - 1);

    game.session.run(|server| {
        server.presenter().frames.clear();
        server.presenter().is_still = false;
    });
    let last = game.session.frame();
    assert_eq!(u64::from(last.commit), 2 * FRAMES - 1);
    assert_eq!(last.target_time, None);
    game.destroy_swapchain(swapchain);
    game.finish();
}

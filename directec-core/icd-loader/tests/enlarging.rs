// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! A game that draws in less than the size of the screen, through the real compositor.
#![cfg(target_os = "linux")]

mod game;

use ash::vk;
use game::*;

#[test]
fn images_are_displayed_in_the_size_of_the_screen() {
    std::env::set_var("DIRECTEC_UPSCALER", "spatial");
    std::env::set_var("DIRECTEC_SHARPNESS", "30");
    std::env::set_var("DIRECTEC_PANEL", "1600x720");
    let game = Game::new();
    // 640 x 360 on a monitor of 1920 x 1080: it covers it.
    let swapchain = game.swapchain(vk::PresentModeKHR::FIFO, vk::SwapchainKHR::null());
    let sizes = |game: &Game| game.session.run(|server| server.presenter().sizes.clone());
    for id in 1..=5 {
        let index = game.acquire(swapchain, u64::MAX).unwrap();
        assert_eq!(game.present(swapchain, index, id), vk::Result::SUCCESS);
        let frame = game.session.frame();
        assert_eq!(read(frame.acquire.unwrap()), "rendered");
        let (surface, commit) = (frame.surface, frame.commit);
        let time = frame.target_time.unwrap_or(1);
        game.session.run(move |server| {
            server.presented(surface, commit, time);
        });
        assert_eq!(game.wait(swapchain, id, SECOND), vk::Result::SUCCESS);
        // The display still reads the image, but the game has all of its own.
        if id == 1 {
            let free: Vec<_> = (0..3).map(|_| game.acquire(swapchain, 0)).collect();
            assert!(free.iter().all(Result::is_ok), "{free:?}");
            for index in free.into_iter().flatten() {
                assert_eq!(game.present(swapchain, index, 0), vk::Result::SUCCESS);
                game.session.frame();
                game.session
                    .run(move |server| server.retired(surface, Some(fence("scan-out"))));
            }
        }
        game.session
            .run(move |server| server.retired(surface, Some(fence("scan-out"))));
    }
    let sizes = sizes(&game);
    assert!(sizes.contains(&(1280, 720)), "{sizes:?}");
    // One pass for each image.
    assert_eq!(calls(|calls| calls.draws), 5 + 3);
    game.destroy_swapchain(swapchain);
    game.finish();
}

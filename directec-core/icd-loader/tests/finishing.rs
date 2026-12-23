// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Generated images between those of a game, through the real compositor.
#![cfg(target_os = "linux")]

mod game;

use ash::vk;
use directec_compositor::server::Frame;
use game::*;
use std::time::Duration;

fn frames(game: &Game) -> Vec<Frame<u8>> {
    // Both images of a frame are there once the last one is.
    let mut frames = vec![game.session.frame()];
    std::thread::sleep(Duration::from_millis(5));
    frames.extend(
        game.session
            .run(|server| std::mem::take(&mut server.presenter().frames)),
    );
    frames
}

#[test]
fn images_are_displayed_between_those_of_the_game() {
    std::env::set_var("DIRECTEC_FRAMEGEN", "2");
    // Half of it for the game, a quarter of what the monitor displays.
    std::env::set_var("DIRECTEC_FPS_CAP", "72");
    let game = Game::new();
    let swapchain = game.swapchain(vk::PresentModeKHR::IMMEDIATE, vk::SwapchainKHR::null());
    let mut shown = Vec::new();
    for id in 1..=4 {
        let index = game.acquire(swapchain, u64::MAX).unwrap();
        assert_eq!(game.present(swapchain, index, id), vk::Result::SUCCESS);
        let frames = frames(&game);
        // There is nothing before the first one.
        assert_eq!(frames.len(), if id == 1 { 1 } else { 2 });
        for frame in &frames {
            assert_eq!(
                read(frame.acquire.as_ref().unwrap().try_clone().unwrap()),
                "rendered"
            );
        }
        let surface = frames[0].surface;
        let last = frames.last().unwrap().commit;
        shown.extend(frames.iter().map(|frame| frame.target_time.unwrap()));
        for _ in &frames {
            game.session
                .run(move |server| server.retired(surface, Some(fence("scan-out"))));
        }
        let time = *shown.last().unwrap();
        game.session
            .run(move |server| server.presented(surface, last, time));
        assert_eq!(game.wait(swapchain, id, SECOND), vk::Result::SUCCESS);
    }
    // Never two images for the same refresh of the monitor.
    let gaps = shown.windows(2).map(|pair| pair[1].saturating_sub(pair[0]));
    assert!(gaps.min() > Some(6_000_000), "{shown:?}");
    // Reading an image takes a few passes, generating one many more.
    assert!(calls(|calls| calls.draws) > 3 * 10);
    game.destroy_swapchain(swapchain);
    game.finish();
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The player changes what is added to the images while a game runs.
#![cfg(target_os = "linux")]

mod game;

use ash::vk;
use directec_compositor::server::Finishing;
use game::*;
use std::time::Duration;

/// Draws one image. Returns how many were displayed, and the size of the last one.
fn draw(game: &Game, swapchain: vk::SwapchainKHR) -> Result<(usize, (i32, i32)), vk::Result> {
    let index = game.acquire(swapchain, u64::MAX)?;
    assert_eq!(game.present(swapchain, index, 0), vk::Result::SUCCESS);
    let first = game.session.frame();
    std::thread::sleep(Duration::from_millis(5));
    let surface = first.surface;
    let mut frames = vec![first];
    frames.extend(
        game.session
            .run(|server| std::mem::take(&mut server.presenter().frames)),
    );
    let count = frames.len();
    let last = frames.pop().unwrap();
    let (commit, time) = (last.commit, last.target_time.unwrap());
    game.session
        .run(move |server| server.presented(surface, commit, time));
    for _ in 0..count {
        game.session
            .run(move |server| server.retired(surface, Some(fence("scan-out"))));
    }
    let sizes = game.session.run(|server| server.presenter().sizes.clone());
    Ok((count, *sizes.last().unwrap()))
}

#[test]
fn the_player_switches_while_the_game_runs() {
    // Nothing is added at first. The game leaves room for images between its own.
    std::env::set_var("DIRECTEC_FPS_CAP", "36");
    std::env::set_var("DIRECTEC_PANEL", "1600x720");
    let game = Game::new();
    let choose = |images, sharpness| {
        let finishing = Finishing { images, sharpness };
        game.session
            .run(move |server| server.finish_images(finishing));
    };
    let mode = vk::PresentModeKHR::IMMEDIATE;
    let mut swapchain = game.swapchain(mode, vk::SwapchainKHR::null());
    let mut replace = |swapchain: &mut vk::SwapchainKHR| {
        // The message crosses two threads: a few images may still leave without it.
        let end = (0..1000).find_map(|_| draw(&game, *swapchain).err());
        assert_eq!(end, Some(vk::Result::ERROR_OUT_OF_DATE_KHR));
        let old = *swapchain;
        *swapchain = game.swapchain(mode, old);
        game.destroy_swapchain(old);
    };
    assert_eq!(draw(&game, swapchain).unwrap().0, 1);

    choose(2, None);
    replace(&mut swapchain);
    let shown: Vec<_> = (0..4).map(|_| draw(&game, swapchain).unwrap().0).collect();
    // There is nothing before the first one.
    assert_eq!(shown, [1, 2, 2, 2]);

    choose(1, Some(30));
    replace(&mut swapchain);
    assert_eq!(draw(&game, swapchain).unwrap(), (1, (1280, 720)));

    // A game that does not replace its images keeps them, and is told only once.
    choose(1, None);
    let end = (0..1000).find_map(|_| draw(&game, swapchain).err());
    assert_eq!(end, Some(vk::Result::ERROR_OUT_OF_DATE_KHR));
    assert_eq!(draw(&game, swapchain).unwrap(), (1, (1280, 720)));

    game.destroy_swapchain(swapchain);
    game.finish();
}

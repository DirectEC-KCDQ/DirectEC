// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(target_os = "linux")]

mod game;

use ash::vk;
use directec_compositor::server::Finishing;
use game::*;
use std::time::Duration;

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
    std::env::set_var("DIRECTEC_FPS_CAP", "36");
    std::env::set_var("DIRECTEC_PANEL", "1600x720");
    let game = Game::new();
    let choose = |images, flow| {
        let finishing = Finishing { images, flow };
        game.session
            .run(move |server| server.finish_images(finishing));
    };
    let mode = vk::PresentModeKHR::IMMEDIATE;
    let swapchain = game.swapchain(mode, vk::SwapchainKHR::null());
    let shown = |count| -> Vec<usize> {
        let drawn = (0..count).map(|_| draw(&game, swapchain).expect("the game notices nothing"));
        drawn.map(|(shown, _)| shown).collect()
    };
    let follows = |before: usize, now: usize| {
        let late: Vec<_> = (0..1000)
            .map(|_| shown(1)[0])
            .take_while(|&shown| shown == before)
            .collect();
        assert!(late.len() < 1000, "still {before} instead of {now}");
    };
    assert_eq!(shown(1), [1]);

    choose(2, 60);
    follows(1, 2);
    assert_eq!(shown(3), [2, 2, 2]);

    choose(3, 60);
    follows(2, 1);
    assert_eq!(shown(3), [3, 3, 3]);

    for flow in [20, 80, 60] {
        choose(3, flow);
        assert_eq!(shown(12), [3; 12], "{flow}");
    }

    choose(3, 20);
    let before = calls(|calls| (calls.lumas, calls.motions));
    for _ in 0..5 {
        assert!(draw(&game, swapchain).unwrap().0 > 1);
        std::thread::sleep(Duration::from_millis(400));
    }
    let after = calls(|calls| (calls.lumas, calls.motions));
    assert_eq!(after.0, before.0 + 5);
    assert!(after.1 > before.1, "{before:?} {after:?}");

    choose(1, 60);
    follows(3, 1);
    let shown: Vec<_> = (0..4).map(|_| draw(&game, swapchain).unwrap()).collect();
    assert_eq!(shown, [(1, (640, 360)); 4]);

    game.destroy_swapchain(swapchain);
    game.finish();
}

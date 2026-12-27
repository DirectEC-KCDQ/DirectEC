// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(target_os = "linux")]

mod game;

use ash::vk;
use game::*;

#[test]
fn each_image_of_the_game_is_measured_once() {
    const FRAMES: u64 = 40;
    let folder = tempfile::tempdir().unwrap();
    let journal = folder.path().join("game.jsonl");
    std::env::set_var("DIRECTEC_FRAMEGEN", "2");
    std::env::set_var(directec_flux::VARIABLE, &journal);
    let game = Game::new();
    game.session
        .run(|server| server.presenter().is_still = true);
    let swapchain = game.swapchain(vk::PresentModeKHR::FIFO, vk::SwapchainKHR::null());
    for id in 1..=FRAMES {
        let index = game.acquire(swapchain, SECOND.as_nanos() as u64).unwrap();
        assert_eq!(game.present(swapchain, index, id), vk::Result::SUCCESS);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    game.destroy_swapchain(swapchain);
    game.finish();
    directec_flux::close();

    let text = std::fs::read_to_string(&journal).unwrap();
    let drawn: Vec<i64> = (text.lines().filter(|line| line.contains(r#""k":"images""#)))
        .flat_map(|line| {
            let column = line.split_once(r#""gpu":["#).unwrap().1;
            let column = column.split_once(']').unwrap().0;
            column.split(',').map(|value| value.parse().unwrap())
        })
        .collect();
    assert!(
        (FRAMES - 2..FRAMES).contains(&(drawn.len() as u64)),
        "{}",
        drawn.len()
    );
    assert!(drawn.iter().all(|&time| time >= 0), "{drawn:?}");
}

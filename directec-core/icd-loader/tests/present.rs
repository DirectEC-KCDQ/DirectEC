// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! A game presenting through the real compositor.
#![cfg(target_os = "linux")]

mod game;

use ash::vk;
use directec_compositor::server::{FrameRate, Server};
use directec_vulkan::vkGetInstanceProcAddr;
use game::*;
use std::time::{Duration, Instant};

#[test]
fn window_functions_are_added_without_the_driver_knowing() {
    let game = Game::new();
    assert!(calls(|calls| calls.instance_extensions.is_empty()));
    let mut names = calls(|calls| calls.device_extensions.clone());
    names.sort();
    assert_eq!(
        names,
        [
            "VK_ANDROID_external_memory_android_hardware_buffer",
            "VK_EXT_queue_family_foreign",
            "VK_KHR_external_fence_fd",
            "VK_KHR_external_semaphore_fd",
        ]
    );
    assert_eq!(
        calls(|calls| calls.device_chain.clone()),
        [vk::StructureType::PHYSICAL_DEVICE_VULKAN_1_3_FEATURES]
    );

    let mut wait = vk::PhysicalDevicePresentWaitFeaturesKHR::default();
    let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut wait);
    call!(
        vkGetInstanceProcAddr,
        game.instance,
        c"vkGetPhysicalDeviceFeatures2" as vk::PFN_vkGetPhysicalDeviceFeatures2,
        game.physical,
        &mut features
    );
    assert_eq!(wait.present_wait, vk::TRUE);

    let mut formats = [vk::SurfaceFormatKHR::default(); 8];
    let mut count = 8;
    let result = call!(
        vkGetInstanceProcAddr,
        game.instance,
        c"vkGetPhysicalDeviceSurfaceFormatsKHR" as vk::PFN_vkGetPhysicalDeviceSurfaceFormatsKHR,
        game.physical,
        game.surface,
        &mut count,
        formats.as_mut_ptr()
    );
    assert_eq!(result, vk::Result::SUCCESS);
    // Android refuses two of them and the driver another one.
    let formats: Vec<_> = formats[..count as usize].iter().map(|f| f.format).collect();
    assert_eq!(
        formats,
        [vk::Format::R8G8B8A8_UNORM, vk::Format::R8G8B8A8_SRGB]
    );
    // SAFETY: valid instance and name.
    let unknown = unsafe { vkGetInstanceProcAddr(game.instance, c"vkCmdDraw".as_ptr()) };
    assert!(unknown.is_none());
    game.finish();
}

#[test]
fn hdr10_images_reach_the_display_as_such() {
    let game = Game::new();
    let mut old = vk::SwapchainKHR::null();
    let sdr = vk::ColorSpaceKHR::SRGB_NONLINEAR;
    for colours in [sdr, vk::ColorSpaceKHR::HDR10_ST2084_EXT, sdr] {
        let swapchain = game.coloured_swapchain(vk::PresentModeKHR::MAILBOX, old, colours);
        let index = game.acquire(swapchain, u64::MAX).unwrap();
        assert_eq!(game.present(swapchain, index, 0), vk::Result::SUCCESS);
        assert_eq!(game.session.frame().is_hdr10, colours != sdr);
        if old != vk::SwapchainKHR::null() {
            game.destroy_swapchain(old);
        }
        old = swapchain;
    }
    game.destroy_swapchain(old);
    game.finish();
}

#[test]
fn frames_go_to_the_display_and_come_back() {
    let game = Game::new();
    let swapchain = game.limited_swapchain("144", vk::PresentModeKHR::FIFO);
    let mut surface = 0;
    let mut times = Vec::new();
    for id in 1..=u64::from(IMAGES) {
        let index = game.acquire(swapchain, u64::MAX).unwrap();
        assert_eq!(u64::from(index), id - 1);
        assert_eq!(game.present(swapchain, index, id), vk::Result::SUCCESS);
        let frame = game.session.frame();
        assert_eq!(u64::from(frame.commit), id);
        assert_eq!(read(frame.acquire.unwrap()), "rendered");
        times.push(frame.target_time.unwrap());
        surface = frame.surface;
    }
    // Each frame gets its own refresh period, of about 6.9 ms.
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] > 6_000_000));
    assert_eq!(
        calls(|calls| std::mem::take(&mut calls.semaphores)),
        ["signalled"; IMAGES as usize]
    );
    assert_eq!(
        calls(|calls| calls.submissions.clone()),
        [(1, 80); IMAGES as usize]
    );

    // Every image is held by the display.
    assert_eq!(game.acquire(swapchain, 0), Err(vk::Result::NOT_READY));
    assert_eq!(game.acquire(swapchain, 5_000_000), Err(vk::Result::TIMEOUT));
    calls(|calls| calls.fences.clear());
    game.session
        .run(move |server| server.retired(surface, Some(fence("scan-out"))));
    assert_eq!(game.acquire(swapchain, u64::MAX), Ok(0));
    // Both objects of the game follow the fence of the display.
    assert_eq!(calls(|calls| calls.semaphores.clone()), ["scan-out"]);
    assert_eq!(calls(|calls| calls.fences.clone()), ["scan-out"]);

    assert_eq!(
        game.wait(swapchain, 2, Duration::from_millis(5)),
        vk::Result::TIMEOUT
    );
    game.session
        .run(move |server| server.presented(surface, 2, 123_456_789));
    assert_eq!(game.wait(swapchain, 2, SECOND), vk::Result::SUCCESS);
    assert_eq!(game.wait(swapchain, 3, Duration::ZERO), vk::Result::TIMEOUT);
    game.destroy_swapchain(swapchain);
    game.finish();
}

#[test]
fn a_resized_game_replaces_its_swapchain() {
    let game = Game::new();
    let old = game.swapchain(vk::PresentModeKHR::FIFO, vk::SwapchainKHR::null());
    let index = game.acquire(old, u64::MAX).unwrap();
    assert_eq!(game.present(old, index, 0), vk::Result::SUCCESS);
    let first = game.session.frame();

    let new = game.swapchain(vk::PresentModeKHR::MAILBOX, old);
    assert_eq!(
        game.acquire(old, u64::MAX),
        Err(vk::Result::ERROR_OUT_OF_DATE_KHR)
    );
    game.destroy_swapchain(old);
    let index = game.acquire(new, u64::MAX).unwrap();
    assert_eq!(game.present(new, index, 0), vk::Result::SUCCESS);
    let second = game.session.frame();
    assert_eq!((first.commit, second.commit), (1, 2));
    assert_ne!(first.image, second.image);
    // Without vertical synchronisation, images are shown as soon as possible.
    assert!(second.target_time.is_none());
    // The image of the destroyed swapchain comes back to nobody.
    let surface = second.surface;
    game.session
        .run(move |server| server.retired(surface, None));
    assert!(game.acquire(new, 0).is_ok());
    game.destroy_swapchain(new);
    game.finish();
}

/// Phones hold their screen at 60 Hz for applications they do not know.
#[test]
fn a_game_without_limit_never_waits_for_the_screen() {
    let game = Game::new();
    game.session
        .run(|server| server.presenter().is_still = true);
    // Even if it asks for vertical synchronisation, as most do by default.
    let swapchain = game.swapchain(vk::PresentModeKHR::FIFO, vk::SwapchainKHR::null());
    for id in 1..=60 {
        let index = game.acquire(swapchain, SECOND.as_nanos() as u64).unwrap();
        assert_eq!(game.present(swapchain, index, id), vk::Result::SUCCESS);
        assert_eq!(
            game.wait(swapchain, id, Duration::ZERO),
            vk::Result::SUCCESS
        );
    }
    // Images that nobody saw come back with the fence of their own drawing.
    let last = calls(|calls| calls.semaphores.last().cloned());
    assert_eq!(last.as_deref(), Some("rendered"));
    // The first ones may have come together, but no more than there are images.
    let first = game.session.frame();
    assert!((1..=IMAGES).contains(&first.commit), "{}", first.commit);
    assert_eq!(first.target_time, None);
    let is_alone = |server: &mut Server<Recorder>| server.presenter().frames.is_empty();
    assert!(game.session.run(is_alone));
    // The next refresh shows the newest one.
    game.session
        .run(|server| server.presenter().is_still = false);
    assert_eq!(game.session.frame().commit, 60);
    game.destroy_swapchain(swapchain);
    game.finish();
}

#[test]
fn a_limit_above_the_screen_is_kept_without_it() {
    let game = Game::new();
    let swapchain = game.limited_swapchain("240", vk::PresentModeKHR::FIFO);
    let rate = FrameRate {
        limit: 240,
        refresh: 60_000,
    };
    game.session
        .run(move |server| server.limit_frame_rate(rate));
    let next = || {
        let index = game.acquire(swapchain, SECOND.as_nanos() as u64).unwrap();
        assert_eq!(game.present(swapchain, index, 0), vk::Result::SUCCESS);
        let frame = game.session.frame();
        let surface = frame.surface;
        game.session
            .run(move |server| server.retired(surface, None));
        frame.target_time
    };
    // The message crosses two threads: a few images may still follow the screen.
    assert!((0..1000).any(|_| next().is_none()));
    let start = Instant::now();
    assert!((0..30).all(|_| next().is_none()));
    // The screen would show them in half a second.
    let took = start.elapsed().as_millis();
    assert!((115..400).contains(&took), "{took} ms");
    game.destroy_swapchain(swapchain);
    game.finish();
}

#[test]
fn the_limit_of_the_player_wins_over_the_mode_of_the_game() {
    let game = Game::new();
    let swapchain = game.limited_swapchain("72", vk::PresentModeKHR::IMMEDIATE);
    let times: Vec<_> = (0..3)
        .map(|_| {
            let index = game.acquire(swapchain, u64::MAX).unwrap();
            assert_eq!(game.present(swapchain, index, 0), vk::Result::SUCCESS);
            game.session.frame().target_time.unwrap()
        })
        .collect();
    // Two refresh periods at 144 Hz last about 13.9 ms.
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] > 13_000_000));
    game.destroy_swapchain(swapchain);
    game.finish();
}

#[test]
fn the_limit_can_change_during_the_game() {
    let rate = |limit, refresh| FrameRate { limit, refresh };
    let game = Game::new();
    let swapchain = game.swapchain(vk::PresentModeKHR::IMMEDIATE, vk::SwapchainKHR::null());
    let next = || {
        let index = game.acquire(swapchain, u64::MAX).unwrap();
        assert_eq!(game.present(swapchain, index, 0), vk::Result::SUCCESS);
        let frame = game.session.frame();
        let surface = frame.surface;
        game.session
            .run(move |server| server.retired(surface, None));
        frame.target_time
    };
    // The message crosses two threads: a few frames may still leave without it.
    let becomes = |is_limited: bool| (0..1000).any(|_| next().is_some() == is_limited);
    assert_eq!(next(), None);
    game.session
        .run(move |server| server.limit_frame_rate(rate(72, 144_000)));
    assert!(becomes(true));
    let times: Vec<_> = (0..3).map(|_| next().unwrap()).collect();
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] > 13_000_000));
    // A screen at 60 Hz shows exactly 30 images per second, which one at 144 Hz cannot.
    game.session
        .run(move |server| server.limit_frame_rate(rate(30, 60_000)));
    let is_steady = |_| {
        let gap = next().unwrap().abs_diff(next().unwrap());
        (33_200_000..33_500_000).contains(&gap)
    };
    assert!((0..100).any(is_steady));
    game.session
        .run(move |server| server.limit_frame_rate(rate(0, 144_000)));
    assert!(becomes(false));
    game.destroy_swapchain(swapchain);
    game.finish();
}

/// Services of Windows draw without a desktop: Wine then asks for such a surface.
#[test]
fn a_program_that_nobody_sees_draws_without_end() {
    let mut game = Game::new();
    let seen = game.surface;
    let info = vk::HeadlessSurfaceCreateInfoEXT::default();
    let result = call!(
        vkGetInstanceProcAddr,
        game.instance,
        c"vkCreateHeadlessSurfaceEXT" as vk::PFN_vkCreateHeadlessSurfaceEXT,
        game.instance,
        &info,
        std::ptr::null(),
        &mut game.surface
    );
    assert_eq!(result, vk::Result::SUCCESS);
    let swapchain = game.swapchain(vk::PresentModeKHR::MAILBOX, vk::SwapchainKHR::null());
    for id in 1..=9 {
        let index = game.acquire(swapchain, 0).unwrap();
        assert_eq!(game.present(swapchain, index, id), vk::Result::SUCCESS);
        assert_eq!(
            game.wait(swapchain, id, Duration::ZERO),
            vk::Result::SUCCESS
        );
    }
    // An image comes back with the fence of its own drawing.
    let last = calls(|calls| calls.semaphores.last().cloned());
    assert_eq!(last.as_deref(), Some("rendered"));
    assert!(game
        .session
        .run(|server| server.presenter().frames.is_empty()));
    game.destroy_swapchain(swapchain);
    let hidden = std::mem::replace(&mut game.surface, seen);
    call!(
        vkGetInstanceProcAddr,
        game.instance,
        c"vkDestroySurfaceKHR" as vk::PFN_vkDestroySurfaceKHR,
        game.instance,
        hidden,
        std::ptr::null()
    );
    game.finish();
}

#[test]
fn a_dead_compositor_does_not_freeze_the_game() {
    let mut game = Game::new();
    // Every image is held by the display.
    let swapchain = game.limited_swapchain("144", vk::PresentModeKHR::FIFO);
    for _ in 0..IMAGES {
        let index = game.acquire(swapchain, u64::MAX).unwrap();
        assert_eq!(game.present(swapchain, index, 9), vk::Result::SUCCESS);
    }
    game.session.stop();
    assert_eq!(
        game.acquire(swapchain, u64::MAX),
        Err(vk::Result::ERROR_SURFACE_LOST_KHR)
    );
    assert_eq!(
        game.wait(swapchain, 9, Duration::from_secs(60)),
        vk::Result::ERROR_SURFACE_LOST_KHR
    );
    game.destroy_swapchain(swapchain);
    game.finish();
}

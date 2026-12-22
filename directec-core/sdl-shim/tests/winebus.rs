// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Uses the library the way `winebus.sys` does, against the real hub.
#![cfg(target_os = "linux")]

use directec_gamepad_hub::{axis, button, Hub, Pad, Rumble, SOCKET};
use directec_sdl::exports::*;
use directec_sdl::RawEvent;
use std::ffi::{c_void, CStr};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const ADDED: u32 = 0x605;
const REMOVED: u32 = 0x606;
const AXIS: u32 = 0x650;
const DOWN: u32 = 0x651;

fn wait(timeout: i32) -> Option<RawEvent> {
    let mut event = RawEvent([0; 56]);
    // SAFETY: a valid event.
    (unsafe { SDL_WaitEventTimeout(&mut event, timeout) } == 1).then_some(event)
}

fn pad(buttons: u32) -> Pad {
    Pad {
        vendor: 0x045e,
        product: 0x028e,
        version: 0x0114,
        buttons,
        axes: [0; axis::COUNT],
        name: "Manette DirectEC".into(),
    }
}

/// One test, as the library keeps a single connection.
#[test]
fn wine_follows_a_controller_from_plug_to_unplug() {
    let directory = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_RUNTIME_DIR", directory.path());
    assert_eq!(SDL_Init(0x3000), -1);
    // SAFETY: the function returns a valid string.
    assert!(!unsafe { CStr::from_ptr(SDL_GetError()) }.is_empty());

    let (sender, rumbles) = channel();
    let hub = Hub::new(&directory.path().join(SOCKET), move |rumble| {
        let _ = sender.send(rumble);
    })
    .unwrap();
    hub.update(1, Some(pad(0)));
    assert_eq!(SDL_Init(0x3000), 0);
    let quit = SDL_RegisterEvents(1);
    assert_eq!((quit, SDL_RegisterEvents(1)), (0x8000, 0x8001));

    // Plugged in before Wine started.
    let added = wait(1000).unwrap();
    assert_eq!((added.kind(), added.which()), (ADDED, 1));
    assert_eq!((SDL_IsGameController(1), SDL_IsGameController(0)), (1, 0));
    assert!(SDL_JoystickOpen(0).is_null());
    let joystick = SDL_JoystickOpen(1);
    let controller = SDL_GameControllerOpen(1);
    let id = SDL_JoystickInstanceID(joystick);
    assert_eq!(SDL_JoystickGetVendor(joystick), 0x045e);
    let mut guid = [0; 33];
    // SAFETY: valid pointers and sizes.
    unsafe {
        let name = CStr::from_ptr(SDL_GameControllerName(controller));
        assert_eq!(name.to_str().unwrap(), "Manette DirectEC");
        SDL_JoystickGetGUIDString(SDL_JoystickGetGUID(joystick), guid.as_mut_ptr(), 33);
        let guid = CStr::from_ptr(guid.as_ptr()).to_str().unwrap();
        assert_eq!(guid, "030000005e0400008e02000014010000");
    }

    // Nothing happens: the wait lasts as long as asked.
    let start = Instant::now();
    assert!(wait(20).is_none());
    assert!(start.elapsed() >= Duration::from_millis(20));

    // The player presses a button while Wine is waiting.
    let mut pressed = pad(1 << button::X);
    pressed.axes[axis::LEFT_X] = 1234;
    let events = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(20));
            hub.update(1, Some(pressed));
        });
        [wait(-1).unwrap(), wait(1000).unwrap()]
    });
    assert_eq!(events.map(|event| event.kind()), [DOWN, AXIS]);
    assert_eq!(events.map(|event| event.which()), [id, id]);
    assert_eq!((events[0].0[12], events[0].0[13]), (button::X as u8, 1));
    assert_eq!(SDL_GameControllerGetButton(controller, 2), 1);
    assert_eq!(SDL_GameControllerGetAxis(controller, 0), 1234);

    assert_eq!(SDL_JoystickRumble(joystick, 100, 200, 300), 0);
    let rumble = rumbles.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(
        rumble,
        Rumble {
            slot: 1,
            low: 100,
            high: 200,
            milliseconds: 300
        }
    );

    // Wine does not read for a while, and the hub never waits for it.
    for step in 0..5000 {
        let mut moving = pad(0);
        moving.axes[axis::RIGHT_Y] = step;
        hub.update(1, Some(moving));
    }
    let start = Instant::now();
    while SDL_GameControllerGetAxis(controller, axis::RIGHT_Y as i32) != 4999 {
        assert!(start.elapsed() < Duration::from_secs(10));
        wait(100);
    }

    hub.update(1, None);
    let removed = wait(1000).unwrap();
    assert_eq!((removed.kind(), removed.which()), (REMOVED, id));
    assert_eq!(SDL_JoystickRumble(joystick, 1, 1, 1), -1);
    SDL_JoystickClose(joystick);
    SDL_GameControllerClose(controller);
    assert_eq!(SDL_JoystickInstanceID(joystick), -1);
    assert_eq!(SDL_JoystickNumAxes(std::ptr::null_mut::<c_void>()), 0);

    // The session ends while a controller is still there.
    hub.update(0, Some(pad(0)));
    assert_eq!(wait(1000).unwrap().kind(), ADDED);
    drop(hub);
    assert_eq!(wait(1000).unwrap().kind(), REMOVED);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(20));
            let mut event = RawEvent([0; 56]);
            event.0[..4].copy_from_slice(&quit.to_ne_bytes());
            // SAFETY: a valid event.
            assert_eq!(unsafe { SDL_PushEvent(&event) }, 1);
        });
        assert_eq!(wait(-1).unwrap().kind(), quit);
    });
}

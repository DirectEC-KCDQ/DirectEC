// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! `SDL_Event`, whose layout is fixed by `SDL_events.h`.

pub const JOY_AXIS: u32 = 0x600;
pub const JOY_HAT: u32 = 0x602;
pub const JOY_BUTTON_DOWN: u32 = 0x603;
pub const JOY_BUTTON_UP: u32 = 0x604;
pub const JOY_ADDED: u32 = 0x605;
pub const JOY_REMOVED: u32 = 0x606;
pub const CONTROLLER_AXIS: u32 = 0x650;
pub const CONTROLLER_BUTTON_DOWN: u32 = 0x651;
pub const CONTROLLER_BUTTON_UP: u32 = 0x652;
pub const USER: u32 = 0x8000;
pub const LAST: u32 = 0xffff;

/// The union of all events. Those used here all start with the type, the time
/// and the device.
#[repr(C, align(8))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawEvent(pub [u8; 56]);

impl RawEvent {
    fn new(kind: u32, time: u32, device: i32) -> Self {
        let mut event = Self([0; 56]);
        event.0[0..4].copy_from_slice(&kind.to_ne_bytes());
        event.0[4..8].copy_from_slice(&time.to_ne_bytes());
        event.0[8..12].copy_from_slice(&device.to_ne_bytes());
        event
    }

    pub fn device(kind: u32, time: u32, device: i32) -> Self {
        Self::new(kind, time, device)
    }

    /// Also fits hats: `state` is their position.
    pub fn button(kind: u32, time: u32, device: i32, button: u8, state: u8) -> Self {
        let mut event = Self::new(kind, time, device);
        event.0[12] = button;
        event.0[13] = state;
        event
    }

    pub fn axis(kind: u32, time: u32, device: i32, axis: u8, value: i16) -> Self {
        let mut event = Self::new(kind, time, device);
        event.0[12] = axis;
        event.0[16..18].copy_from_slice(&value.to_ne_bytes());
        event
    }

    fn word(&self, index: usize) -> [u8; 4] {
        let bytes = &self.0[index..index + 4];
        [bytes[0], bytes[1], bytes[2], bytes[3]]
    }

    pub fn kind(&self) -> u32 {
        u32::from_ne_bytes(self.word(0))
    }

    pub fn which(&self) -> i32 {
        i32::from_ne_bytes(self.word(8))
    }
}

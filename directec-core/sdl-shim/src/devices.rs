// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Turns the states sent by the application into the events of SDL.

use crate::event::{self, RawEvent};
use directec_gamepad_hub::{axis, button, Pad, Update};
use std::collections::VecDeque;
use std::ffi::CString;

/// Order of the buttons of a joystick, that of the Linux driver of Xbox pads.
/// The directions are a hat.
pub const JOYSTICK_BUTTONS: [u32; 11] = [
    button::A,
    button::B,
    button::X,
    button::Y,
    button::LEFT_SHOULDER,
    button::RIGHT_SHOULDER,
    button::BACK,
    button::START,
    button::GUIDE,
    button::LEFT_STICK,
    button::RIGHT_STICK,
];

/// Order of its axes. Triggers rest at the minimum, unlike those of controllers.
pub const JOYSTICK_AXES: [usize; axis::COUNT] = [
    axis::LEFT_X,
    axis::LEFT_Y,
    axis::LEFT_TRIGGER,
    axis::RIGHT_X,
    axis::RIGHT_Y,
    axis::RIGHT_TRIGGER,
];

pub fn joystick_axis(pad: &Pad, index: usize) -> i16 {
    let Some(&source) = JOYSTICK_AXES.get(index) else {
        return 0;
    };
    let value = pad.axes[source];
    if source == axis::LEFT_TRIGGER || source == axis::RIGHT_TRIGGER {
        (i32::from(value.max(0)) * 2 + i32::from(i16::MIN)).min(i32::from(i16::MAX)) as i16
    } else {
        value
    }
}

pub fn hat(pad: &Pad) -> u8 {
    // Bits of `SDL_HAT_UP`, `RIGHT`, `DOWN` and `LEFT`.
    [button::UP, button::RIGHT, button::DOWN, button::LEFT]
        .iter()
        .enumerate()
        .map(|(bit, &direction)| ((pad.buttons >> direction & 1) as u8) << bit)
        .sum()
}

pub struct Device {
    pub instance: i32,
    pub slot: u8,
    pub pad: Pad,
    /// Kept as is: Wine holds a pointer to it.
    pub name: CString,
    pub is_connected: bool,
    pub joysticks: u32,
    pub controllers: u32,
}

impl Device {
    fn is_the_same(&self, pad: &Pad) -> bool {
        let id = |pad: &Pad| (pad.vendor, pad.product, pad.version);
        id(&self.pad) == id(pad) && self.pad.name == pad.name
    }
}

#[derive(Default)]
pub struct Devices {
    all: Vec<Device>,
    instances: i32,
    pub events: VecDeque<RawEvent>,
}

impl Devices {
    pub fn get(&mut self, instance: i32) -> Option<&mut Device> {
        self.all.iter_mut().find(|d| d.instance == instance)
    }

    /// The position of a device, as seen by the program, is its slot.
    pub fn connected(&mut self, slot: i32) -> Option<&mut Device> {
        self.all
            .iter_mut()
            .find(|d| d.is_connected && i32::from(d.slot) == slot)
    }

    /// Forgets the devices that are neither connected nor open.
    pub fn clean(&mut self) {
        self.all
            .retain(|d| d.is_connected || d.joysticks + d.controllers > 0);
    }

    pub fn apply(&mut self, update: Update, time: u32) {
        let slot = i32::from(update.slot);
        if let Some(device) = self.connected(slot) {
            if let Some(pad) = update.pad.as_ref().filter(|pad| device.is_the_same(pad)) {
                let before = std::mem::replace(&mut device.pad, pad.clone());
                let events = changes(device, &before, time);
                self.events.extend(events);
                return;
            }
            device.is_connected = false;
            let instance = device.instance;
            let removed = RawEvent::device(event::JOY_REMOVED, time, instance);
            self.events.push_back(removed);
            self.clean();
        }
        if let Some(pad) = update.pad {
            self.all.push(Device {
                instance: self.instances,
                slot: update.slot,
                name: CString::new(pad.name.replace('\0', "")).unwrap_or_default(),
                pad,
                is_connected: true,
                joysticks: 0,
                controllers: 0,
            });
            self.instances += 1;
            let added = RawEvent::device(event::JOY_ADDED, time, slot);
            self.events.push_back(added);
        }
    }

    /// The application is gone, and its controllers with it.
    pub fn disconnect_all(&mut self, time: u32) {
        for slot in 0..directec_gamepad_hub::SLOTS {
            let slot = slot as u8;
            self.apply(Update { slot, pad: None }, time);
        }
    }
}

/// A device open as a controller is only followed that way: Wine would ignore
/// the events of the joystick.
fn changes(device: &Device, before: &Pad, time: u32) -> Vec<RawEvent> {
    let (id, now) = (device.instance, &device.pad);
    let mut events = Vec::new();
    let is_controller = device.controllers > 0;
    if !is_controller && device.joysticks == 0 {
        return events;
    }
    let mut press = |down: u32, up: u32, index: usize, source: u32| {
        let is_pressed = now.buttons >> source & 1;
        if before.buttons >> source & 1 != is_pressed {
            let kind = if is_pressed == 1 { down } else { up };
            let event = RawEvent::button(kind, time, id, index as u8, is_pressed as u8);
            events.push(event);
        }
    };
    if is_controller {
        for source in 0..button::COUNT {
            press(
                event::CONTROLLER_BUTTON_DOWN,
                event::CONTROLLER_BUTTON_UP,
                source as usize,
                source,
            );
        }
        for (index, (&old, &new)) in before.axes.iter().zip(&now.axes).enumerate() {
            if old != new {
                let kind = event::CONTROLLER_AXIS;
                events.push(RawEvent::axis(kind, time, id, index as u8, new));
            }
        }
        return events;
    }
    for (index, &source) in JOYSTICK_BUTTONS.iter().enumerate() {
        press(event::JOY_BUTTON_DOWN, event::JOY_BUTTON_UP, index, source);
    }
    if hat(before) != hat(now) {
        events.push(RawEvent::button(event::JOY_HAT, time, id, 0, hat(now)));
    }
    for index in 0..JOYSTICK_AXES.len() {
        let new = joystick_axis(now, index);
        if joystick_axis(before, index) != new {
            events.push(RawEvent::axis(event::JOY_AXIS, time, id, index as u8, new));
        }
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(buttons: u32) -> Pad {
        Pad {
            name: "Pad".into(),
            buttons,
            ..Pad::default()
        }
    }

    fn update(devices: &mut Devices, pad: Option<Pad>) -> Vec<RawEvent> {
        devices.apply(Update { slot: 2, pad }, 5);
        devices.events.drain(..).collect()
    }

    #[test]
    fn a_controller_only_tells_what_changed() {
        let mut devices = Devices::default();
        let added = update(&mut devices, Some(pad(0)));
        assert_eq!(added, [RawEvent::device(event::JOY_ADDED, 5, 2)]);
        // Nobody opened it yet.
        assert!(update(&mut devices, Some(pad(1))).is_empty());
        devices.connected(2).unwrap().controllers = 1;
        let mut next = pad(1 << button::START);
        next.axes[axis::LEFT_Y] = -300;
        assert_eq!(
            update(&mut devices, Some(next)),
            [
                RawEvent::button(event::CONTROLLER_BUTTON_UP, 5, 0, 0, 0),
                RawEvent::button(event::CONTROLLER_BUTTON_DOWN, 5, 0, 6, 1),
                RawEvent::axis(event::CONTROLLER_AXIS, 5, 0, 1, -300),
            ]
        );
    }

    #[test]
    fn a_joystick_has_a_hat_and_full_range_triggers() {
        let mut devices = Devices::default();
        update(&mut devices, Some(pad(0)));
        devices.connected(2).unwrap().joysticks = 1;
        let mut next = pad(1 << button::UP | 1 << button::LEFT | 1 << button::GUIDE);
        next.axes[axis::RIGHT_TRIGGER] = i16::MAX;
        assert_eq!(
            update(&mut devices, Some(next)),
            [
                RawEvent::button(event::JOY_BUTTON_DOWN, 5, 0, 8, 1),
                RawEvent::button(event::JOY_HAT, 5, 0, 0, 0x09),
                RawEvent::axis(event::JOY_AXIS, 5, 0, 5, 32766),
            ]
        );
        assert_eq!(joystick_axis(&pad(0), 2), i16::MIN);
        assert_eq!(joystick_axis(&pad(0), 9), 0);
    }

    #[test]
    fn another_controller_in_the_same_slot_is_another_device() {
        let mut devices = Devices::default();
        update(&mut devices, Some(pad(0)));
        devices.connected(2).unwrap().joysticks = 1;
        let other = Pad {
            product: 7,
            ..pad(0)
        };
        assert_eq!(
            update(&mut devices, Some(other)),
            [
                RawEvent::device(event::JOY_REMOVED, 5, 0),
                RawEvent::device(event::JOY_ADDED, 5, 2),
            ]
        );
        assert_eq!(devices.connected(2).unwrap().instance, 1);
        // Still there for the program that opened it.
        let old = devices.get(0).unwrap();
        old.joysticks = 0;
        devices.clean();
        assert!(devices.get(0).is_none());
        devices.disconnect_all(5);
        assert_eq!(devices.events.len(), 1);
    }
}

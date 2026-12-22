// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! `wl_seat` and `wl_output`: input devices and the monitor.

use super::{Compositor, Presenter};
use crate::input::{InputEvent, Keyboard};
use crate::scene::SurfaceId;
use rustix::fs::{memfd_create, MemfdFlags};
use std::collections::HashMap;
use std::io::Write;
use std::os::fd::AsFd;
use wayland_server::protocol::{
    wl_keyboard::{self, WlKeyboard},
    wl_output::{self, WlOutput},
    wl_pointer::{self, WlPointer},
    wl_seat::{self, WlSeat},
    wl_surface::WlSurface,
    wl_touch::{self, WlTouch},
};
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};

#[derive(Default)]
pub(super) struct Seat {
    keyboards: Vec<WlKeyboard>,
    pointers: Vec<WlPointer>,
    touches: Vec<WlTouch>,
    pub(super) keyboard: Keyboard,
    keyboard_focus: Option<SurfaceId>,
    pointer_focus: Option<SurfaceId>,
    /// Buttons held: the surface keeps the pointer until they are released.
    buttons: Vec<u32>,
    position: (f64, f64),
    /// Surface touched by each finger, with its origin on the monitor.
    fingers: HashMap<i32, (SurfaceId, f64, f64)>,
}

impl Seat {
    pub(super) fn forget(&mut self, id: SurfaceId) {
        if self.keyboard_focus == Some(id) {
            self.keyboard_focus = None;
        }
        if self.pointer_focus == Some(id) {
            self.pointer_focus = None;
        }
        self.fingers.retain(|_, (surface, ..)| *surface != id);
    }
}

/// Devices belonging to the client that owns `surface`.
fn of_client<'a, I: Resource>(
    devices: &'a [I],
    surface: &'a WlSurface,
) -> impl Iterator<Item = &'a I> {
    devices
        .iter()
        .filter(|device| device.id().same_client_as(&surface.id()))
}

/// `wl_pointer.frame` and touch frames group events; pointers of version 5 only.
fn end_frame(pointer: &WlPointer) {
    if pointer.version() >= wl_pointer::EVT_FRAME_SINCE {
        pointer.frame();
    }
}

impl<P: Presenter> Compositor<P> {
    fn surface(&self, id: Option<SurfaceId>) -> Option<WlSurface> {
        Some(self.surfaces.get(&id?)?.resource.clone())
    }

    /// Follows the windows: focus moves with the front one.
    pub(super) fn update_focus(&mut self) {
        let active = self.scene.active();
        if active != self.seat.keyboard_focus {
            let serial = self.next_serial();
            if let Some(old) = self.surface(self.seat.keyboard_focus) {
                for keyboard in of_client(&self.seat.keyboards, &old) {
                    keyboard.leave(serial, &old);
                }
            }
            self.seat.keyboard_focus = active;
            if let Some(new) = self.surface(active) {
                for keyboard in of_client(&self.seat.keyboards, &new) {
                    self.enter_keyboard(keyboard, &new, serial);
                }
            }
        }
        if self.seat.buttons.is_empty() {
            self.move_pointer_focus();
        }
    }

    fn enter_keyboard(&self, keyboard: &WlKeyboard, surface: &WlSurface, serial: u32) {
        let keys = self.seat.keyboard.pressed();
        let keys = keys.iter().flat_map(|key| key.to_ne_bytes()).collect();
        keyboard.enter(serial, surface, keys);
        let (held, locked) = self.seat.keyboard.modifiers();
        keyboard.modifiers(serial, held, 0, locked, 0);
    }

    /// Sends `leave` and `enter` when the pointer changed surface. Returns
    /// whether it did, `enter` carrying the position.
    fn move_pointer_focus(&mut self) -> bool {
        let (x, y) = self.seat.position;
        let target = self.scene.surface_at(x, y);
        let focus = target.map(|(id, ..)| id);
        if focus == self.seat.pointer_focus {
            return false;
        }
        let serial = self.next_serial();
        if let Some(old) = self.surface(self.seat.pointer_focus) {
            for pointer in of_client(&self.seat.pointers, &old) {
                pointer.leave(serial, &old);
                end_frame(pointer);
            }
        }
        self.seat.pointer_focus = focus;
        if let (Some(new), Some((_, x, y))) = (self.surface(focus), target) {
            for pointer in of_client(&self.seat.pointers, &new) {
                pointer.enter(serial, &new, x, y);
                end_frame(pointer);
            }
        }
        true
    }

    /// Position relative to the surface holding the pointer, even outside of it.
    fn pointer_position(&self) -> Option<(f64, f64)> {
        let focus = self.seat.pointer_focus?;
        let layers = self.scene.layers();
        let layer = layers.iter().find(|layer| layer.surface == focus)?;
        Some((
            self.seat.position.0 - f64::from(layer.target.x),
            self.seat.position.1 - f64::from(layer.target.y),
        ))
    }

    pub(super) fn handle_input(&mut self, event: InputEvent, time: u32) {
        match event {
            InputEvent::PointerMotion { x, y } => {
                self.seat.position = (x, y);
                if self.seat.buttons.is_empty() && self.move_pointer_focus() {
                    return;
                }
                let Some((x, y)) = self.pointer_position() else {
                    return;
                };
                self.each_pointer(|pointer| pointer.motion(time, x, y));
            }
            InputEvent::PointerButton { button, pressed } => {
                let held = self.seat.buttons.contains(&button);
                if held == pressed {
                    return;
                }
                let serial = self.next_serial();
                let state = if pressed {
                    self.seat.buttons.push(button);
                    wl_pointer::ButtonState::Pressed
                } else {
                    self.seat.buttons.retain(|&other| other != button);
                    wl_pointer::ButtonState::Released
                };
                self.each_pointer(|pointer| pointer.button(serial, time, button, state));
                if self.seat.buttons.is_empty() {
                    self.move_pointer_focus();
                }
            }
            InputEvent::PointerScroll { dx, dy } => self.each_pointer(|pointer| {
                for (axis, value) in [
                    (wl_pointer::Axis::HorizontalScroll, dx),
                    (wl_pointer::Axis::VerticalScroll, dy),
                ] {
                    if value != 0.0 {
                        pointer.axis(time, axis, value);
                    }
                }
            }),
            InputEvent::Key { code, pressed } => self.key(code, pressed, time),
            InputEvent::TouchDown { finger, x, y } => {
                let Some((id, local_x, local_y)) = self.scene.surface_at(x, y) else {
                    return;
                };
                let Some(surface) = self.surface(Some(id)) else {
                    return;
                };
                let serial = self.next_serial();
                self.seat
                    .fingers
                    .insert(finger, (id, x - local_x, y - local_y));
                for touch in of_client(&self.seat.touches, &surface) {
                    touch.down(serial, time, &surface, finger, local_x, local_y);
                    touch.frame();
                }
            }
            InputEvent::TouchMotion { finger, x, y } => {
                let Some(&(id, left, top)) = self.seat.fingers.get(&finger) else {
                    return;
                };
                self.each_touch(id, |touch| touch.motion(time, finger, x - left, y - top));
            }
            InputEvent::TouchUp { finger } => {
                let Some((id, ..)) = self.seat.fingers.remove(&finger) else {
                    return;
                };
                let serial = self.next_serial();
                self.each_touch(id, |touch| touch.up(serial, time, finger));
            }
        }
    }

    fn each_pointer(&self, send: impl Fn(&WlPointer)) {
        if let Some(surface) = self.surface(self.seat.pointer_focus) {
            for pointer in of_client(&self.seat.pointers, &surface) {
                send(pointer);
                end_frame(pointer);
            }
        }
    }

    fn each_touch(&self, id: SurfaceId, send: impl Fn(&WlTouch)) {
        if let Some(surface) = self.surface(Some(id)) {
            for touch in of_client(&self.seat.touches, &surface) {
                send(touch);
                touch.frame();
            }
        }
    }

    fn key(&mut self, code: u32, pressed: bool, time: u32) {
        let before = self.seat.keyboard.modifiers();
        if !self.seat.keyboard.update(code, pressed) {
            return;
        }
        let (held, locked) = self.seat.keyboard.modifiers();
        let serial = self.next_serial();
        let state = if pressed {
            wl_keyboard::KeyState::Pressed
        } else {
            wl_keyboard::KeyState::Released
        };
        let Some(surface) = self.surface(self.seat.keyboard_focus) else {
            return;
        };
        for keyboard in of_client(&self.seat.keyboards, &surface) {
            keyboard.key(serial, time, code, state);
            if (held, locked) != before {
                keyboard.modifiers(serial, held, 0, locked, 0);
            }
        }
    }

    /// Shares the keymap in a file of its own, as clients may map it writable.
    fn send_keymap(&self, keyboard: &WlKeyboard) -> std::io::Result<()> {
        // The size includes the final NUL, as clients expect.
        let size = u32::try_from(self.keymap.len() + 1).map_err(std::io::Error::other)?;
        let file = memfd_create("directec-keymap", MemfdFlags::CLOEXEC)?;
        let mut file = std::fs::File::from(file);
        file.set_len(u64::from(size))?;
        file.write_all(self.keymap.as_bytes())?;
        keyboard.keymap(wl_keyboard::KeymapFormat::XkbV1, file.as_fd(), size);
        Ok(())
    }
}

impl<P: Presenter> GlobalDispatch<WlSeat, ()> for Compositor<P> {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<WlSeat>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        let seat = init.init(resource, ());
        seat.capabilities(
            wl_seat::Capability::Pointer
                | wl_seat::Capability::Keyboard
                | wl_seat::Capability::Touch,
        );
        if seat.version() >= wl_seat::EVT_NAME_SINCE {
            seat.name("directec".into());
        }
    }
}

impl<P: Presenter> Dispatch<WlSeat, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &WlSeat,
        request: wl_seat::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_seat::Request::GetPointer { id } => {
                state.seat.pointers.push(init.init(id, ()));
                // Makes the next motion send `enter` to the new object.
                state.seat.pointer_focus = None;
            }
            wl_seat::Request::GetKeyboard { id } => {
                let keyboard = init.init(id, ());
                // Without a keymap the client keeps its own default.
                let _ = state.send_keymap(&keyboard);
                if keyboard.version() >= wl_keyboard::EVT_REPEAT_INFO_SINCE {
                    keyboard.repeat_info(25, 500);
                }
                let focus = state.surface(state.seat.keyboard_focus);
                if let Some(surface) =
                    focus.filter(|surface| surface.id().same_client_as(&keyboard.id()))
                {
                    let serial = state.next_serial();
                    state.enter_keyboard(&keyboard, &surface, serial);
                }
                state.seat.keyboards.push(keyboard);
            }
            wl_seat::Request::GetTouch { id } => state.seat.touches.push(init.init(id, ())),
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<WlPointer, ()> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlPointer,
        _: wl_pointer::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        // Cursor images are not shown yet: touch and gamepads need none.
    }

    fn destroyed(state: &mut Self, _: ClientId, pointer: &WlPointer, (): &()) {
        state.seat.pointers.retain(|other| other != pointer);
    }
}

impl<P: Presenter> Dispatch<WlKeyboard, ()> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlKeyboard,
        _: wl_keyboard::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }

    fn destroyed(state: &mut Self, _: ClientId, keyboard: &WlKeyboard, (): &()) {
        state.seat.keyboards.retain(|other| other != keyboard);
    }
}

impl<P: Presenter> Dispatch<WlTouch, ()> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlTouch,
        _: wl_touch::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }

    fn destroyed(state: &mut Self, _: ClientId, touch: &WlTouch, (): &()) {
        state.seat.touches.retain(|other| other != touch);
    }
}

impl<P: Presenter> GlobalDispatch<WlOutput, ()> for Compositor<P> {
    fn bind(
        state: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<WlOutput>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        let output = init.init(resource, ());
        let monitor = state.monitor;
        // An unknown physical size makes Windows use 96 dots per inch.
        output.geometry(
            0,
            0,
            0,
            0,
            wl_output::Subpixel::Unknown,
            "DirectEC".into(),
            "Phone".into(),
            wl_output::Transform::Normal,
        );
        output.mode(
            wl_output::Mode::Current | wl_output::Mode::Preferred,
            monitor.width,
            monitor.height,
            monitor.refresh,
        );
        if output.version() >= wl_output::EVT_SCALE_SINCE {
            output.scale(1);
        }
        if output.version() >= wl_output::EVT_NAME_SINCE {
            output.name("DIRECTEC-1".into());
        }
        if output.version() >= wl_output::EVT_DONE_SINCE {
            output.done();
        }
    }
}

impl<P: Presenter> Dispatch<WlOutput, ()> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlOutput,
        _: wl_output::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! `wl_seat` and `wl_output`: input devices and the monitor.

use super::pointer::{Constraints, Cursor};
use super::text::TextInput;
use super::{Compositor, Presenter, SessionClient};
use crate::input::{InputEvent, Keyboard};
use crate::scene::{Rect, SurfaceId};
use rustix::fs::{memfd_create, MemfdFlags};
use std::collections::HashMap;
use std::io::Write;
use std::os::fd::AsFd;
use wayland_protocols::wp::relative_pointer::zv1::server::zwp_relative_pointer_v1::ZwpRelativePointerV1;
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

/// Pixels in a notch of a wheel, as agreed by Wayland compositors.
const NOTCH: f64 = 15.0;

/// Movements of the mouse to tell in one event: a mouse may report thousands per
/// second, and a program that is busy would find as many messages waiting.
#[derive(Default)]
struct Movement {
    delta: Option<(f64, f64)>,
    has_moved: bool,
    time: u32,
}

#[derive(Default)]
pub(super) struct Seat {
    keyboards: Vec<WlKeyboard>,
    pointers: Vec<WlPointer>,
    pub(super) relative_pointers: Vec<ZwpRelativePointerV1>,
    touches: Vec<WlTouch>,
    pub(super) text_inputs: Vec<TextInput>,
    pub(super) keyboard: Keyboard,
    pub(super) keyboard_focus: Option<SurfaceId>,
    pub(super) pointer_focus: Option<SurfaceId>,
    pub(super) constraints: Constraints,
    pub(super) cursor: Cursor,
    /// Buttons held: the surface keeps the pointer until they are released.
    buttons: Vec<u32>,
    pub(super) position: (f64, f64),
    movement: Movement,
    /// Scrolled since the last whole notch.
    scrolled: (f64, f64),
    /// Surface touched by each finger, with its origin on the monitor.
    fingers: HashMap<i32, (SurfaceId, f64, f64)>,
}

impl Seat {
    /// Whether the program was not told everything yet.
    pub(super) fn has_movement(&self) -> bool {
        self.movement.has_moved || self.movement.delta.is_some()
    }

    pub(super) fn forget(&mut self, id: SurfaceId) {
        if self.keyboard_focus == Some(id) {
            self.keyboard_focus = None;
        }
        if self.pointer_focus == Some(id) {
            self.pointer_focus = None;
        }
        self.fingers.retain(|_, (surface, ..)| *surface != id);
        self.constraints.forget(id);
        self.cursor.forget(id);
    }
}

/// Devices belonging to the client that owns `surface`.
pub(super) fn of_client<'a, I: Resource>(
    devices: &'a [I],
    surface: &'a WlSurface,
) -> impl Iterator<Item = &'a I> {
    devices
        .iter()
        .filter(|device| device.id().same_client_as(&surface.id()))
}

/// Whether the client of `surface` has many messages to read.
fn is_late(surface: &WlSurface) -> bool {
    let client = surface.client();
    let data = client.as_ref().and_then(Client::get_data::<SessionClient>);
    data.is_some_and(SessionClient::is_late)
}

/// `wl_pointer.frame` and touch frames group events; pointers of version 5 only.
fn end_frame(pointer: &WlPointer) {
    if pointer.version() >= wl_pointer::EVT_FRAME_SINCE {
        pointer.frame();
    }
}

impl<P: Presenter> Compositor<P> {
    pub(super) fn surface(&self, id: Option<SurfaceId>) -> Option<WlSurface> {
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
                self.leave_text_inputs(&old);
            }
            self.seat.keyboard_focus = active;
            if let Some(new) = self.surface(active) {
                for keyboard in of_client(&self.seat.keyboards, &new) {
                    self.enter_keyboard(keyboard, &new, serial);
                }
                self.enter_text_inputs(&new);
            }
        }
        self.refresh_pointer_focus();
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
        // `enter` tells the new position.
        self.seat.movement.has_moved = false;
        self.send_movement();
        let serial = self.next_serial();
        let old = self.surface(self.seat.pointer_focus);
        if let Some(old) = &old {
            for pointer in of_client(&self.seat.pointers, old) {
                pointer.leave(serial, old);
                end_frame(pointer);
            }
        }
        self.seat.pointer_focus = focus;
        let new = self.surface(focus);
        if let (Some(new), Some((_, x, y))) = (&new, target) {
            for pointer in of_client(&self.seat.pointers, new) {
                pointer.enter(serial, new, x, y);
                end_frame(pointer);
            }
        }
        let is_same_client = old
            .zip(new)
            .is_some_and(|(old, new)| old.id().same_client_as(&new.id()));
        if !is_same_client {
            self.set_cursor(Cursor::default());
        }
        self.update_constraints();
        true
    }

    /// Moves the pointer, unless the surface below holds it.
    pub(super) fn place_pointer(&mut self, position: (f64, f64)) {
        self.seat.position = position;
        self.scene.move_pointer(position.0, position.1);
        self.cursor_moved |= self.scene.has_cursor();
    }

    fn move_pointer(&mut self, position: (f64, f64), time: u32) {
        let position = self.confine(position);
        self.place_pointer(position);
        if self.seat.buttons.is_empty() && self.move_pointer_focus() {
            return;
        }
        self.seat.movement.has_moved = true;
        self.seat.movement.time = time;
    }

    /// Tells the program how the mouse moved since the last time.
    pub(super) fn send_movement(&mut self) {
        let Movement {
            delta,
            has_moved,
            time,
        } = std::mem::take(&mut self.seat.movement);
        if let Some(delta) = delta {
            self.send_relative(delta, time);
        }
        let position = self
            .pointer_position()
            .filter(|_| has_moved && !self.is_pointer_locked());
        if delta.is_some() || position.is_some() {
            self.each_pointer(|pointer| {
                if let Some((x, y)) = position {
                    pointer.motion(time, x, y);
                }
            });
        }
    }

    /// The same, unless the program is too busy to read it: it then finds the
    /// whole movement in one message.
    pub(super) fn send_movement_if_read(&mut self) {
        let focus = self.surface(self.seat.pointer_focus);
        if self.seat.has_movement() && !focus.is_some_and(|surface| is_late(&surface)) {
            self.send_movement();
        }
    }

    /// The pointer was moved without the player, who may now be on something else.
    pub(super) fn refresh_pointer_focus(&mut self) {
        if self.seat.buttons.is_empty() {
            self.move_pointer_focus();
        }
    }

    /// Wine only listens to whole notches, which fingers have to add up to.
    fn scroll(&mut self, (dx, dy): (f64, f64), time: u32) {
        let notches = |scrolled: &mut f64, value: f64| {
            *scrolled += value;
            let notches = (*scrolled / NOTCH).trunc();
            *scrolled -= notches * NOTCH;
            notches as i32
        };
        let horizontal = notches(&mut self.seat.scrolled.0, dx);
        let vertical = notches(&mut self.seat.scrolled.1, dy);
        self.each_pointer(|pointer| {
            for (axis, value, notches) in [
                (wl_pointer::Axis::HorizontalScroll, dx, horizontal),
                (wl_pointer::Axis::VerticalScroll, dy, vertical),
            ] {
                if notches != 0 && pointer.version() >= wl_pointer::EVT_AXIS_DISCRETE_SINCE {
                    pointer.axis_discrete(axis, notches);
                }
                if value != 0.0 {
                    pointer.axis(time, axis, value);
                }
            }
        });
    }

    /// Where a surface is on the monitor.
    pub(super) fn area(&self, id: SurfaceId) -> Option<Rect> {
        let layers = self.scene.layers();
        let layer = layers.iter().find(|layer| layer.surface == id)?;
        Some(layer.target)
    }

    /// Position relative to the surface holding the pointer, even outside of it.
    fn pointer_position(&self) -> Option<(f64, f64)> {
        let area = self.area(self.seat.pointer_focus?)?;
        Some((
            self.seat.position.0 - f64::from(area.x),
            self.seat.position.1 - f64::from(area.y),
        ))
    }

    pub(super) fn handle_input(&mut self, event: InputEvent, time: u32) {
        if !matches!(
            event,
            InputEvent::PointerMotion { .. } | InputEvent::PointerDelta { .. }
        ) {
            // What the player aimed at comes before the shot.
            self.send_movement();
        }
        match event {
            InputEvent::PointerMotion { x, y } => {
                if !self.is_pointer_locked() {
                    self.move_pointer((x, y), time);
                }
            }
            InputEvent::PointerDelta { dx, dy } => {
                let sum = self.seat.movement.delta.get_or_insert_default();
                *sum = (sum.0 + dx, sum.1 + dy);
                self.seat.movement.time = time;
                if self.is_pointer_locked() {
                    return;
                }
                let (x, y) = self.seat.position;
                let last = |size: i32| f64::from(size.max(1) - 1);
                let x = (x + dx).clamp(0.0, last(self.monitor.width));
                let y = (y + dy).clamp(0.0, last(self.monitor.height));
                self.move_pointer((x, y), time);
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
                self.refresh_pointer_focus();
            }
            InputEvent::PointerScroll { dx, dy } => self.scroll((dx, dy), time),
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
                let pointer = init.init(id, ());
                let focus = state.surface(state.seat.pointer_focus);
                let focus = focus.filter(|surface| surface.id().same_client_as(&pointer.id()));
                if let (Some(surface), Some((x, y))) = (focus, state.pointer_position()) {
                    let serial = state.next_serial();
                    pointer.enter(serial, &surface, x, y);
                    end_frame(&pointer);
                }
                state.seat.pointers.push(pointer);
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
        state: &mut Self,
        _: &Client,
        pointer: &WlPointer,
        request: wl_pointer::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let wl_pointer::Request::SetCursor {
            surface,
            hotspot_x,
            hotspot_y,
            ..
        } = request
        {
            let id = surface.and_then(|surface| surface.data::<SurfaceId>().copied());
            if id.is_some_and(|id| state.scene.has_role(id)) {
                pointer.post_error(wl_pointer::Error::Role, "the surface is a window");
            } else if state.has_pointer(pointer) {
                state.set_cursor(match id {
                    Some(id) => Cursor::Image(id, (hotspot_x, hotspot_y)),
                    None => Cursor::Hidden,
                });
            }
        }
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

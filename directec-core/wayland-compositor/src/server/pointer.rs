// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What games ask of the mouse: to be held, to tell its movements, to look
//! different.

use super::seat::of_client;
use super::{Compositor, Presenter};
use crate::scene::{Rect, SurfaceId};
use wayland_protocols::wp::cursor_shape::v1::server::{
    wp_cursor_shape_device_v1::{self, Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::{self, WpCursorShapeManagerV1},
};
use wayland_protocols::wp::pointer_constraints::zv1::server::{
    zwp_confined_pointer_v1::{self, ZwpConfinedPointerV1},
    zwp_locked_pointer_v1::{self, ZwpLockedPointerV1},
    zwp_pointer_constraints_v1::{self, Lifetime, ZwpPointerConstraintsV1},
};
use wayland_protocols::wp::relative_pointer::zv1::server::{
    zwp_relative_pointer_manager_v1::{self, ZwpRelativePointerManagerV1},
    zwp_relative_pointer_v1::{self, ZwpRelativePointerV1},
};
use wayland_server::protocol::{wl_region::WlRegion, wl_surface::WlSurface};
use wayland_server::{
    backend::{ClientId, ObjectId},
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, WEnum,
};

/// How the application is to treat the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerState {
    /// Only the movements matter: the mouse must not leave the window.
    pub is_locked: bool,
    /// Name of the cursor in CSS, `none` if it is hidden or drawn by the game.
    pub cursor: &'static str,
}

impl Default for PointerState {
    fn default() -> Self {
        Self {
            is_locked: false,
            cursor: "default",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cursor {
    Shape(Shape),
    /// An image, with the point of it that designates.
    Image(SurfaceId, (i32, i32)),
    Hidden,
}

impl Default for Cursor {
    fn default() -> Self {
        Self::Shape(Shape::Default)
    }
}

impl Cursor {
    pub(super) fn forget(&mut self, id: SurfaceId) {
        if matches!(self, Self::Image(image, _) if *image == id) {
            *self = Self::Hidden;
        }
    }
}

fn name(shape: Shape) -> &'static str {
    match shape {
        Shape::ContextMenu => "context-menu",
        Shape::Help => "help",
        Shape::Pointer => "pointer",
        Shape::Progress => "progress",
        Shape::Wait => "wait",
        Shape::Cell => "cell",
        Shape::Crosshair => "crosshair",
        Shape::Text => "text",
        Shape::VerticalText => "vertical-text",
        Shape::Alias => "alias",
        Shape::Copy => "copy",
        Shape::Move => "move",
        Shape::NoDrop => "no-drop",
        Shape::NotAllowed => "not-allowed",
        Shape::Grab => "grab",
        Shape::Grabbing => "grabbing",
        Shape::EResize | Shape::WResize | Shape::EwResize => "ew-resize",
        Shape::NResize | Shape::SResize | Shape::NsResize => "ns-resize",
        Shape::NeResize | Shape::SwResize | Shape::NeswResize => "nesw-resize",
        Shape::NwResize | Shape::SeResize | Shape::NwseResize => "nwse-resize",
        Shape::ColResize => "col-resize",
        Shape::RowResize => "row-resize",
        Shape::AllScroll | Shape::AllResize => "all-scroll",
        Shape::ZoomIn => "zoom-in",
        Shape::ZoomOut => "zoom-out",
        _ => "default",
    }
}

enum Hold {
    /// The pointer does not move at all.
    Locked(ZwpLockedPointerV1),
    /// It stays within a part of the surface.
    Confined(ZwpConfinedPointerV1),
}

struct Constraint {
    surface: SurfaceId,
    hold: Hold,
    region: Option<Vec<Rect>>,
    /// Where the pointer is to be found once unlocked.
    hint: Option<(f64, f64)>,
    /// Whether it works again when the pointer comes back.
    persists: bool,
    is_active: bool,
}

impl Constraint {
    fn id(&self) -> ObjectId {
        match &self.hold {
            Hold::Locked(resource) => resource.id(),
            Hold::Confined(resource) => resource.id(),
        }
    }

    fn set_active(&mut self, is_active: bool) {
        self.is_active = is_active;
        match (&self.hold, is_active) {
            (Hold::Locked(resource), true) => resource.locked(),
            (Hold::Locked(resource), false) => resource.unlocked(),
            (Hold::Confined(resource), true) => resource.confined(),
            (Hold::Confined(resource), false) => resource.unconfined(),
        }
    }
}

#[derive(Default)]
pub(super) struct Constraints(Vec<Constraint>);

impl Constraints {
    pub(super) fn forget(&mut self, id: SurfaceId) {
        self.0.retain(|constraint| constraint.surface != id);
    }

    fn active(&self) -> Option<&Constraint> {
        self.0.iter().find(|constraint| constraint.is_active)
    }

    fn find(&mut self, id: &ObjectId) -> Option<&mut Constraint> {
        self.0.iter_mut().find(|constraint| constraint.id() == *id)
    }
}

/// The point of `area` closest to `position`.
fn closest(area: Rect, (x, y): (f64, f64)) -> (f64, f64) {
    let limit = |value: f64, start: i32, size: i32| {
        let start = f64::from(start);
        value.clamp(start, start + f64::from(size.max(1) - 1))
    };
    (limit(x, area.x, area.width), limit(y, area.y, area.height))
}

fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let end = |start: i32, size: i32| start.saturating_add(size);
    let width = end(a.x, a.width).min(end(b.x, b.width)).saturating_sub(x);
    let height = end(a.y, a.height).min(end(b.y, b.height)).saturating_sub(y);
    (width > 0 && height > 0).then(|| Rect::new(x, y, width, height))
}

impl<P: Presenter> Compositor<P> {
    pub(super) fn pointer_state(&self) -> PointerState {
        PointerState {
            is_locked: self.is_pointer_locked(),
            cursor: match self.seat.cursor {
                Cursor::Shape(shape) => name(shape),
                Cursor::Image(..) | Cursor::Hidden => "none",
            },
        }
    }

    pub(super) fn is_pointer_locked(&self) -> bool {
        let active = self.seat.constraints.active();
        active.is_some_and(|constraint| matches!(constraint.hold, Hold::Locked(_)))
    }

    /// Whether the client of `resource` is the one below the pointer.
    pub(super) fn has_pointer(&self, resource: &impl Resource) -> bool {
        self.surface(self.seat.pointer_focus)
            .is_some_and(|surface| surface.id().same_client_as(&resource.id()))
    }

    pub(super) fn set_cursor(&mut self, cursor: Cursor) {
        self.seat.cursor = cursor;
        self.scene.set_cursor(match cursor {
            Cursor::Image(id, hotspot) => Some((id, hotspot)),
            Cursor::Shape(_) | Cursor::Hidden => None,
        });
        self.dirty = true;
    }

    /// A constraint only holds while the pointer is on its surface.
    pub(super) fn update_constraints(&mut self) {
        let focus = self.seat.pointer_focus;
        self.seat.constraints.0.retain_mut(|constraint| {
            let is_active = focus == Some(constraint.surface);
            if is_active == constraint.is_active {
                return true;
            }
            constraint.set_active(is_active);
            is_active || constraint.persists
        });
    }

    /// Brings a position back where the pointer may go.
    pub(super) fn confine(&self, position: (f64, f64)) -> (f64, f64) {
        let Some(constraint) = self.seat.constraints.active() else {
            return position;
        };
        let Some(area) = self.area(constraint.surface) else {
            return position;
        };
        let moved = |rect: &Rect| {
            let (x, y) = (area.x.saturating_add(rect.x), area.y.saturating_add(rect.y));
            Rect::new(x, y, rect.width, rect.height)
        };
        let allowed: Vec<_> = match &constraint.region {
            Some(region) => region
                .iter()
                .filter_map(|rect| intersection(moved(rect), area))
                .collect(),
            None => vec![area],
        };
        let distance = |point: &(f64, f64)| (point.0 - position.0).hypot(point.1 - position.1);
        allowed
            .into_iter()
            .map(|rect| closest(rect, position))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .unwrap_or(position)
    }

    pub(super) fn send_relative(&self, (dx, dy): (f64, f64), time: u32) {
        let Some(surface) = self.surface(self.seat.pointer_focus) else {
            return;
        };
        let time = u64::from(time) * 1000;
        for relative in of_client(&self.seat.relative_pointers, &surface) {
            relative.relative_motion((time >> 32) as u32, time as u32, dx, dy, dx, dy);
        }
    }

    fn add_constraint(
        &mut self,
        manager: &ZwpPointerConstraintsV1,
        surface: &WlSurface,
        region: Option<&WlRegion>,
        lifetime: WEnum<Lifetime>,
        hold: Hold,
    ) {
        let surface = surface.data::<SurfaceId>().copied().unwrap_or_default();
        let constraints = &mut self.seat.constraints.0;
        if constraints.iter().any(|other| other.surface == surface) {
            manager.post_error(
                zwp_pointer_constraints_v1::Error::AlreadyConstrained,
                "the surface already holds the pointer",
            );
            return;
        }
        constraints.push(Constraint {
            surface,
            hold,
            region: region.map(super::surfaces::rectangles),
            hint: None,
            persists: lifetime == WEnum::Value(Lifetime::Persistent),
            is_active: false,
        });
        self.update_constraints();
    }

    fn set_region(&mut self, id: &ObjectId, region: Option<&WlRegion>) {
        // At once, instead of with the next image: Wine does not wait for it.
        if let Some(constraint) = self.seat.constraints.find(id) {
            constraint.region = region.map(super::surfaces::rectangles);
        }
    }

    fn remove_constraint(&mut self, id: &ObjectId) {
        let constraints = &mut self.seat.constraints.0;
        let Some(index) = constraints.iter().position(|other| other.id() == *id) else {
            return;
        };
        let constraint = constraints.remove(index);
        let hint = constraint.hint.filter(|_| constraint.is_active);
        if let (Some((x, y)), Some(area)) = (hint, self.area(constraint.surface)) {
            let position = (f64::from(area.x) + x, f64::from(area.y) + y);
            let monitor = Rect::new(0, 0, self.monitor.width, self.monitor.height);
            self.place_pointer(closest(monitor, position));
            self.refresh_pointer_focus();
        }
    }
}

macro_rules! global {
    ($interface:ty) => {
        impl<P: Presenter> GlobalDispatch<$interface, ()> for Compositor<P> {
            fn bind(
                _: &mut Self,
                _: &DisplayHandle,
                _: &Client,
                resource: New<$interface>,
                (): &(),
                init: &mut DataInit<'_, Self>,
            ) {
                init.init(resource, ());
            }
        }
    };
}
pub(super) use global;

global!(ZwpPointerConstraintsV1);
global!(ZwpRelativePointerManagerV1);
global!(WpCursorShapeManagerV1);

impl<P: Presenter> Dispatch<ZwpPointerConstraintsV1, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        manager: &ZwpPointerConstraintsV1,
        request: zwp_pointer_constraints_v1::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            zwp_pointer_constraints_v1::Request::LockPointer {
                id,
                surface,
                region,
                lifetime,
                ..
            } => {
                let hold = Hold::Locked(init.init(id, ()));
                state.add_constraint(manager, &surface, region.as_ref(), lifetime, hold);
            }
            zwp_pointer_constraints_v1::Request::ConfinePointer {
                id,
                surface,
                region,
                lifetime,
                ..
            } => {
                let hold = Hold::Confined(init.init(id, ()));
                state.add_constraint(manager, &surface, region.as_ref(), lifetime, hold);
            }
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<ZwpLockedPointerV1, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        locked: &ZwpLockedPointerV1,
        request: zwp_locked_pointer_v1::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        match request {
            zwp_locked_pointer_v1::Request::SetCursorPositionHint {
                surface_x,
                surface_y,
            } => {
                if let Some(constraint) = state.seat.constraints.find(&locked.id()) {
                    constraint.hint = Some((surface_x, surface_y));
                }
            }
            zwp_locked_pointer_v1::Request::SetRegion { region } => {
                state.set_region(&locked.id(), region.as_ref());
            }
            _ => {}
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, locked: &ZwpLockedPointerV1, (): &()) {
        state.remove_constraint(&locked.id());
    }
}

impl<P: Presenter> Dispatch<ZwpConfinedPointerV1, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        confined: &ZwpConfinedPointerV1,
        request: zwp_confined_pointer_v1::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let zwp_confined_pointer_v1::Request::SetRegion { region } = request {
            state.set_region(&confined.id(), region.as_ref());
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, confined: &ZwpConfinedPointerV1, (): &()) {
        state.remove_constraint(&confined.id());
    }
}

impl<P: Presenter> Dispatch<ZwpRelativePointerManagerV1, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ZwpRelativePointerManagerV1,
        request: zwp_relative_pointer_manager_v1::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let zwp_relative_pointer_manager_v1::Request::GetRelativePointer { id, .. } = request {
            state.seat.relative_pointers.push(init.init(id, ()));
        }
    }
}

impl<P: Presenter> Dispatch<ZwpRelativePointerV1, ()> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ZwpRelativePointerV1,
        _: zwp_relative_pointer_v1::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }

    fn destroyed(state: &mut Self, _: ClientId, relative: &ZwpRelativePointerV1, (): &()) {
        let pointers = &mut state.seat.relative_pointers;
        pointers.retain(|other| other != relative);
    }
}

impl<P: Presenter> Dispatch<WpCursorShapeManagerV1, ()> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WpCursorShapeManagerV1,
        request: wp_cursor_shape_manager_v1::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wp_cursor_shape_manager_v1::Request::GetPointer {
                cursor_shape_device,
                ..
            }
            | wp_cursor_shape_manager_v1::Request::GetTabletToolV2 {
                cursor_shape_device,
                ..
            } => {
                init.init(cursor_shape_device, ());
            }
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<WpCursorShapeDeviceV1, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        device: &WpCursorShapeDeviceV1,
        request: wp_cursor_shape_device_v1::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let wp_cursor_shape_device_v1::Request::SetShape { shape, .. } = request else {
            return;
        };
        match shape {
            WEnum::Value(shape) if state.has_pointer(device) => {
                state.set_cursor(Cursor::Shape(shape));
            }
            WEnum::Value(_) => {}
            WEnum::Unknown(_) => device.post_error(
                wp_cursor_shape_device_v1::Error::InvalidShape,
                "unknown cursor",
            ),
        }
    }
}

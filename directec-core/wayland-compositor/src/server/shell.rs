// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! `xdg_shell`: windows and menus.
//!
//! Minimising is ignored on purpose: a phone has no task bar to bring the
//! window back from, and the protocol lets the compositor decide.

use super::{Compositor, Presenter};
use crate::scene::{Rect, SurfaceId};
use std::sync::Mutex;
use wayland_protocols::xdg::shell::server::{
    xdg_popup::{self, XdgPopup},
    xdg_positioner::{self, Anchor, Gravity, XdgPositioner},
    xdg_surface::{self, XdgSurface},
    xdg_toplevel::{self, XdgToplevel},
    xdg_wm_base::{self, XdgWmBase},
};
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
    WEnum,
};

/// Shell objects of a surface.
pub(super) struct Window {
    surface: XdgSurface,
    kind: Kind,
    /// The first configuration is sent after the first commit.
    configured: bool,
    maximised: bool,
    fullscreen: bool,
}

enum Kind {
    None,
    Toplevel(XdgToplevel),
    Popup(XdgPopup, Rect),
}

/// Placement rules of a menu.
#[derive(Debug, Clone, Copy)]
pub(super) struct Placement {
    size: (i32, i32),
    anchor_rect: Rect,
    anchor: Anchor,
    gravity: Gravity,
    offset: (i32, i32),
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            size: (0, 0),
            anchor_rect: Rect::default(),
            anchor: Anchor::None,
            gravity: Gravity::None,
            offset: (0, 0),
        }
    }
}

impl Placement {
    /// Position relative to the window of the parent.
    fn rect(&self) -> Rect {
        /// -1, 0 or 1 for the left, middle or right, then the same vertically.
        fn sides(left: bool, right: bool, top: bool, bottom: bool) -> (i32, i32) {
            (
                i32::from(right) - i32::from(left),
                i32::from(bottom) - i32::from(top),
            )
        }
        let anchor = sides(
            matches!(
                self.anchor,
                Anchor::Left | Anchor::TopLeft | Anchor::BottomLeft
            ),
            matches!(
                self.anchor,
                Anchor::Right | Anchor::TopRight | Anchor::BottomRight
            ),
            matches!(
                self.anchor,
                Anchor::Top | Anchor::TopLeft | Anchor::TopRight
            ),
            matches!(
                self.anchor,
                Anchor::Bottom | Anchor::BottomLeft | Anchor::BottomRight
            ),
        );
        let gravity = sides(
            matches!(
                self.gravity,
                Gravity::Left | Gravity::TopLeft | Gravity::BottomLeft
            ),
            matches!(
                self.gravity,
                Gravity::Right | Gravity::TopRight | Gravity::BottomRight
            ),
            matches!(
                self.gravity,
                Gravity::Top | Gravity::TopLeft | Gravity::TopRight
            ),
            matches!(
                self.gravity,
                Gravity::Bottom | Gravity::BottomLeft | Gravity::BottomRight
            ),
        );
        let place = |start: i32, length: i32, anchor: i32, gravity: i32, size: i32, offset: i32| {
            start + length * (anchor + 1) / 2 + size * (gravity - 1) / 2 + offset
        };
        let (width, height) = self.size;
        let from = self.anchor_rect;
        Rect::new(
            place(
                from.x,
                from.width,
                anchor.0,
                gravity.0,
                width,
                self.offset.0,
            ),
            place(
                from.y,
                from.height,
                anchor.1,
                gravity.1,
                height,
                self.offset.1,
            ),
            width,
            height,
        )
    }
}

impl<P: Presenter> Compositor<P> {
    fn window(&mut self, id: SurfaceId) -> Option<&mut Window> {
        self.surfaces.get_mut(&id)?.shell.as_mut()
    }

    /// Answers the first commit of a window, after which it may draw.
    pub(super) fn configure_if_new(&mut self, id: SurfaceId) {
        if self.window(id).is_some_and(|window| !window.configured) {
            self.configure(id);
        }
    }

    fn configure(&mut self, id: SurfaceId) {
        let serial = self.next_serial();
        let monitor = self.monitor;
        let Some(window) = self.window(id) else {
            return;
        };
        match &window.kind {
            Kind::None => return,
            Kind::Toplevel(toplevel) => {
                let mut states = vec![xdg_toplevel::State::Activated];
                if window.maximised {
                    states.push(xdg_toplevel::State::Maximized);
                }
                if window.fullscreen {
                    states.push(xdg_toplevel::State::Fullscreen);
                }
                let (width, height) = if window.maximised || window.fullscreen {
                    (monitor.width, monitor.height)
                } else {
                    // The program chooses.
                    (0, 0)
                };
                let states = states
                    .into_iter()
                    .flat_map(|state| u32::from(state).to_ne_bytes())
                    .collect();
                toplevel.configure(width, height, states);
            }
            Kind::Popup(popup, rect) => {
                popup.configure(rect.x, rect.y, rect.width, rect.height);
            }
        }
        window.surface.configure(serial);
        window.configured = true;
    }

    fn resize(&mut self, id: SurfaceId, change: impl FnOnce(&mut Window)) {
        let Some(window) = self.window(id) else {
            return;
        };
        change(window);
        let (configured, at_origin) = (window.configured, window.maximised || window.fullscreen);
        if let Some(surface) = self.scene.get_mut(id) {
            surface.fullscreen = at_origin;
        }
        self.dirty = true;
        if configured {
            self.configure(id);
        }
    }

    fn close_role(&mut self, id: SurfaceId) {
        if let Some(window) = self.window(id) {
            window.kind = Kind::None;
            window.configured = false;
        }
        self.scene.clear_role(id);
        self.dirty = true;
    }
}

impl<P: Presenter> GlobalDispatch<XdgWmBase, ()> for Compositor<P> {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<XdgWmBase>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl<P: Presenter> Dispatch<XdgWmBase, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &XdgWmBase,
        request: xdg_wm_base::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            xdg_wm_base::Request::CreatePositioner { id } => {
                init.init(id, Mutex::new(Placement::default()));
            }
            xdg_wm_base::Request::GetXdgSurface { id, surface } => {
                let surface_id = surface.data::<SurfaceId>().copied().unwrap_or_default();
                let xdg_surface = init.init(id, surface_id);
                if state.scene.has_role(surface_id) {
                    resource.post_error(xdg_wm_base::Error::Role, "the surface has a role");
                    return;
                }
                if let Some(owner) = state.surfaces.get_mut(&surface_id) {
                    owner.shell = Some(Window {
                        surface: xdg_surface,
                        kind: Kind::None,
                        configured: false,
                        maximised: false,
                        fullscreen: false,
                    });
                }
            }
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<XdgPositioner, Mutex<Placement>> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        resource: &XdgPositioner,
        request: xdg_positioner::Request,
        placement: &Mutex<Placement>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let Ok(mut placement) = placement.lock() else {
            return;
        };
        match request {
            xdg_positioner::Request::SetSize { width, height } if width > 0 && height > 0 => {
                placement.size = (width, height);
            }
            xdg_positioner::Request::SetAnchorRect {
                x,
                y,
                width,
                height,
            } if width >= 0 && height >= 0 => {
                placement.anchor_rect = Rect::new(x, y, width, height);
            }
            xdg_positioner::Request::SetSize { .. }
            | xdg_positioner::Request::SetAnchorRect { .. } => {
                resource.post_error(xdg_positioner::Error::InvalidInput, "negative size");
            }
            xdg_positioner::Request::SetAnchor {
                anchor: WEnum::Value(anchor),
            } => placement.anchor = anchor,
            xdg_positioner::Request::SetGravity {
                gravity: WEnum::Value(gravity),
            } => placement.gravity = gravity,
            xdg_positioner::Request::SetOffset { x, y } => placement.offset = (x, y),
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<XdgSurface, SurfaceId> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &XdgSurface,
        request: xdg_surface::Request,
        &id: &SurfaceId,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            xdg_surface::Request::GetToplevel { id: toplevel } => {
                let toplevel = init.init(toplevel, id);
                if let Some(window) = state.window(id) {
                    window.kind = Kind::Toplevel(toplevel);
                }
                state.scene.set_toplevel(id);
            }
            xdg_surface::Request::GetPopup {
                id: popup,
                parent,
                positioner,
            } => {
                let popup = init.init(popup, id);
                let parent = parent.and_then(|parent| parent.data::<SurfaceId>().copied());
                let rect = positioner
                    .data::<Mutex<Placement>>()
                    .and_then(|placement| Some(placement.lock().ok()?.rect()))
                    .unwrap_or_default();
                let Some(parent) = parent.filter(|&parent| parent != id) else {
                    resource.post_error(xdg_surface::Error::NotConstructed, "no parent");
                    return;
                };
                if let Some(window) = state.window(id) {
                    window.kind = Kind::Popup(popup, rect);
                }
                state.scene.set_popup(id, parent, rect.x, rect.y);
            }
            xdg_surface::Request::SetWindowGeometry {
                x,
                y,
                width,
                height,
            } => {
                if width <= 0 || height <= 0 {
                    resource.post_error(xdg_surface::Error::InvalidSize, "empty window");
                } else if let Some(surface) = state.surfaces.get_mut(&id) {
                    surface.pending.window = Some(Rect::new(x, y, width, height));
                }
            }
            _ => {}
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, _: &XdgSurface, &id: &SurfaceId) {
        state.close_role(id);
        if let Some(surface) = state.surfaces.get_mut(&id) {
            surface.shell = None;
        }
    }
}

impl<P: Presenter> Dispatch<XdgToplevel, SurfaceId> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &XdgToplevel,
        request: xdg_toplevel::Request,
        &id: &SurfaceId,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        match request {
            xdg_toplevel::Request::SetFullscreen { .. } => {
                state.resize(id, |window| window.fullscreen = true);
            }
            xdg_toplevel::Request::UnsetFullscreen => {
                state.resize(id, |window| window.fullscreen = false);
            }
            xdg_toplevel::Request::SetMaximized => {
                state.resize(id, |window| window.maximised = true);
            }
            xdg_toplevel::Request::UnsetMaximized => {
                state.resize(id, |window| window.maximised = false);
            }
            _ => {}
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, _: &XdgToplevel, &id: &SurfaceId) {
        state.close_role(id);
    }
}

impl<P: Presenter> Dispatch<XdgPopup, SurfaceId> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &XdgPopup,
        request: xdg_popup::Request,
        &id: &SurfaceId,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let xdg_popup::Request::Reposition { positioner, token } = request {
            let rect = positioner
                .data::<Mutex<Placement>>()
                .and_then(|placement| Some(placement.lock().ok()?.rect()));
            let Some(rect) = rect else {
                return;
            };
            if let Some(Window {
                kind: Kind::Popup(_, current),
                ..
            }) = state.window(id)
            {
                *current = rect;
            }
            state.scene.move_popup(id, rect.x, rect.y);
            state.dirty = true;
            resource.repositioned(token);
            state.configure(id);
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, _: &XdgPopup, &id: &SurfaceId) {
        state.close_role(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_opens_below_its_button() {
        let placement = Placement {
            size: (200, 300),
            anchor_rect: Rect::new(10, 20, 80, 24),
            anchor: Anchor::BottomLeft,
            gravity: Gravity::BottomRight,
            offset: (0, 2),
        };
        assert_eq!(placement.rect(), Rect::new(10, 46, 200, 300));
    }

    #[test]
    fn without_rules_a_menu_is_centred_on_its_anchor() {
        let placement = Placement {
            size: (20, 10),
            anchor_rect: Rect::new(0, 0, 100, 50),
            ..Placement::default()
        };
        assert_eq!(placement.rect(), Rect::new(40, 20, 20, 10));
    }

    #[test]
    fn a_menu_can_open_towards_the_top_left() {
        let placement = Placement {
            size: (20, 10),
            anchor_rect: Rect::new(50, 50, 0, 0),
            anchor: Anchor::TopLeft,
            gravity: Gravity::TopLeft,
            offset: (0, 0),
        };
        assert_eq!(placement.rect(), Rect::new(30, 40, 20, 10));
    }
}

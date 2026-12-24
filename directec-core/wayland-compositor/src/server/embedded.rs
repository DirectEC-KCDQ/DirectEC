// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use super::{Compositor, Presenter};
use crate::scene::SurfaceId;
use directec_buffer_protocol::window::server::{
    directec_embedded_surface_v1::{self, DirectecEmbeddedSurfaceV1},
    directec_window_manager_v1::{self, DirectecWindowManagerV1},
};
use std::collections::HashMap;
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};

struct Shown {
    surface: SurfaceId,
    manager: DirectecWindowManagerV1,
    origin: (i32, i32),
}

struct Place {
    window: u32,
    position: (i32, i32),
}

#[derive(Default)]
pub(super) struct Embedded {
    windows: HashMap<u32, Shown>,
    images: HashMap<SurfaceId, Option<Place>>,
}

impl Embedded {
    pub(super) fn forget(&mut self, id: SurfaceId) {
        self.windows.retain(|_, shown| shown.surface != id);
        self.images.remove(&id);
    }
}

impl<P: Presenter> Compositor<P> {
    fn place(&mut self, image: SurfaceId) {
        let Some(Some(place)) = self.embedded.images.get(&image) else {
            return;
        };
        let (window, position) = (place.window, place.position);
        let Some(shown) = self.embedded.windows.get(&window) else {
            self.leave_window(image);
            return;
        };
        let (parent, origin) = (shown.surface, shown.origin);
        let current = self.surfaces.get(&image).and_then(|state| state.parent);
        if current != Some(parent) {
            self.leave_window(image);
            if !self.scene.set_subsurface(image, parent) {
                return;
            }
            if let Some(state) = self.surfaces.get_mut(&image) {
                state.parent = Some(parent);
                state.synchronised = false;
            }
            if let Some(state) = self.surfaces.get_mut(&parent) {
                state.children.push(image);
            }
        }
        self.scene.move_subsurface(
            image,
            origin.0.saturating_add(position.0),
            origin.1.saturating_add(position.1),
        );
        self.dirty = true;
        self.ask_contents(window);
    }

    fn leave_window(&mut self, image: SurfaceId) {
        let parent = (self.surfaces.get_mut(&image)).and_then(|state| state.parent.take());
        if let Some(state) = parent.and_then(|parent| self.surfaces.get_mut(&parent)) {
            state.children.retain(|&child| child != image);
        }
        self.scene.clear_role(image);
        self.dirty = true;
    }

    fn ask_contents(&mut self, window: u32) {
        let Some(shown) = self.embedded.windows.get(&window) else {
            return;
        };
        let is_empty =
            (self.surfaces.get(&shown.surface)).is_some_and(|state| state.buffer_size.is_none());
        if is_empty {
            shown.manager.contents_needed(window);
        }
    }

    fn images_of(&self, window: u32) -> Vec<SurfaceId> {
        let wanted = |place: &Option<Place>| place.as_ref().is_some_and(|p| p.window == window);
        let images = self.embedded.images.iter();
        let mut images: Vec<_> = images
            .filter(|(_, place)| wanted(place))
            .map(|(&image, _)| image)
            .collect();
        images.sort_unstable();
        images
    }
}

impl<P: Presenter> GlobalDispatch<DirectecWindowManagerV1, ()> for Compositor<P> {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<DirectecWindowManagerV1>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl<P: Presenter> Dispatch<DirectecWindowManagerV1, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &DirectecWindowManagerV1,
        request: directec_window_manager_v1::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            directec_window_manager_v1::Request::SetWindow {
                surface,
                window,
                x,
                y,
            } => {
                let surface = surface.data::<SurfaceId>().copied().unwrap_or_default();
                state.embedded.windows.insert(
                    window,
                    Shown {
                        surface,
                        manager: resource.clone(),
                        origin: (x, y),
                    },
                );
                for image in state.images_of(window) {
                    state.place(image);
                }
            }
            directec_window_manager_v1::Request::Embed { id, surface } => {
                let image = surface.data::<SurfaceId>().copied().unwrap_or_default();
                init.init(id, image);
                if state.scene.has_role(image) || state.embedded.images.contains_key(&image) {
                    resource.post_error(
                        directec_window_manager_v1::Error::Role,
                        "the surface already has a role",
                    );
                } else {
                    state.embedded.images.insert(image, None);
                }
            }
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<DirectecEmbeddedSurfaceV1, SurfaceId> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &DirectecEmbeddedSurfaceV1,
        request: directec_embedded_surface_v1::Request,
        &image: &SurfaceId,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let directec_embedded_surface_v1::Request::Place { window, x, y } = request {
            if let Some(place) = state.embedded.images.get_mut(&image) {
                *place = Some(Place {
                    window,
                    position: (x, y),
                });
                state.place(image);
            }
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, _: &DirectecEmbeddedSurfaceV1, &image: &SurfaceId) {
        if state.embedded.images.remove(&image).is_some() {
            state.leave_window(image);
        }
    }
}

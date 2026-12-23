// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! `wl_compositor`, `wl_subcompositor`, `wl_shm` and `wp_viewporter`.

use super::{ChildChange, Compositor, Image, Pending, Presenter, SurfaceState};
use crate::scene::{Crop, Rect, SurfaceId};
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use wayland_protocols::wp::viewporter::server::{
    wp_viewport::{self, WpViewport},
    wp_viewporter::{self, WpViewporter},
};
use wayland_server::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_callback::{self, WlCallback},
    wl_compositor::{self, WlCompositor},
    wl_region::{self, WlRegion},
    wl_shm::{self, WlShm},
    wl_shm_pool::{self, WlShmPool},
    wl_subcompositor::{self, WlSubcompositor},
    wl_subsurface::{self, WlSubsurface},
    wl_surface::{self, WlSurface},
};
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
    WEnum, Weak,
};

/// Rectangles of a region; a subtraction removes the ones it fully covers,
/// enough for the plain rectangles sent by Wine.
#[derive(Default)]
pub(super) struct Region(Mutex<Vec<Rect>>);

impl Region {
    fn rectangles(&self) -> Vec<Rect> {
        self.0
            .lock()
            .map(|rectangles| rectangles.clone())
            .unwrap_or_default()
    }
}

/// Empty for the region of a client that broke the protocol.
pub(super) fn rectangles(region: &WlRegion) -> Vec<Rect> {
    region
        .data::<Region>()
        .map(Region::rectangles)
        .unwrap_or_default()
}

pub(super) struct Pool {
    file: Arc<File>,
    size: AtomicI32,
}

/// Image inside of a shared file.
pub(super) struct ShmBuffer {
    file: Arc<File>,
    offset: u64,
    width: i32,
    height: i32,
    stride: i32,
    has_alpha: bool,
}

/// Larger than any phone or television screen.
const MAX_SIDE: i32 = 16_384;

impl ShmBuffer {
    /// `None` when the client shrank the file behind our back.
    pub(super) fn read<'a>(&self, pixels: &'a mut Vec<u8>) -> Option<Image<'a>> {
        let length = usize::try_from(i64::from(self.stride) * i64::from(self.height)).ok()?;
        // Checked before allocating: the size of the pool is only a claim.
        if self.offset + length as u64 > self.file.metadata().ok()?.len() {
            return None;
        }
        pixels.resize(length, 0);
        self.file.read_exact_at(pixels, self.offset).ok()?;
        Some(Image {
            width: self.width,
            height: self.height,
            stride: self.stride,
            has_alpha: self.has_alpha,
            pixels,
        })
    }
}

impl<P: Presenter> GlobalDispatch<WlCompositor, ()> for Compositor<P> {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<WlCompositor>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl<P: Presenter> Dispatch<WlCompositor, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &WlCompositor,
        request: wl_compositor::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_compositor::Request::CreateSurface { id } => {
                let surface = state.add_surface();
                let resource = init.init(id, surface);
                state.surfaces.insert(
                    surface,
                    SurfaceState {
                        resource,
                        next: None,
                        sync: None,
                        commits: 0,
                        pending: Pending::default(),
                        cached: None,
                        parent: None,
                        children: Vec::new(),
                        synchronised: false,
                        viewport: None,
                        buffer_size: None,
                        is_view: false,
                        is_free: false,
                        had_its_turn: false,
                        scale: 1,
                        source: None,
                        destination: None,
                        shell: None,
                    },
                );
            }
            wl_compositor::Request::CreateRegion { id } => {
                init.init(id, Region::default());
            }
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<WlRegion, Region> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlRegion,
        request: wl_region::Request,
        region: &Region,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let Ok(mut rectangles) = region.0.lock() else {
            return;
        };
        match request {
            wl_region::Request::Add {
                x,
                y,
                width,
                height,
            } => rectangles.push(Rect::new(x, y, width, height)),
            wl_region::Request::Subtract {
                x,
                y,
                width,
                height,
            } => rectangles.retain(|r| {
                !(r.x >= x
                    && r.y >= y
                    && r.x.saturating_add(r.width) <= x.saturating_add(width)
                    && r.y.saturating_add(r.height) <= y.saturating_add(height))
            }),
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<WlSurface, SurfaceId> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &WlSurface,
        request: wl_surface::Request,
        &id: &SurfaceId,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let wl_surface::Request::Frame { callback } = request {
            let callback = init.init(callback, ());
            if let Some(surface) = state.surfaces.get_mut(&id) {
                surface.pending.callbacks.push(callback);
            }
            return;
        }
        let Some(surface) = state.surfaces.get_mut(&id) else {
            return;
        };
        match request {
            wl_surface::Request::Attach { buffer, .. } => {
                let replaced = surface.pending.buffer.replace(buffer);
                if let Some(Some(replaced)) = replaced {
                    replaced.release();
                }
            }
            wl_surface::Request::SetInputRegion { region } => {
                surface.pending.input = Some(region.and_then(|region| {
                    let region = region.data::<Region>()?;
                    Some(region.rectangles())
                }));
            }
            wl_surface::Request::SetBufferScale { scale } if scale > 0 => {
                surface.pending.scale = Some(scale);
            }
            wl_surface::Request::SetBufferScale { .. } => {
                resource.post_error(wl_surface::Error::InvalidScale, "scale must be positive");
            }
            wl_surface::Request::Commit => state.commit(id),
            // Damage and opacity are hints; rotation is never used by Wine.
            _ => {}
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, _: &WlSurface, &id: &SurfaceId) {
        state.remove_surface(id);
    }
}

impl<P: Presenter> Dispatch<WlCallback, ()> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlCallback,
        _: wl_callback::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

impl<P: Presenter> GlobalDispatch<WlSubcompositor, ()> for Compositor<P> {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<WlSubcompositor>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl<P: Presenter> Dispatch<WlSubcompositor, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &WlSubcompositor,
        request: wl_subcompositor::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let wl_subcompositor::Request::GetSubsurface {
            id,
            surface,
            parent,
        } = request
        else {
            return;
        };
        let child = surface.data::<SurfaceId>().copied().unwrap_or_default();
        let parent = parent.data::<SurfaceId>().copied().unwrap_or_default();
        init.init(id, child);
        if state.scene.has_role(child) || !state.scene.set_subsurface(child, parent) {
            resource.post_error(
                wl_subcompositor::Error::BadSurface,
                "the surface already has a role or would be its own parent",
            );
            return;
        }
        if let Some(surface) = state.surfaces.get_mut(&child) {
            surface.parent = Some(parent);
            surface.synchronised = true;
        }
        if let Some(surface) = state.surfaces.get_mut(&parent) {
            surface.children.push(child);
        }
    }
}

impl<P: Presenter> Dispatch<WlSubsurface, SurfaceId> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &WlSubsurface,
        request: wl_subsurface::Request,
        &id: &SurfaceId,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let Some(surface) = state.surfaces.get_mut(&id) else {
            return;
        };
        let parent = surface.parent;
        let above = matches!(request, wl_subsurface::Request::PlaceAbove { .. });
        let change = match request {
            wl_subsurface::Request::SetPosition { x, y } => ChildChange::Move(id, x, y),
            wl_subsurface::Request::PlaceAbove { sibling }
            | wl_subsurface::Request::PlaceBelow { sibling } => {
                let reference = sibling.data::<SurfaceId>().copied().unwrap_or_default();
                let is_sibling = state
                    .surfaces
                    .get(&reference)
                    .is_some_and(|other| other.parent == parent);
                if reference == id || !(is_sibling || Some(reference) == parent) {
                    resource.post_error(wl_subsurface::Error::BadSurface, "not a sibling");
                    return;
                }
                ChildChange::Restack {
                    child: id,
                    reference,
                    above,
                }
            }
            wl_subsurface::Request::SetSync => {
                surface.synchronised = true;
                return;
            }
            wl_subsurface::Request::SetDesync => {
                surface.synchronised = false;
                if !state.is_synchronised(id) {
                    let cached = state
                        .surfaces
                        .get_mut(&id)
                        .and_then(|surface| surface.cached.take());
                    if let Some(cached) = cached {
                        state.apply(id, cached);
                    }
                }
                return;
            }
            _ => return,
        };
        if let Some(parent) = parent.and_then(|parent| state.surfaces.get_mut(&parent)) {
            parent.pending.children.push(change);
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, _: &WlSubsurface, &id: &SurfaceId) {
        let parent = state
            .surfaces
            .get_mut(&id)
            .and_then(|surface| surface.parent.take());
        if let Some(parent) = parent.and_then(|parent| state.surfaces.get_mut(&parent)) {
            parent.children.retain(|&child| child != id);
        }
        state.scene.clear_role(id);
        state.dirty = true;
    }
}

impl<P: Presenter> GlobalDispatch<WlShm, ()> for Compositor<P> {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<WlShm>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        let shm = init.init(resource, ());
        shm.format(wl_shm::Format::Argb8888);
        shm.format(wl_shm::Format::Xrgb8888);
    }
}

impl<P: Presenter> Dispatch<WlShm, ()> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        resource: &WlShm,
        request: wl_shm::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let wl_shm::Request::CreatePool { id, fd, size } = request {
            init.init(
                id,
                Pool {
                    file: Arc::new(File::from(fd)),
                    size: AtomicI32::new(size),
                },
            );
            if size <= 0 {
                resource.post_error(wl_shm::Error::InvalidStride, "invalid pool size");
            }
        }
    }
}

impl<P: Presenter> Dispatch<WlShmPool, Pool> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        resource: &WlShmPool,
        request: wl_shm_pool::Request,
        pool: &Pool,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_shm_pool::Request::CreateBuffer {
                id,
                offset,
                width,
                height,
                stride,
                format,
            } => {
                let end = i64::from(offset) + i64::from(stride) * i64::from(height);
                let valid = offset >= 0
                    && (1..=MAX_SIDE).contains(&width)
                    && (1..=MAX_SIDE).contains(&height)
                    && i64::from(stride) >= i64::from(width) * 4
                    && end <= i64::from(pool.size.load(Ordering::Relaxed));
                init.init(
                    id,
                    ShmBuffer {
                        file: pool.file.clone(),
                        offset: u64::try_from(offset).unwrap_or(0),
                        width,
                        height,
                        stride,
                        has_alpha: format == WEnum::Value(wl_shm::Format::Argb8888),
                    },
                );
                let known = matches!(
                    format,
                    WEnum::Value(wl_shm::Format::Argb8888 | wl_shm::Format::Xrgb8888)
                );
                if !known {
                    resource.post_error(wl_shm::Error::InvalidFormat, "unknown format");
                } else if !valid {
                    resource.post_error(wl_shm::Error::InvalidStride, "outside of the pool");
                }
            }
            wl_shm_pool::Request::Resize { size } => {
                // The protocol only allows growing.
                pool.size.fetch_max(size, Ordering::Relaxed);
            }
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<WlBuffer, ShmBuffer> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlBuffer,
        _: wl_buffer::Request,
        _: &ShmBuffer,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

impl<P: Presenter> GlobalDispatch<WpViewporter, ()> for Compositor<P> {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<WpViewporter>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl<P: Presenter> Dispatch<WpViewporter, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &WpViewporter,
        request: wp_viewporter::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let wp_viewporter::Request::GetViewport { id, surface } = request else {
            return;
        };
        let viewport = init.init(id, surface.downgrade());
        let owner = surface
            .data::<SurfaceId>()
            .and_then(|id| state.surfaces.get_mut(id));
        if let Some(owner) = owner {
            if owner.viewport.is_some() {
                resource.post_error(
                    wp_viewporter::Error::ViewportExists,
                    "the surface already has a viewport",
                );
            } else {
                owner.viewport = Some(viewport);
            }
        }
    }
}

impl<P: Presenter> Dispatch<WpViewport, Weak<WlSurface>> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &WpViewport,
        request: wp_viewport::Request,
        surface: &Weak<WlSurface>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let owner = surface.upgrade().ok().and_then(|surface| {
            let id = *surface.data::<SurfaceId>()?;
            state.surfaces.get_mut(&id)
        });
        let Some(owner) = owner else {
            return;
        };
        // Minus one everywhere restores the default.
        match request {
            wp_viewport::Request::SetSource {
                x,
                y,
                width,
                height,
            } => {
                let crop = Crop {
                    x,
                    y,
                    width,
                    height,
                };
                if [x, y, width, height] == [-1.0; 4] {
                    owner.pending.source = Some(None);
                } else if x < 0.0 || y < 0.0 || width <= 0.0 || height <= 0.0 {
                    resource.post_error(wp_viewport::Error::BadValue, "invalid source");
                } else {
                    owner.pending.source = Some(Some(crop));
                }
            }
            wp_viewport::Request::SetDestination { width, height } => {
                if (width, height) == (-1, -1) {
                    owner.pending.destination = Some(None);
                } else if width <= 0 || height <= 0 {
                    resource.post_error(wp_viewport::Error::BadValue, "invalid destination");
                } else {
                    owner.pending.destination = Some(Some((width, height)));
                }
            }
            wp_viewport::Request::Destroy => {
                owner.viewport = None;
                owner.pending.source = Some(None);
                owner.pending.destination = Some(None);
            }
            _ => {}
        }
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Images rendered by the graphics processor: `directec_buffer_v1`.

use super::{Compositor, Finishing, Frame, FrameRate, Next, Presenter, SurfaceState};
use crate::scene::SurfaceId;
use directec_buffer_protocol::server::{
    directec_buffer_manager_v1::{self, DirectecBufferManagerV1},
    directec_surface_sync_v1::{self, DirectecSurfaceSyncV1},
};
use directec_buffer_protocol::{join_time, split_time};
use std::os::fd::{AsFd, OwnedFd};
use std::sync::Arc;
use wayland_server::protocol::wl_buffer::{self, WlBuffer};
use wayland_server::{
    backend::ClientId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};

pub(super) struct HardwareBuffer<H> {
    /// `None` only until the protocol error disconnects the client.
    image: Option<Arc<H>>,
    size: (i32, i32),
    is_hdr10: bool,
}

/// Gives back an image replaced before it was ever displayed. The graphics processor may still
/// be drawing it.
pub(super) fn drop_unshown<H>(sync: Option<&DirectecSurfaceSyncV1>, next: &mut Option<Next<H>>) {
    let Some(next) = next.take() else {
        return;
    };
    match (sync, next.frame.acquire) {
        (Some(sync), Some(drawn)) if next.buffer.is_alive() => {
            sync.released(&next.buffer, drawn.as_fd());
        }
        _ => next.buffer.release(),
    }
}

impl<H: Send + Sync + 'static> SurfaceState<H> {
    /// Returns `false` if `buffer` is not one of ours.
    pub(super) fn attach_hardware(
        &mut self,
        surface: SurfaceId,
        buffer: &WlBuffer,
        acquire: Option<OwnedFd>,
        target_time: Option<u64>,
    ) -> bool {
        let Some(data) = buffer.data::<HardwareBuffer<H>>() else {
            return false;
        };
        self.buffer_size = data.image.is_some().then_some(data.size);
        self.is_view = true;
        self.is_free = target_time.is_none() && self.sync.is_some();
        self.commits = self.commits.wrapping_add(1);
        self.next = data.image.clone().map(|image| Next {
            buffer: buffer.clone(),
            frame: Frame {
                surface,
                image,
                is_hdr10: data.is_hdr10,
                acquire,
                target_time,
                commit: self.commits,
            },
            is_over: false,
        });
        true
    }
}

impl<P: Presenter> Compositor<P> {
    pub(super) fn present(&mut self) {
        let layers = self.scene.layers();
        let mut frames = Vec::new();
        // Images of hidden surfaces wait until these become visible, but not their
        // programs: see `pass_refresh`.
        for layer in &layers {
            let Some(state) = self.surfaces.get_mut(&layer.surface) else {
                continue;
            };
            // Android only gives images back when the screen refreshes: a program that does not
            // follow it would soon have none left. Its newest one waits for the next refresh.
            if state.is_free && state.had_its_turn {
                continue;
            }
            if let Some(next) = state.next.take() {
                state.had_its_turn = state.is_free;
                self.on_screen
                    .entry(layer.surface)
                    .or_default()
                    .push_back(next.buffer);
                frames.push(next.frame);
            }
        }
        self.presenter.present(&layers, frames);
    }

    /// Whether a program waits for the next refresh: to show another image, or to go on although
    /// its window is hidden.
    pub(super) fn has_waiting_images(&self) -> bool {
        self.surfaces.values().any(|state| {
            let is_waiting = state.next.as_ref().is_some_and(|next| !next.is_over);
            state.had_its_turn || (state.sync.is_some() && is_waiting)
        })
    }

    /// Everyone has a turn again. Lets the programs without a visible window go on, one image
    /// at a time.
    pub(super) fn pass_refresh(&mut self, time: u64) {
        for state in self.surfaces.values_mut() {
            if std::mem::take(&mut state.had_its_turn) {
                self.dirty |= state.next.is_some();
                continue;
            }
            if let (Some(sync), Some(next)) = (&state.sync, &mut state.next) {
                if !std::mem::replace(&mut next.is_over, true) {
                    report(sync, next.frame.commit, time);
                }
            }
        }
    }

    pub(super) fn limit_frame_rate(&mut self, rate: FrameRate) {
        self.frame_rate = Some(rate);
        let syncs = self
            .surfaces
            .values()
            .filter_map(|state| state.sync.as_ref());
        syncs.for_each(|sync| tell_rate(sync, rate));
    }

    pub(super) fn finish_images(&mut self, finishing: Finishing) {
        self.finishing = Some(finishing);
        let syncs = self
            .surfaces
            .values()
            .filter_map(|state| state.sync.as_ref());
        syncs.for_each(|sync| tell_finishing(sync, finishing));
    }

    pub(super) fn retire(&mut self, surface: SurfaceId, fence: Option<OwnedFd>) {
        let Some(queue) = self.on_screen.get_mut(&surface) else {
            return;
        };
        let buffer = queue.pop_front();
        if queue.is_empty() {
            self.on_screen.remove(&surface);
        }
        // The client may have destroyed the buffer in the meantime.
        let Some(buffer) = buffer.filter(Resource::is_alive) else {
            return;
        };
        let sync = self
            .surfaces
            .get(&surface)
            .and_then(|state| state.sync.as_ref());
        match (sync, fence) {
            (Some(sync), Some(fence)) => sync.released(&buffer, fence.as_fd()),
            _ => buffer.release(),
        }
    }

    pub(super) fn report(&mut self, surface: SurfaceId, commit: u32, time: u64) {
        let sync = self
            .surfaces
            .get(&surface)
            .and_then(|state| state.sync.as_ref());
        if let Some(sync) = sync {
            report(sync, commit, time);
        }
    }
}

fn tell_rate(sync: &DirectecSurfaceSyncV1, rate: FrameRate) {
    if sync.version() >= directec_surface_sync_v1::EVT_FRAME_RATE_SINCE {
        sync.frame_rate(rate.limit, rate.refresh);
    }
}

fn tell_finishing(sync: &DirectecSurfaceSyncV1, finishing: Finishing) {
    if sync.version() >= directec_surface_sync_v1::EVT_FINISHING_SINCE {
        let sharpness = finishing.sharpness.map_or(-1, |percent| percent as i32);
        sync.finishing(finishing.images, sharpness);
    }
}

fn report(sync: &DirectecSurfaceSyncV1, commit: u32, time: u64) {
    let (high, low, nanoseconds) = split_time(time);
    sync.presented(commit, high, low, nanoseconds);
}

impl<P: Presenter> GlobalDispatch<DirectecBufferManagerV1, ()> for Compositor<P> {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<DirectecBufferManagerV1>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl<P: Presenter> Dispatch<DirectecBufferManagerV1, ()> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        resource: &DirectecBufferManagerV1,
        request: directec_buffer_manager_v1::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        use directec_buffer_manager_v1::{Error, Request};
        let is_hdr10 = matches!(request, Request::CreateHdr10Buffer { .. });
        match request {
            Request::CreateBuffer {
                id,
                socket,
                width,
                height,
            }
            | Request::CreateHdr10Buffer {
                id,
                socket,
                width,
                height,
            } => {
                let size = (width, height);
                let image = (width > 0 && height > 0)
                    .then(|| state.presenter.import(socket, size))
                    .flatten()
                    .map(Arc::new);
                let is_valid = image.is_some();
                let buffer = HardwareBuffer {
                    image,
                    size,
                    is_hdr10,
                };
                init.init(id, buffer);
                if !is_valid {
                    resource.post_error(Error::InvalidBuffer, "no usable image was received");
                }
            }
            Request::GetSurfaceSync { id, surface } => {
                let surface = surface.data::<SurfaceId>().copied().unwrap_or_default();
                let sync = init.init(id, surface);
                let (rate, finishing) = (state.frame_rate, state.finishing);
                let Some(state) = state.surfaces.get_mut(&surface) else {
                    return;
                };
                if state.sync.is_some() {
                    resource.post_error(Error::SyncExists, "the surface has a sync object");
                    return;
                }
                let sync = state.sync.insert(sync);
                state.commits = 0;
                // Games replace their surfaces when they change of resolution.
                if let Some(rate) = rate {
                    tell_rate(sync, rate);
                }
                if let Some(finishing) = finishing {
                    tell_finishing(sync, finishing);
                }
            }
            _ => {}
        }
    }
}

impl<P: Presenter> Dispatch<DirectecSurfaceSyncV1, SurfaceId> for Compositor<P> {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &DirectecSurfaceSyncV1,
        request: directec_surface_sync_v1::Request,
        id: &SurfaceId,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let Some(surface) = state.surfaces.get_mut(id) else {
            return;
        };
        match request {
            directec_surface_sync_v1::Request::SetAcquireFence { fence } => {
                surface.pending.acquire = Some(fence);
            }
            directec_surface_sync_v1::Request::SetTargetTime {
                seconds_high,
                seconds_low,
                nanoseconds,
            } => {
                surface.pending.target_time = join_time(seconds_high, seconds_low, nanoseconds);
            }
            _ => {}
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, _: &DirectecSurfaceSyncV1, id: &SurfaceId) {
        if let Some(surface) = state.surfaces.get_mut(id) {
            surface.sync = None;
        }
    }
}

impl<P: Presenter> Dispatch<WlBuffer, HardwareBuffer<P::Hardware>> for Compositor<P> {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlBuffer,
        _: wl_buffer::Request,
        _: &HardwareBuffer<P::Hardware>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
    }
}

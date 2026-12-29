// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

mod clipboard;
mod embedded;
mod exclusive;
mod hardware;
mod pointer;
mod seat;
mod shell;
mod surfaces;
mod text;

pub use pointer::PointerState;

use crate::input::InputEvent;
use crate::scene::{Content, Crop, Layer, Rect, Scene, SurfaceId};
use directec_buffer_protocol::server::{
    directec_buffer_manager_v1::DirectecBufferManagerV1,
    directec_surface_sync_v1::DirectecSurfaceSyncV1,
};
use directec_buffer_protocol::window::server::directec_window_manager_v1::DirectecWindowManagerV1;
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use wayland_protocols::wp::cursor_shape::v1::server::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;
use wayland_protocols::wp::pointer_constraints::zv1::server::zwp_pointer_constraints_v1::ZwpPointerConstraintsV1;
use wayland_protocols::wp::relative_pointer::zv1::server::zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1;
use wayland_protocols::wp::text_input::zv3::server::zwp_text_input_manager_v3::ZwpTextInputManagerV3;
use wayland_protocols::wp::viewporter::server::{wp_viewport, wp_viewporter::WpViewporter};
use wayland_protocols::xdg::shell::server::xdg_wm_base::XdgWmBase;
use wayland_protocols_wlr::data_control::v1::server::zwlr_data_control_manager_v1::ZwlrDataControlManagerV1;
use wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use wayland_server::protocol::{
    wl_buffer::WlBuffer, wl_callback::WlCallback, wl_compositor::WlCompositor, wl_output::WlOutput,
    wl_seat::WlSeat, wl_shm::WlShm, wl_subcompositor::WlSubcompositor, wl_surface::WlSurface,
};
use wayland_server::{Display, DisplayHandle, ListeningSocket, Resource};

#[derive(Debug, Clone, Copy)]
pub struct Image<'a> {
    pub width: i32,
    pub height: i32,
    pub stride: i32,
    pub has_alpha: bool,
    pub pixels: &'a [u8],
}

#[derive(Debug)]
pub struct Frame<H> {
    pub surface: SurfaceId,
    pub image: Arc<H>,
    pub is_hdr10: bool,
    pub acquire: Option<OwnedFd>,
    pub target_time: Option<u64>,
    pub commit: u32,
    pub count_on_present: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRate {
    pub limit: u32,
    pub refresh: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finishing {
    pub images: u32,
    pub flow: u32,
}

pub trait Presenter: 'static {
    type Hardware: Send + Sync + 'static;

    fn import(&mut self, socket: OwnedFd, size: (i32, i32)) -> Option<Self::Hardware>;
    fn upload(&mut self, surface: SurfaceId, image: Image<'_>);
    fn forget(&mut self, surface: SurfaceId);
    fn present(&mut self, layers: &[Layer], frames: Vec<Frame<Self::Hardware>>);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub width: i32,
    pub height: i32,
    pub refresh: i32,
}

#[derive(Default)]
struct Pending {
    buffer: Option<Option<WlBuffer>>,
    scale: Option<i32>,
    source: Option<Option<Crop>>,
    destination: Option<Option<(i32, i32)>>,
    input: Option<Option<Vec<Rect>>>,
    window: Option<Rect>,
    acquire: Option<OwnedFd>,
    target_time: Option<u64>,
    is_free: bool,
    generated: bool,
    callbacks: Vec<WlCallback>,
    children: Vec<ChildChange>,
}

enum ChildChange {
    Move(SurfaceId, i32, i32),
    Restack {
        child: SurfaceId,
        reference: SurfaceId,
        above: bool,
    },
}

impl Pending {
    fn discard_attachment(&mut self, sync: Option<&DirectecSurfaceSyncV1>) {
        if let Some(Some(buffer)) = self.buffer.take() {
            if buffer.is_alive() {
                match (sync, self.acquire.take()) {
                    (Some(sync), Some(fence)) => sync.released(&buffer, fence.as_fd()),
                    _ => buffer.release(),
                }
            }
        }
        self.acquire = None;
    }

    fn merge(&mut self, newer: Self, sync: Option<&DirectecSurfaceSyncV1>) {
        if let Some(buffer) = newer.buffer {
            self.discard_attachment(sync);
            self.buffer = Some(buffer);
            self.acquire = newer.acquire;
            self.target_time = newer.target_time;
            self.is_free = newer.is_free;
            self.generated = newer.generated;
        }
        self.scale = newer.scale.or(self.scale);
        self.source = newer.source.or(self.source);
        self.destination = newer.destination.or(self.destination);
        self.input = newer.input.or(self.input.take());
        self.window = newer.window.or(self.window);
        self.callbacks.extend(newer.callbacks);
        self.children.extend(newer.children);
    }
}

struct Next<H> {
    buffer: WlBuffer,
    frame: Frame<H>,
    is_over: bool,
    moment: u64,
}

struct SurfaceState<H> {
    resource: WlSurface,
    next: Option<Next<H>>,
    later: VecDeque<Next<H>>,
    sync: Option<DirectecSurfaceSyncV1>,
    commits: u32,
    pending: Pending,
    cached: Option<Pending>,
    parent: Option<SurfaceId>,
    children: Vec<SurfaceId>,
    synchronised: bool,
    viewport: Option<wp_viewport::WpViewport>,
    buffer_size: Option<(i32, i32)>,
    is_view: bool,
    is_free: bool,
    had_its_turn: bool,
    scale: i32,
    source: Option<Crop>,
    destination: Option<(i32, i32)>,
    shell: Option<shell::Window>,
}

pub struct Compositor<P: Presenter> {
    handle: DisplayHandle,
    clipboard: clipboard::Clipboard,
    embedded: embedded::Embedded,
    exclusive: exclusive::Exclusive,
    scene: Scene,
    monitor: Monitor,
    presenter: P,
    surfaces: HashMap<SurfaceId, SurfaceState<P::Hardware>>,
    on_screen: HashMap<SurfaceId, VecDeque<WlBuffer>>,
    next_surface: SurfaceId,
    serial: u32,
    frame_callbacks: Vec<WlCallback>,
    frame_rate: Option<FrameRate>,
    finishing: Option<Finishing>,
    pico_pacing: bool,
    seat: seat::Seat,
    keymap: String,
    pixels: Vec<u8>,
    dirty: bool,
    made: Vec<(SurfaceId, u64, bool)>,
    cursor_moved: bool,
}

impl<P: Presenter> Compositor<P> {
    fn next_serial(&mut self) -> u32 {
        self.serial = self.serial.wrapping_add(1);
        self.serial
    }

    fn add_surface(&mut self) -> SurfaceId {
        self.next_surface += 1;
        self.scene.add(self.next_surface);
        self.next_surface
    }

    fn remove_surface(&mut self, id: SurfaceId) {
        if let Some(mut state) = self.surfaces.remove(&id) {
            state.drop_images();
            if let Some(mut cached) = state.cached.take() {
                cached.discard_attachment(state.sync.as_ref());
            }
            if let Some(parent) = state.parent.and_then(|p| self.surfaces.get_mut(&p)) {
                parent.children.retain(|&child| child != id);
            }
            for child in state.children {
                if let Some(child) = self.surfaces.get_mut(&child) {
                    child.parent = None;
                }
            }
        }
        self.embedded.forget(id);
        self.scene.remove(id);
        self.presenter.forget(id);
        self.seat.forget(id);
        self.dirty = true;
    }

    fn is_synchronised(&self, id: SurfaceId) -> bool {
        let mut current = Some(id);
        while let Some(state) = current.and_then(|id| self.surfaces.get(&id)) {
            if state.parent.is_some() && state.synchronised {
                return true;
            }
            current = state.parent;
        }
        false
    }

    fn commit(&mut self, id: SurfaceId) {
        let synchronised = self.is_synchronised(id);
        let Some(state) = self.surfaces.get_mut(&id) else {
            return;
        };
        let pending = std::mem::take(&mut state.pending);
        if synchronised {
            state
                .cached
                .get_or_insert_default()
                .merge(pending, state.sync.as_ref());
        } else {
            let mut all = state.cached.take().unwrap_or_default();
            all.merge(pending, state.sync.as_ref());
            self.apply(id, all);
            self.configure_if_new(id);
        }
    }

    fn apply(&mut self, id: SurfaceId, new: Pending) {
        for change in new.children {
            match change {
                ChildChange::Move(child, x, y) => self.scene.move_subsurface(child, x, y),
                ChildChange::Restack {
                    child,
                    reference,
                    above,
                } => {
                    self.scene.restack(child, reference, above);
                }
            }
        }
        self.frame_callbacks.extend(new.callbacks);
        if let Some(buffer) = new.buffer {
            let moment = new.target_time.filter(|_| new.is_free);
            let target_time = new.target_time.filter(|_| !new.is_free);
            self.attach(id, buffer, new.acquire, target_time, moment, new.generated);
        }
        let Some(state) = self.surfaces.get_mut(&id) else {
            return;
        };
        state.scale = new.scale.unwrap_or(state.scale);
        state.source = new.source.unwrap_or(state.source);
        state.destination = new.destination.unwrap_or(state.destination);
        let content = state.buffer_size.and_then(|size| {
            let content = Content::new(size, state.scale, state.source, state.destination);
            if let (None, Some(viewport)) = (content, &state.viewport) {
                viewport.post_error(
                    wp_viewport::Error::OutOfBuffer,
                    "source rectangle outside of the buffer",
                );
            }
            content
        });
        let children = state.children.clone();
        let is_view = state.is_view;
        if let Some(surface) = self.scene.get_mut(id) {
            surface.content = content;
            surface.is_view = is_view;
            surface.window = new.window.or(surface.window);
            if let Some(input) = new.input {
                surface.input = input;
            }
        }
        self.dirty = true;
        for child in children {
            let cached = self
                .surfaces
                .get_mut(&child)
                .and_then(|state| state.cached.take());
            if let Some(cached) = cached {
                self.apply(child, cached);
            }
        }
    }

    fn attach(
        &mut self,
        id: SurfaceId,
        buffer: Option<WlBuffer>,
        acquire: Option<OwnedFd>,
        target_time: Option<u64>,
        moment: Option<u64>,
        generated: bool,
    ) {
        let soon = now() + self.half_refresh();
        let has_a_moment = |state: &SurfaceState<P::Hardware>| {
            (state.next.as_ref()).is_some_and(|next| next.frame.target_time.is_some())
        };
        if target_time.is_some() && self.surfaces.get(&id).is_some_and(has_a_moment) {
            self.present();
        }
        if let Some(state) = self.surfaces.get_mut(&id) {
            let former = state.next.take();
            if let Some(buffer) = &buffer {
                if state.attach_hardware(id, buffer, acquire, target_time, generated) {
                    if state.is_free && state.next.is_some() {
                        self.made.push((id, now(), generated));
                    }
                    match moment.filter(|&moment| moment > soon) {
                        Some(moment) => state.put_off(moment, former),
                        None => {
                            let newest = std::mem::replace(&mut state.next, former);
                            state.drop_images();
                            state.next = newest;
                        }
                    }
                    return;
                }
            }
            state.next = former;
            state.drop_images();
        }
        let size = buffer.as_ref().and_then(|buffer| {
            let source = buffer.data::<surfaces::ShmBuffer>()?;
            let image = source.read(&mut self.pixels)?;
            self.presenter.upload(id, image);
            Some((image.width, image.height))
        });
        if let Some(buffer) = buffer {
            buffer.release();
        }
        if let Some(state) = self.surfaces.get_mut(&id) {
            state.buffer_size = size;
            state.is_view = false;
            state.is_free = false;
        }
    }
}

fn now() -> u64 {
    let time = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    time.tv_sec as u64 * 1_000_000_000 + time.tv_nsec as u64
}

const PATIENCE: usize = 1 << 20;

struct SessionClient {
    socket: UnixStream,
}

impl SessionClient {
    fn is_late(&self) -> bool {
        let mut fds = [PollFd::new(&self.socket, PollFlags::OUT)];
        matches!(poll(&mut fds, Some(&Timespec::default())), Ok(0))
    }
}

impl ClientData for SessionClient {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

pub struct Server<P: Presenter> {
    display: Display<Compositor<P>>,
    socket: ListeningSocket,
    state: Compositor<P>,
    is_paused: bool,
    clients: Vec<(ClientId, Weak<SessionClient>)>,
    is_behind: bool,
}

impl<P: Presenter> Server<P> {
    pub fn new(socket: PathBuf, monitor: Monitor, layout: &str, presenter: P) -> io::Result<Self> {
        let display = Display::new().map_err(io::Error::other)?;
        let socket = ListeningSocket::bind_absolute(socket).map_err(io::Error::other)?;
        let handle = display.handle();
        handle.set_default_max_buffer_size(PATIENCE);
        handle.create_global::<Compositor<P>, WlCompositor, ()>(4, ());
        handle.create_global::<Compositor<P>, WlSubcompositor, ()>(1, ());
        handle.create_global::<Compositor<P>, WlShm, ()>(1, ());
        handle.create_global::<Compositor<P>, WlOutput, ()>(4, ());
        handle.create_global::<Compositor<P>, WlSeat, ()>(5, ());
        handle.create_global::<Compositor<P>, XdgWmBase, ()>(3, ());
        handle.create_global::<Compositor<P>, WpViewporter, ()>(1, ());
        handle.create_global::<Compositor<P>, ZwpPointerConstraintsV1, ()>(1, ());
        handle.create_global::<Compositor<P>, ZwpRelativePointerManagerV1, ()>(1, ());
        handle.create_global::<Compositor<P>, WpCursorShapeManagerV1, ()>(2, ());
        handle.create_global::<Compositor<P>, ZwpTextInputManagerV3, ()>(1, ());
        handle.create_global::<Compositor<P>, ZwlrDataControlManagerV1, ()>(1, ());
        handle.create_global::<Compositor<P>, DirectecBufferManagerV1, ()>(7, ());
        handle.create_global::<Compositor<P>, DirectecWindowManagerV1, ()>(1, ());
        Ok(Self {
            display,
            socket,
            is_paused: false,
            clients: Vec::new(),
            is_behind: false,
            state: Compositor {
                handle,
                clipboard: clipboard::Clipboard::default(),
                embedded: embedded::Embedded::default(),
                exclusive: exclusive::Exclusive::default(),
                scene: Scene::new((monitor.width, monitor.height)),
                monitor,
                presenter,
                surfaces: HashMap::new(),
                on_screen: HashMap::new(),
                next_surface: 0,
                serial: 0,
                frame_callbacks: Vec::new(),
                frame_rate: None,
                finishing: None,
                pico_pacing: false,
                seat: seat::Seat::default(),
                keymap: crate::input::keymap(layout),
                pixels: Vec::new(),
                dirty: false,
                made: Vec::new(),
                cursor_moved: false,
            },
        })
    }

    pub fn clients_fd(&mut self) -> BorrowedFd<'_> {
        self.display.as_fd()
    }

    pub fn listening_fd(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }

    pub fn set_paused(&mut self, is_paused: bool) {
        self.is_paused = is_paused;
        self.state.dirty |= !is_paused;
    }

    pub fn dispatch(&mut self) -> io::Result<()> {
        while let Some(stream) = self.socket.accept()? {
            let Ok(socket) = stream.try_clone() else {
                continue;
            };
            let data = Arc::new(SessionClient { socket });
            let is_here = Arc::downgrade(&data);
            if let Ok(client) = self.display.handle().insert_client(stream, data) {
                self.clients.push((client.id(), is_here));
            }
        }
        self.state.send_movement_if_read();
        self.display.dispatch_clients(&mut self.state)?;
        if !self.is_paused && std::mem::take(&mut self.state.dirty) {
            self.state.bring_the_next_game();
            self.state.update_focus();
            self.state.present();
        }
        self.flush();
        Ok(())
    }

    fn flush(&mut self) {
        self.clients.retain(|(_, data)| data.strong_count() > 0);
        let backend = self.display.backend();
        self.is_behind = false;
        for (client, _) in &self.clients {
            self.is_behind |= backend
                .flush(Some(client.clone()))
                .is_err_and(|error| error.kind() == io::ErrorKind::WouldBlock);
        }
    }

    pub fn refresh(&mut self) {
        self.state.dirty = true;
    }

    pub fn has_windows(&self) -> bool {
        self.state.scene.active().is_some()
    }

    pub fn pointer(&self) -> PointerState {
        self.state.pointer_state()
    }

    pub fn wants_vsync(&self) -> bool {
        self.state.cursor_moved
            || self.is_behind
            || self.state.seat.has_movement()
            || !self.state.frame_callbacks.is_empty()
            || (!self.is_paused && self.state.has_waiting_images())
    }

    pub fn vsync(&mut self, time: u64) {
        self.state.dirty |= std::mem::take(&mut self.state.cursor_moved);
        for callback in self.state.frame_callbacks.drain(..) {
            callback.done((time / 1_000_000) as u32);
        }
        if !self.is_paused {
            self.state.pass_refresh(time);
        }
    }

    pub fn set_exclusive(&mut self, is_on: bool) {
        self.state.set_exclusive(is_on);
    }

    pub fn let_one_window_in(&mut self) {
        self.state.let_one_window_in();
    }

    pub fn limit_frame_rate(&mut self, rate: FrameRate) {
        self.state.limit_frame_rate(rate);
    }

    pub fn finish_images(&mut self, finishing: Finishing) {
        self.state.finish_images(finishing);
    }

    pub fn set_pico_pacing(&mut self, enabled: bool) {
        if self.state.pico_pacing != enabled {
            self.state.set_pico_pacing(enabled);
            self.flush();
        }
    }

    pub fn input(&mut self, event: InputEvent, time: u32) {
        self.state.handle_input(event, time);
    }

    pub fn commit_text(&mut self, text: &str) {
        self.state.commit_text(text);
    }

    pub fn set_clipboard(&mut self, text: &str) {
        self.state.set_clipboard(text);
    }

    pub fn take_copied(&mut self) -> Option<OwnedFd> {
        self.state.take_copied()
    }

    pub fn release_keys(&mut self, time: u32) {
        for code in self.state.seat.keyboard.pressed().to_vec() {
            self.state.handle_input(
                InputEvent::Key {
                    code,
                    pressed: false,
                },
                time,
            );
        }
    }

    pub fn retired(&mut self, surface: SurfaceId, fence: Option<OwnedFd>) {
        self.state.retire(surface, fence);
        self.flush();
    }

    pub fn presented(&mut self, surface: SurfaceId, commit: u32, time: u64) {
        self.state.report(surface, commit, time);
        self.flush();
    }

    pub fn is_free(&self, surface: SurfaceId) -> bool {
        (self.state.surfaces.get(&surface)).is_some_and(|state| state.is_free)
    }

    pub fn take_made(&mut self) -> Vec<(SurfaceId, u64)> {
        self.take_submissions()
            .into_iter()
            .filter_map(|(id, time, generated)| (!generated).then_some((id, time)))
            .collect()
    }

    pub fn take_submissions(&mut self) -> Vec<(SurfaceId, u64, bool)> {
        let mut made = std::mem::take(&mut self.state.made);
        if !made.is_empty() {
            let layers = self.state.scene.layers();
            made.retain(|(surface, _, _)| layers.iter().any(|layer| layer.surface == *surface));
        }
        made
    }

    pub fn presenter(&mut self) -> &mut P {
        &mut self.state.presenter
    }
}

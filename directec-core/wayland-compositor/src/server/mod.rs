// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The Wayland side: protocol objects, double-buffered state and commits.

mod clipboard;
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

/// Pixels of a window drawn by the processor.
#[derive(Debug, Clone, Copy)]
pub struct Image<'a> {
    pub width: i32,
    pub height: i32,
    /// Bytes per line, at least four per pixel.
    pub stride: i32,
    /// Whether the fourth byte is meaningful. Pixels are B, G, R, A in memory.
    pub has_alpha: bool,
    pub pixels: &'a [u8],
}

/// Image rendered by the graphics processor, to be shown without a copy.
#[derive(Debug)]
pub struct Frame<H> {
    pub surface: SurfaceId,
    pub image: Arc<H>,
    /// Colours of BT.2020 and ST 2084, instead of sRGB.
    pub is_hdr10: bool,
    /// Sync file signalled when the image is complete.
    pub acquire: Option<OwnedFd>,
    /// Earliest display time in nanoseconds, on `CLOCK_MONOTONIC`.
    pub target_time: Option<u64>,
    /// To be given back to [`Server::presented`].
    pub commit: u32,
}

/// How fast games draw, once they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRate {
    /// In frames per second, 0 without limit.
    pub limit: u32,
    /// Of the screen, in millihertz.
    pub refresh: u32,
}

/// What is added to the images of games, once they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finishing {
    /// Displayed for each one of the game, 1 to 4.
    pub images: u32,
    /// Of images enlarged to the screen, 0 to 100. `None` leaves their size.
    pub sharpness: Option<u32>,
}

/// Displays what the compositor decides.
pub trait Presenter: 'static {
    /// Image shared by the Vulkan loader, an `AHardwareBuffer` on Android.
    type Hardware: Send + Sync + 'static;

    /// Receives an image waiting on `socket`. The other end belongs to a
    /// client: this must never block. `None` if there is no usable image of
    /// this size.
    fn import(&mut self, socket: OwnedFd, size: (i32, i32)) -> Option<Self::Hardware>;
    /// New pixels for a surface, to be copied before returning.
    fn upload(&mut self, surface: SurfaceId, image: Image<'_>);
    /// The surface is gone, with its image.
    fn forget(&mut self, surface: SurfaceId);
    /// The complete picture, from bottom to top. `frames` holds the images
    /// that changed; each one replaces the previous image of its surface.
    ///
    /// [`Server::retired`] is to be called once per frame, in order, when the
    /// display no longer reads it.
    fn present(&mut self, layers: &[Layer], frames: Vec<Frame<Self::Hardware>>);
}

/// Monitor announced to Wine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub width: i32,
    pub height: i32,
    /// In millihertz.
    pub refresh: i32,
}

/// State requested by a client and not applied yet. The outer `Option` tells
/// whether the client changed the value.
#[derive(Default)]
struct Pending {
    buffer: Option<Option<WlBuffer>>,
    scale: Option<i32>,
    source: Option<Option<Crop>>,
    destination: Option<Option<(i32, i32)>>,
    input: Option<Option<Vec<Rect>>>,
    window: Option<Rect>,
    /// Both belong to `buffer`.
    acquire: Option<OwnedFd>,
    target_time: Option<u64>,
    callbacks: Vec<WlCallback>,
    /// Moves and restackings of the children, in order.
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
    fn merge(&mut self, newer: Self) {
        if let Some(Some(replaced)) = newer.buffer.as_ref().and(self.buffer.take()) {
            // Never shown: the client may reuse it.
            replaced.release();
        }
        if newer.buffer.is_some() {
            self.acquire = newer.acquire;
            self.target_time = newer.target_time;
        }
        self.buffer = newer.buffer.or(self.buffer.take());
        self.scale = newer.scale.or(self.scale);
        self.source = newer.source.or(self.source);
        self.destination = newer.destination.or(self.destination);
        self.input = newer.input.or(self.input.take());
        self.window = newer.window.or(self.window);
        self.callbacks.extend(newer.callbacks);
        self.children.extend(newer.children);
    }
}

/// Image committed but not handed to the presenter yet.
struct Next<H> {
    buffer: WlBuffer,
    frame: Frame<H>,
    /// Its program was told that the time to display it has passed.
    is_over: bool,
}

struct SurfaceState<H> {
    resource: WlSurface,
    next: Option<Next<H>>,
    sync: Option<DirectecSurfaceSyncV1>,
    /// Images committed since `sync` was created.
    commits: u32,
    pending: Pending,
    /// Commits of a synchronised subsurface wait here for its parent.
    cached: Option<Pending>,
    parent: Option<SurfaceId>,
    children: Vec<SurfaceId>,
    synchronised: bool,
    viewport: Option<wp_viewport::WpViewport>,
    buffer_size: Option<(i32, i32)>,
    /// Whether the last image was drawn by the graphics processor.
    is_view: bool,
    /// The program does not follow the screen: only its newest image is shown, once per refresh.
    is_free: bool,
    /// Such an image was shown since the last refresh.
    had_its_turn: bool,
    scale: i32,
    source: Option<Crop>,
    destination: Option<(i32, i32)>,
    shell: Option<shell::Window>,
}

/// State shared by all clients, driven by [`Server`].
pub struct Compositor<P: Presenter> {
    handle: DisplayHandle,
    clipboard: clipboard::Clipboard,
    scene: Scene,
    monitor: Monitor,
    presenter: P,
    surfaces: HashMap<SurfaceId, SurfaceState<P::Hardware>>,
    /// Images held by the display, oldest first. Outlives the surfaces.
    on_screen: HashMap<SurfaceId, VecDeque<WlBuffer>>,
    next_surface: SurfaceId,
    serial: u32,
    frame_callbacks: Vec<WlCallback>,
    /// Chosen during the session: `None` until then.
    frame_rate: Option<FrameRate>,
    finishing: Option<Finishing>,
    seat: seat::Seat,
    keymap: String,
    /// Scratch space for reading images.
    pixels: Vec<u8>,
    dirty: bool,
    /// Images of the programs that do not follow the screen, with their times.
    made: Vec<(SurfaceId, u64)>,
    /// The image of the pointer is to be moved with the next picture. A mouse may
    /// report a thousand positions per second.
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
            hardware::drop_unshown(state.sync.as_ref(), &mut state.next);
            if let Some(parent) = state.parent.and_then(|p| self.surfaces.get_mut(&p)) {
                parent.children.retain(|&child| child != id);
            }
            for child in state.children {
                if let Some(child) = self.surfaces.get_mut(&child) {
                    child.parent = None;
                }
            }
        }
        self.scene.remove(id);
        self.presenter.forget(id);
        self.seat.forget(id);
        self.dirty = true;
    }

    /// A subsurface is synchronised if it or any ancestor is.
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
            state.cached.get_or_insert_default().merge(pending);
        } else {
            // Anything cached before the surface became desynchronised is older.
            let mut all = state.cached.take().unwrap_or_default();
            all.merge(pending);
            self.apply(id, all);
            self.configure_if_new(id);
        }
    }

    /// Applies a state, then those its synchronised children were holding.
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
            self.attach(id, buffer, new.acquire, new.target_time);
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
    ) {
        // Images made at once, each for its own moment, are all displayed.
        let has_a_moment = |state: &SurfaceState<P::Hardware>| {
            (state.next.as_ref()).is_some_and(|next| next.frame.target_time.is_some())
        };
        if target_time.is_some() && self.surfaces.get(&id).is_some_and(has_a_moment) {
            self.present();
        }
        if let Some(state) = self.surfaces.get_mut(&id) {
            hardware::drop_unshown(state.sync.as_ref(), &mut state.next);
            if let Some(buffer) = &buffer {
                if state.attach_hardware(id, buffer, acquire, target_time) {
                    if state.is_free {
                        self.made.push((id, now()));
                    }
                    return;
                }
            }
        }
        let size = buffer.as_ref().and_then(|buffer| {
            let source = buffer.data::<surfaces::ShmBuffer>()?;
            let image = source.read(&mut self.pixels)?;
            self.presenter.upload(id, image);
            Some((image.width, image.height))
        });
        if let Some(buffer) = buffer {
            // The pixels were copied: the client may draw again at once.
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

/// How many bytes wait for a program that does not read them. Only a program
/// which will never read again leaves so many: it is disconnected.
const PATIENCE: usize = 1 << 20;

struct SessionClient {
    /// The connection, to know what the program has not read.
    socket: UnixStream,
}

impl SessionClient {
    /// Unix sockets accept more until a quarter of their space is used.
    fn is_late(&self) -> bool {
        let mut fds = [PollFd::new(&self.socket, PollFlags::OUT)];
        matches!(poll(&mut fds, Some(&Timespec::default())), Ok(0))
    }
}

impl ClientData for SessionClient {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

/// A listening compositor. All methods are to be called from one thread.
pub struct Server<P: Presenter> {
    display: Display<Compositor<P>>,
    socket: ListeningSocket,
    state: Compositor<P>,
    is_paused: bool,
    clients: Vec<(ClientId, Weak<SessionClient>)>,
    /// Some messages have not left.
    is_behind: bool,
}

impl<P: Presenter> Server<P> {
    /// Listens on `socket`, replacing a leftover of a previous session.
    /// `layout` is the XKB name of the keyboard layout.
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
        handle.create_global::<Compositor<P>, DirectecBufferManagerV1, ()>(4, ());
        Ok(Self {
            display,
            socket,
            is_paused: false,
            clients: Vec::new(),
            is_behind: false,
            state: Compositor {
                handle,
                clipboard: clipboard::Clipboard::default(),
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
                seat: seat::Seat::default(),
                keymap: crate::input::keymap(layout),
                pixels: Vec::new(),
                dirty: false,
                made: Vec::new(),
                cursor_moved: false,
            },
        })
    }

    /// Becomes readable when [`Self::dispatch`] has something to do, along with
    /// [`Self::listening_fd`].
    pub fn clients_fd(&mut self) -> BorrowedFd<'_> {
        self.display.as_fd()
    }

    pub fn listening_fd(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }

    /// While paused, requests are executed but nothing is presented. Resuming
    /// presents the complete picture again.
    pub fn set_paused(&mut self, is_paused: bool) {
        self.is_paused = is_paused;
        self.state.dirty |= !is_paused;
    }

    /// Accepts clients, executes their requests, presents the result, and sends
    /// everything there is to tell them.
    pub fn dispatch(&mut self) -> io::Result<()> {
        while let Some(stream) = self.socket.accept()? {
            // Failing to register one client must not end the session.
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
            self.state.update_focus();
            self.state.present();
        }
        self.flush();
        Ok(())
    }

    /// What a late program has no room for stays here until the next time.
    fn flush(&mut self) {
        self.clients.retain(|(_, data)| data.strong_count() > 0);
        let backend = self.display.backend();
        self.is_behind = false;
        for (client, _) in &self.clients {
            // Any other error means that the program left, as it will be noticed.
            self.is_behind |= backend
                .flush(Some(client.clone()))
                .is_err_and(|error| error.kind() == io::ErrorKind::WouldBlock);
        }
    }

    /// Presents the complete picture again, with the next [`Self::dispatch`].
    pub fn refresh(&mut self) {
        self.state.dirty = true;
    }

    /// Whether a program shows something.
    pub fn has_windows(&self) -> bool {
        self.state.scene.active().is_some()
    }

    /// How the mouse is to behave.
    pub fn pointer(&self) -> PointerState {
        self.state.pointer_state()
    }

    /// Whether [`Self::vsync`] is waited for.
    pub fn wants_vsync(&self) -> bool {
        self.state.cursor_moved
            || self.is_behind
            || self.state.seat.has_movement()
            || !self.state.frame_callbacks.is_empty()
            || (!self.is_paused && self.state.has_waiting_images())
    }

    /// Tells clients that it is time to draw, with the next [`Self::dispatch`].
    /// `time` is in nanoseconds of `CLOCK_MONOTONIC`.
    pub fn vsync(&mut self, time: u64) {
        self.state.dirty |= std::mem::take(&mut self.state.cursor_moved);
        for callback in self.state.frame_callbacks.drain(..) {
            // In milliseconds, which may wrap around.
            callback.done((time / 1_000_000) as u32);
        }
        if !self.is_paused {
            self.state.pass_refresh(time);
        }
    }

    /// Changes the frame rate of the games, with the next [`Self::dispatch`].
    pub fn limit_frame_rate(&mut self, rate: FrameRate) {
        self.state.limit_frame_rate(rate);
    }

    /// Changes what is added to the images of the games, with the next [`Self::dispatch`].
    pub fn finish_images(&mut self, finishing: Finishing) {
        self.state.finish_images(finishing);
    }

    /// Forwards an input event, with the next [`Self::dispatch`]. `time` is in
    /// milliseconds.
    pub fn input(&mut self, event: InputEvent, time: u32) {
        self.state.handle_input(event, time);
    }

    /// Gives the text of an on-screen keyboard to the program being used, with
    /// the next [`Self::dispatch`].
    pub fn commit_text(&mut self, text: &str) {
        self.state.commit_text(text);
    }

    /// Lets every program paste `text`, with the next [`Self::dispatch`].
    pub fn set_clipboard(&mut self, text: &str) {
        self.state.set_clipboard(text);
    }

    /// Where to read the text that a program just copied, in UTF-8. The program may be slow
    /// to write it, or never end.
    pub fn take_copied(&mut self) -> Option<OwnedFd> {
        self.state.take_copied()
    }

    /// Releases every key, when the application loses the focus, with the next
    /// [`Self::dispatch`].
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

    /// The display stopped reading the oldest image of `surface`, or will have
    /// once `fence` is signalled.
    pub fn retired(&mut self, surface: SurfaceId, fence: Option<OwnedFd>) {
        self.state.retire(surface, fence);
        self.flush();
    }

    /// The image of [`Frame::commit`] appeared at `time`, in nanoseconds.
    pub fn presented(&mut self, surface: SurfaceId, commit: u32, time: u64) {
        self.state.report(surface, commit, time);
        self.flush();
    }

    /// Whether the program of `surface` does not follow the screen. [`Self::take_made`] then
    /// tells of all its images, and [`Self::presented`] only of those that were shown.
    pub fn is_free(&self, surface: SurfaceId) -> bool {
        (self.state.surfaces.get(&surface)).is_some_and(|state| state.is_free)
    }

    /// The images that programs which do not follow the screen made in visible windows since
    /// the last call, with times in nanoseconds of `CLOCK_MONOTONIC`.
    pub fn take_made(&mut self) -> Vec<(SurfaceId, u64)> {
        let mut made = std::mem::take(&mut self.state.made);
        if !made.is_empty() {
            let layers = self.state.scene.layers();
            made.retain(|(surface, _)| layers.iter().any(|layer| layer.surface == *surface));
        }
        made
    }

    pub fn presenter(&mut self) -> &mut P {
        &mut self.state.presenter
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(target_os = "linux")]

use directec_buffer_protocol::client::{directec_buffer_manager_v1, directec_surface_sync_v1};
use directec_buffer_protocol::window::client::{
    directec_embedded_surface_v1, directec_window_manager_v1,
};
use directec_compositor::input::InputEvent;
use directec_compositor::scene::{Layer, Rect, SurfaceId};
use directec_compositor::server::{
    Finishing, Frame, FrameRate, Image, Monitor, PointerState, Presenter, Server,
};
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use wayland_client::backend::WaylandError;
use wayland_client::globals::GlobalList;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_region,
    wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_subcompositor, wl_subsurface, wl_surface,
    wl_touch,
};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, QueueHandle, WEnum};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::wp::pointer_constraints::zv1::client::{
    zwp_confined_pointer_v1, zwp_locked_pointer_v1, zwp_pointer_constraints_v1,
};
use wayland_protocols::wp::relative_pointer::zv1::client::{
    zwp_relative_pointer_manager_v1, zwp_relative_pointer_v1,
};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3, zwp_text_input_v3,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1, zwlr_data_control_manager_v1, zwlr_data_control_offer_v1,
    zwlr_data_control_source_v1,
};

#[derive(Default)]
struct Recorder {
    uploads: Vec<(SurfaceId, i32, i32, Vec<u8>)>,
    layers: Vec<Layer>,
    forgotten: Vec<SurfaceId>,
    frames: Vec<Frame<u8>>,
}

impl Presenter for Recorder {
    type Hardware = u8;

    fn import(&mut self, socket: OwnedFd, _: (i32, i32)) -> Option<u8> {
        let mut socket = UnixStream::from(socket);
        socket.set_nonblocking(true).unwrap();
        let mut image = [0];
        socket.read_exact(&mut image).ok()?;
        Some(image[0])
    }

    fn upload(&mut self, surface: SurfaceId, image: Image<'_>) {
        self.uploads
            .push((surface, image.width, image.height, image.pixels.to_vec()));
    }

    fn forget(&mut self, surface: SurfaceId) {
        self.forgotten.push(surface);
    }

    fn present(&mut self, layers: &[Layer], frames: Vec<Frame<u8>>) {
        self.layers = layers.to_vec();
        self.frames.extend(frames);
    }
}

#[derive(Default)]
struct App {
    offer: Option<zwlr_data_control_offer_v1::ZwlrDataControlOfferV1>,
    log: Vec<String>,
    keymap: String,
}

impl App {
    fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }
}

macro_rules! record {
    ($($interface:ty => $describe:expr;)*) => {$(
        impl Dispatch<$interface, ()> for App {
            fn event(
                app: &mut Self,
                _: &$interface,
                event: <$interface as wayland_client::Proxy>::Event,
                (): &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                let describe: fn(&mut App, <$interface as wayland_client::Proxy>::Event)
                    -> Option<String> = $describe;
                if let Some(text) = describe(app, event) {
                    app.log.push(text);
                }
            }
        }
    )*};
}

record! {
    wl_buffer::WlBuffer => |_, _| Some("release".into());
    directec_window_manager_v1::DirectecWindowManagerV1 => |_, event| match event {
        directec_window_manager_v1::Event::ContentsNeeded { window } => {
            Some(format!("draw {window}"))
        }
        _ => None,
    };
    wl_callback::WlCallback => |_, event| match event {
        wl_callback::Event::Done { callback_data } => Some(format!("frame {callback_data}")),
        _ => None,
    };
    wl_output::WlOutput => |_, event| match event {
        wl_output::Event::Mode { width, height, refresh, .. } => {
            Some(format!("mode {width}x{height}@{refresh}"))
        }
        _ => None,
    };
    wl_pointer::WlPointer => |_, event| match event {
        wl_pointer::Event::Enter { surface_x, surface_y, .. } => {
            Some(format!("enter {surface_x},{surface_y}"))
        }
        wl_pointer::Event::Leave { .. } => Some("leave".into()),
        wl_pointer::Event::Motion { surface_x, surface_y, .. } => {
            Some(format!("motion {surface_x},{surface_y}"))
        }
        wl_pointer::Event::Button { button, state: WEnum::Value(state), .. } => {
            Some(format!("button {button} {state:?}"))
        }
        wl_pointer::Event::AxisDiscrete { discrete, .. } => Some(format!("notches {discrete}")),
        wl_pointer::Event::Axis { value, .. } => Some(format!("scroll {value}")),
        _ => None,
    };
    wl_touch::WlTouch => |_, event| match event {
        wl_touch::Event::Down { id, x, y, .. } => Some(format!("down {id} {x},{y}")),
        wl_touch::Event::Motion { id, x, y, .. } => Some(format!("touch {id} {x},{y}")),
        _ => None,
    };
    zwp_locked_pointer_v1::ZwpLockedPointerV1 => |_, event| match event {
        zwp_locked_pointer_v1::Event::Locked => Some("locked".into()),
        zwp_locked_pointer_v1::Event::Unlocked => Some("unlocked".into()),
        _ => None,
    };
    zwp_confined_pointer_v1::ZwpConfinedPointerV1 => |_, event| match event {
        zwp_confined_pointer_v1::Event::Confined => Some("confined".into()),
        zwp_confined_pointer_v1::Event::Unconfined => Some("unconfined".into()),
        _ => None,
    };
    zwp_relative_pointer_v1::ZwpRelativePointerV1 => |_, event| match event {
        zwp_relative_pointer_v1::Event::RelativeMotion { utime_lo, dx, dy, .. } => {
            Some(format!("moved {dx},{dy} at {utime_lo}"))
        }
        _ => None,
    };
    zwlr_data_control_offer_v1::ZwlrDataControlOfferV1 => |_, event| match event {
        zwlr_data_control_offer_v1::Event::Offer { mime_type } => Some(mime_type),
        _ => None,
    };
    zwlr_data_control_source_v1::ZwlrDataControlSourceV1 => |_, event| match event {
        zwlr_data_control_source_v1::Event::Send { mime_type, fd } => {
            File::from(fd).write_all(b"from Windows").unwrap();
            Some(format!("send {mime_type}"))
        }
        zwlr_data_control_source_v1::Event::Cancelled => Some("cancelled".into()),
        _ => None,
    };
    zwp_text_input_v3::ZwpTextInputV3 => |_, event| match event {
        zwp_text_input_v3::Event::Enter { .. } => Some("text focus".into()),
        zwp_text_input_v3::Event::Leave { .. } => Some("text blur".into()),
        zwp_text_input_v3::Event::CommitString { text } => Some(format!("text {text:?}")),
        zwp_text_input_v3::Event::Done { serial } => Some(format!("done {serial}")),
        _ => None,
    };
    wl_keyboard::WlKeyboard => |app, event| match event {
        wl_keyboard::Event::Keymap { fd, size, .. } => {
            let mut text = vec![0; size as usize];
            std::os::unix::fs::FileExt::read_exact_at(&File::from(fd), &mut text, 0).unwrap();
            assert_eq!(text.pop(), Some(0));
            app.keymap = String::from_utf8(text).unwrap();
            None
        }
        wl_keyboard::Event::Enter { keys, .. } => Some(format!("focus {}", keys.len() / 4)),
        wl_keyboard::Event::Leave { .. } => Some("blur".into()),
        wl_keyboard::Event::Key { key, state: WEnum::Value(state), .. } => {
            Some(format!("key {key} {state:?}"))
        }
        wl_keyboard::Event::Modifiers { mods_depressed, mods_locked, .. } => {
            Some(format!("mods {mods_depressed} {mods_locked}"))
        }
        _ => None,
    };
    directec_surface_sync_v1::DirectecSurfaceSyncV1 => |_, event| match event {
        directec_surface_sync_v1::Event::Released { fence, .. } => {
            let mut content = String::new();
            File::from(fence).read_to_string(&mut content).unwrap();
            Some(format!("released after {content}"))
        }
        directec_surface_sync_v1::Event::Presented {
            commit,
            seconds_low,
            nanoseconds,
            ..
        } => Some(format!("presented {commit} at {seconds_low}.{nanoseconds:09}")),
        directec_surface_sync_v1::Event::FrameRate { limit, refresh } => Some(format!("limit {limit} at {refresh}")),
        directec_surface_sync_v1::Event::PicoPacing { enabled } => Some(format!("pico {enabled}")),
        directec_surface_sync_v1::Event::Finishing { images, flow } => Some(format!("finishing {images}, flow {flow}")),
        _ => None,
    };
    xdg_toplevel::XdgToplevel => |_, event| match event {
        xdg_toplevel::Event::Configure { width, height, states } => {
            Some(format!("window {width}x{height} {}", states.len() / 4))
        }
        _ => None,
    };
}

impl Dispatch<xdg_surface::XdgSurface, ()> for App {
    fn event(
        app: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            app.log.push("configure".into());
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for App {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwlr_data_control_device_v1::ZwlrDataControlDeviceV1, ()> for App {
    fn event(
        app: &mut Self,
        _: &zwlr_data_control_device_v1::ZwlrDataControlDeviceV1,
        event: zwlr_data_control_device_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_data_control_device_v1::Event::Selection { id } = event {
            app.log
                .push(if id.is_some() { "offer" } else { "nothing" }.into());
            app.offer = id;
        }
    }

    wayland_client::event_created_child!(App, zwlr_data_control_device_v1::ZwlrDataControlDeviceV1, [
        zwlr_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (zwlr_data_control_offer_v1::ZwlrDataControlOfferV1, ()),
    ]);
}

delegate_noop!(App: zwlr_data_control_manager_v1::ZwlrDataControlManagerV1);
delegate_noop!(App: wl_compositor::WlCompositor);
delegate_noop!(App: wl_subcompositor::WlSubcompositor);
delegate_noop!(App: wl_subsurface::WlSubsurface);
delegate_noop!(App: wl_shm_pool::WlShmPool);
delegate_noop!(App: wl_region::WlRegion);
delegate_noop!(App: zwp_pointer_constraints_v1::ZwpPointerConstraintsV1);
delegate_noop!(App: zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1);
delegate_noop!(App: zwp_text_input_manager_v3::ZwpTextInputManagerV3);
delegate_noop!(App: wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(App: wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
delegate_noop!(App: wp_viewporter::WpViewporter);
delegate_noop!(App: wp_viewport::WpViewport);
delegate_noop!(App: directec_buffer_manager_v1::DirectecBufferManagerV1);
delegate_noop!(App: directec_embedded_surface_v1::DirectecEmbeddedSurfaceV1);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore wl_seat::WlSeat);
delegate_noop!(App: ignore wl_surface::WlSurface);
delegate_noop!(App: ignore xdg_wm_base::XdgWmBase);

const MONITOR: Monitor = Monitor {
    width: 1920,
    height: 1080,
    refresh: 144_000,
};

struct Session {
    server: Server<Recorder>,
    connection: Connection,
    globals: GlobalList,
    queue: EventQueue<App>,
    app: App,
    compositor: wl_compositor::WlCompositor,
    subcompositor: wl_subcompositor::WlSubcompositor,
    shm: wl_shm::WlShm,
    shell: xdg_wm_base::XdgWmBase,
    viewporter: wp_viewporter::WpViewporter,
    seat: wl_seat::WlSeat,
    buffers: directec_buffer_manager_v1::DirectecBufferManagerV1,
    _directory: tempfile::TempDir,
}

impl Session {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("wayland-0");
        let mut server = Server::new(path.clone(), MONITOR, "fr", Recorder::default()).unwrap();
        let connection = Connection::from_socket(UnixStream::connect(path).unwrap()).unwrap();
        let client = connection.clone();
        let globals = std::thread::spawn(move || registry_queue_init::<App>(&client).unwrap());
        while !globals.is_finished() {
            server.dispatch().unwrap();
            std::thread::yield_now();
        }
        let (globals, queue) = globals.join().unwrap();
        let handle = queue.handle();
        let _output: wl_output::WlOutput = globals.bind(&handle, 1..=4, ()).unwrap();
        let mut session = Self {
            compositor: globals.bind(&handle, 4..=4, ()).unwrap(),
            subcompositor: globals.bind(&handle, 1..=1, ()).unwrap(),
            shm: globals.bind(&handle, 1..=1, ()).unwrap(),
            shell: globals.bind(&handle, 1..=3, ()).unwrap(),
            viewporter: globals.bind(&handle, 1..=1, ()).unwrap(),
            seat: globals.bind(&handle, 5..=5, ()).unwrap(),
            buffers: globals.bind(&handle, 4..=4, ()).unwrap(),
            server,
            connection,
            globals,
            queue,
            app: App::default(),
            _directory: directory,
        };
        session.pump();
        session
    }

    fn pump(&mut self) {
        self.try_pump().unwrap();
    }

    fn try_pump(&mut self) -> Result<(), String> {
        for _ in 0..4 {
            let _ = self.connection.flush();
            self.server.dispatch().unwrap();
            self.try_read()?;
        }
        Ok(())
    }

    fn try_read(&mut self) -> Result<(), String> {
        loop {
            if let Some(guard) = self.queue.prepare_read() {
                match guard.read() {
                    Err(WaylandError::Io(error)) if error.kind() == ErrorKind::WouldBlock => {}
                    Err(error) => return Err(error.to_string()),
                    Ok(_) => {}
                }
            }
            let read = self
                .queue
                .dispatch_pending(&mut self.app)
                .map_err(|error| error.to_string())?;
            if read == 0 {
                return Ok(());
            }
        }
    }

    fn log(&mut self) -> Vec<String> {
        self.pump();
        self.app.take()
    }

    fn send(&mut self, event: InputEvent) -> Vec<String> {
        self.server.input(event, 5);
        self.log()
    }

    fn recorder(&mut self) -> &mut Recorder {
        self.server.presenter()
    }

    fn surface(&self) -> wl_surface::WlSurface {
        self.compositor.create_surface(&self.queue.handle(), ())
    }

    fn buffer(&self, width: i32, height: i32, colour: [u8; 4]) -> (wl_buffer::WlBuffer, File) {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(&colour.repeat((width * height) as usize))
            .unwrap();
        let handle = self.queue.handle();
        let pool = self
            .shm
            .create_pool(file.as_fd(), width * height * 4, &handle, ());
        let format = wl_shm::Format::Xrgb8888;
        let buffer = pool.create_buffer(0, width, height, width * 4, format, &handle, ());
        (buffer, file)
    }

    fn hardware_image(&self, image: u8) -> wl_buffer::WlBuffer {
        let (mut ours, theirs) = UnixStream::pair().unwrap();
        ours.write_all(&[image]).unwrap();
        let handle = self.queue.handle();
        self.buffers
            .create_buffer(theirs.as_fd(), 1920, 1080, &handle, ())
    }

    fn hdr10_image(&self, image: u8) -> wl_buffer::WlBuffer {
        let (mut ours, theirs) = UnixStream::pair().unwrap();
        ours.write_all(&[image]).unwrap();
        let handle = self.queue.handle();
        self.buffers
            .create_hdr10_buffer(theirs.as_fd(), 1920, 1080, &handle, ())
    }

    fn show(&self, surface: &wl_surface::WlSurface, width: i32, height: i32, colour: [u8; 4]) {
        let (buffer, _file) = self.buffer(width, height, colour);
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
    }

    fn window(
        &mut self,
        width: i32,
        height: i32,
    ) -> (wl_surface::WlSurface, xdg_toplevel::XdgToplevel) {
        let handle = self.queue.handle();
        let surface = self.surface();
        let toplevel = self
            .shell
            .get_xdg_surface(&surface, &handle, ())
            .get_toplevel(&handle, ());
        surface.commit();
        self.pump();
        self.show(&surface, width, height, [1, 2, 3, 0]);
        self.pump();
        (surface, toplevel)
    }
}

#[test]
fn a_window_is_configured_then_shown_in_the_centre() {
    let mut session = Session::new();
    assert_eq!(session.log(), ["mode 1920x1080@144000"]);
    let handle = session.queue.handle();
    let surface = session.surface();
    let xdg_surface = session.shell.get_xdg_surface(&surface, &handle, ());
    let toplevel = xdg_surface.get_toplevel(&handle, ());
    surface.commit();
    assert_eq!(session.log(), ["window 0x0 1", "configure"]);
    assert!(session.recorder().uploads.is_empty());

    session.show(&surface, 800, 600, [10, 20, 30, 0]);
    assert_eq!(session.log(), ["release"]);
    let (_, width, height, pixels) = session.recorder().uploads.pop().unwrap();
    assert_eq!((width, height, pixels.len()), (800, 600, 800 * 600 * 4));
    assert_eq!(pixels[..4], [10, 20, 30, 0]);
    let target = session.recorder().layers[0].target;
    assert_eq!(target, Rect::new(560, 240, 800, 600));

    toplevel.set_fullscreen(None);
    assert_eq!(session.log(), ["window 1920x1080 2", "configure"]);
    session.show(&surface, 1920, 1080, [0; 4]);
    session.pump();
    let target = session.recorder().layers[0].target;
    assert_eq!(target, Rect::new(0, 0, 1920, 1080));
    session.show(&surface, 1440, 1080, [0; 4]);
    session.pump();
    let target = session.recorder().layers[0].target;
    assert_eq!(target, Rect::new(240, 0, 1440, 1080));

    toplevel.destroy();
    xdg_surface.destroy();
    surface.destroy();
    session.pump();
    assert!(session.recorder().layers.is_empty());
    assert_eq!(session.recorder().forgotten.len(), 1);
}

#[test]
fn a_viewport_scales_a_small_image_to_the_monitor() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(640, 360);
    let handle = session.queue.handle();
    let viewport = session.viewporter.get_viewport(&surface, &handle, ());
    viewport.set_destination(1920, 1080);
    surface.commit();
    session.pump();
    let layer = session.recorder().layers[0];
    assert_eq!(layer.target, Rect::new(0, 0, 1920, 1080));
    assert_eq!((layer.crop.width, layer.crop.height), (640.0, 360.0));
}

#[test]
fn synchronised_subsurfaces_wait_for_their_parent() {
    let mut session = Session::new();
    let (parent, _toplevel) = session.window(1920, 1080);
    let handle = session.queue.handle();
    let child = session.surface();
    let subsurface = session
        .subcompositor
        .get_subsurface(&child, &parent, &handle, ());
    subsurface.set_position(30, 40);
    session.show(&child, 100, 100, [9; 4]);
    child.damage(0, 0, 10, 10);
    child.commit();
    session.pump();
    assert_eq!(session.recorder().layers.len(), 1);
    parent.commit();
    session.pump();
    assert_eq!(session.recorder().layers.len(), 2);
    assert_eq!(session.recorder().layers[1].target.x, 30);

    subsurface.set_desync();
    session.recorder().uploads.clear();
    session.show(&child, 100, 100, [8; 4]);
    session.pump();
    assert_eq!(session.recorder().uploads.len(), 1);
}

#[test]
fn frame_callbacks_follow_the_display() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(10, 10);
    session.log();
    let _callback = surface.frame(&session.queue.handle(), ());
    surface.commit();
    assert!(!session.server.wants_vsync());
    assert!(session.log().is_empty());
    assert!(session.server.wants_vsync());
    session.server.vsync(1_234_000_000);
    assert_eq!(session.log(), ["frame 1234"]);
    assert!(!session.server.wants_vsync());
    session.server.vsync(1_240_000_000);
    assert!(session.log().is_empty());
}

#[test]
fn input_reaches_the_window_in_its_own_coordinates() {
    let mut session = Session::new();
    let handle = session.queue.handle();
    let _pointer = session.seat.get_pointer(&handle, ());
    let _keyboard = session.seat.get_keyboard(&handle, ());
    let (_surface, _toplevel) = session.window(800, 600);
    assert_eq!(
        session.log(),
        [
            "mode 1920x1080@144000",
            "window 0x0 1",
            "configure",
            "release",
            "focus 0",
            "mods 0 0"
        ]
    );
    assert!(session.app.keymap.contains("pc+fr+inet(evdev)"));

    let send = |session: &mut Session, event| {
        session.server.input(event, 5);
        session.log()
    };
    let motion = |x, y| InputEvent::PointerMotion { x, y };
    let button = |pressed| InputEvent::PointerButton {
        button: 0x110,
        pressed,
    };
    let key = |code, pressed| InputEvent::Key { code, pressed };
    assert_eq!(send(&mut session, motion(570.0, 250.5)), ["enter 10,10.5"]);
    assert_eq!(send(&mut session, button(true)), ["button 272 Pressed"]);
    assert_eq!(send(&mut session, motion(0.0, 0.0)), ["motion -560,-240"]);
    assert_eq!(
        send(&mut session, button(false)),
        ["button 272 Released", "leave"]
    );
    assert_eq!(
        send(&mut session, key(42, true)),
        ["key 42 Pressed", "mods 1 0"]
    );
    assert_eq!(send(&mut session, key(30, true)), ["key 30 Pressed"]);
    assert!(send(&mut session, key(30, true)).is_empty());
    session.server.release_keys(6);
    assert_eq!(
        session.log(),
        ["key 42 Released", "mods 0 0", "key 30 Released"]
    );
}

#[test]
fn a_game_in_a_window_is_displayed_on_the_whole_screen() {
    let mut session = Session::new();
    let handle = session.queue.handle();
    let pointer = session.seat.get_pointer(&handle, ());
    let _touch = session.seat.get_touch(&handle, ());
    let constraints: zwp_pointer_constraints_v1::ZwpPointerConstraintsV1 =
        session.globals.bind(&handle, 1..=1, ()).unwrap();
    let (window, _toplevel) = session.window(966, 572);
    let view = session.surface();
    let subsurface = (session.subcompositor).get_subsurface(&view, &window, &handle, ());
    subsurface.set_position(3, 29);
    subsurface.set_desync();
    let nothing = session.compositor.create_region(&handle, ());
    view.set_input_region(Some(&nothing));
    let viewport = session.viewporter.get_viewport(&view, &handle, ());
    viewport.set_destination(960, 540);
    view.attach(Some(&session.hardware_image(7)), 0, 0);
    view.commit();
    window.commit();
    session.pump();
    let layers: Vec<_> = (session.recorder().layers.iter())
        .map(|layer| layer.target)
        .collect();
    assert_eq!(layers, [Rect::new(0, 0, 1920, 1080)]);

    assert!(session.log().contains(&"enter 3,29".into()));
    assert_eq!(session.send(motion(1000.0, 501.0)), ["motion 503,279.5"]);
    let region = session.compositor.create_region(&handle, ());
    region.add(3, 29, 100, 100);
    let lifetime = zwp_pointer_constraints_v1::Lifetime::Persistent;
    constraints.confine_pointer(&window, &pointer, Some(&region), lifetime, &handle, ());
    assert_eq!(session.log(), ["confined"]);
    assert_eq!(session.send(motion(1900.0, 1000.0)), ["motion 102.5,128.5"]);
    let down = InputEvent::TouchDown {
        finger: 1,
        x: 200.0,
        y: 100.0,
    };
    assert_eq!(session.send(down), ["down 1 103,79"]);
    let moved = InputEvent::TouchMotion {
        finger: 1,
        x: 210.0,
        y: 100.0,
    };
    assert_eq!(session.send(moved), ["touch 1 108,79"]);
}

struct Program {
    connection: Connection,
    queue: EventQueue<App>,
    app: App,
    globals: GlobalList,
}

impl Program {
    fn new(session: &mut Session) -> Self {
        let path = session._directory.path().join("wayland-0");
        let connection = Connection::from_socket(UnixStream::connect(path).unwrap()).unwrap();
        let client = connection.clone();
        let globals = std::thread::spawn(move || registry_queue_init::<App>(&client).unwrap());
        while !globals.is_finished() {
            session.server.dispatch().unwrap();
            std::thread::yield_now();
        }
        let (globals, queue) = globals.join().unwrap();
        Self {
            connection,
            queue,
            app: App::default(),
            globals,
        }
    }

    fn pump(&mut self, session: &mut Session) {
        for _ in 0..4 {
            let _ = self.connection.flush();
            session.pump();
            if let Some(guard) = self.queue.prepare_read() {
                let _ = guard.read();
            }
            self.queue.dispatch_pending(&mut self.app).unwrap();
        }
    }
}

#[test]
fn a_program_draws_in_the_window_of_another_one() {
    const WINDOW: u32 = 0x1_0042;
    let mut session = Session::new();
    let ours = session.queue.handle();
    let windows: directec_window_manager_v1::DirectecWindowManagerV1 =
        session.globals.bind(&ours, 1..=1, ()).unwrap();

    let mut painter = Program::new(&mut session);
    let theirs = painter.queue.handle();
    let globals = &painter.globals;
    let compositor: wl_compositor::WlCompositor = globals.bind(&theirs, 4..=4, ()).unwrap();
    let buffers: directec_buffer_manager_v1::DirectecBufferManagerV1 =
        globals.bind(&theirs, 4..=4, ()).unwrap();
    let viewporter: wp_viewporter::WpViewporter = globals.bind(&theirs, 1..=1, ()).unwrap();
    let embedder: directec_window_manager_v1::DirectecWindowManagerV1 =
        globals.bind(&theirs, 1..=1, ()).unwrap();
    let image = compositor.create_surface(&theirs, ());
    let viewport = viewporter.get_viewport(&image, &theirs, ());
    viewport.set_destination(1280, 720);
    let embedded = embedder.embed(&image, &theirs, ());
    embedded.place(WINDOW, 0, 0);
    let (mut sent, received) = UnixStream::pair().unwrap();
    sent.write_all(&[7]).unwrap();
    let buffer = buffers.create_buffer(received.as_fd(), 1280, 720, &theirs, ());
    image.attach(Some(&buffer), 0, 0);
    image.commit();
    painter.pump(&mut session);
    assert!(session.recorder().layers.is_empty());

    let surface = session.surface();
    let xdg_surface = session.shell.get_xdg_surface(&surface, &ours, ());
    let toplevel = xdg_surface.get_toplevel(&ours, ());
    surface.commit();
    windows.set_window(&surface, WINDOW, 0, 0);
    assert!(session.log().contains(&format!("draw {WINDOW}")));
    session.show(&surface, 1280, 720, [0; 4]);
    session.log();
    windows.set_window(&surface, WINDOW, 0, 0);
    assert!(session.log().is_empty());
    let targets = |session: &mut Session| {
        let layers = session.recorder().layers.iter();
        layers.map(|layer| layer.target).collect::<Vec<_>>()
    };
    assert_eq!(targets(&mut session), [Rect::new(0, 0, 1920, 1080)]);
    assert_eq!(
        session.recorder().frames.last().map(|frame| *frame.image),
        Some(7)
    );

    toplevel.destroy();
    xdg_surface.destroy();
    surface.destroy();
    session.pump();
    assert!(targets(&mut session).is_empty());
    let (surface, _toplevel) = session.window(1280, 720);
    assert_eq!(targets(&mut session).len(), 1);
    windows.set_window(&surface, WINDOW, 0, 0);
    session.pump();
    assert_eq!(targets(&mut session), [Rect::new(0, 0, 1920, 1080)]);

    viewport.set_destination(200, 100);
    embedded.place(WINDOW, 20, 30);
    image.commit();
    painter.pump(&mut session);
    let around = Rect::new(320, 180, 1280, 720);
    assert_eq!(
        targets(&mut session),
        [around, Rect::new(340, 210, 200, 100)]
    );
    windows.set_window(&surface, WINDOW, 3, 29);
    session.pump();
    assert_eq!(targets(&mut session)[1], Rect::new(343, 239, 200, 100));

    embedded.destroy();
    painter.pump(&mut session);
    assert_eq!(targets(&mut session), [around]);
    let second = embedder.embed(&image, &theirs, ());
    second.place(WINDOW, 0, 0);
    painter.pump(&mut session);
    assert_eq!(targets(&mut session).len(), 2);
    drop(painter);
    session.pump();
    assert_eq!(targets(&mut session), [around]);
}

impl Program {
    fn window(
        &mut self,
        session: &mut Session,
        (width, height): (i32, i32),
    ) -> (wl_surface::WlSurface, xdg_toplevel::XdgToplevel) {
        let handle = self.queue.handle();
        let compositor: wl_compositor::WlCompositor =
            self.globals.bind(&handle, 4..=4, ()).unwrap();
        let shell: xdg_wm_base::XdgWmBase = self.globals.bind(&handle, 1..=3, ()).unwrap();
        let shm: wl_shm::WlShm = self.globals.bind(&handle, 1..=1, ()).unwrap();
        let surface = compositor.create_surface(&handle, ());
        let toplevel = shell
            .get_xdg_surface(&surface, &handle, ())
            .get_toplevel(&handle, ());
        surface.commit();
        self.pump(session);
        let bytes = width * height * 4;
        let file = tempfile::tempfile().unwrap();
        file.set_len(bytes as u64).unwrap();
        let pool = shm.create_pool(file.as_fd(), bytes, &handle, ());
        let format = wl_shm::Format::Xrgb8888;
        let buffer = pool.create_buffer(0, width, height, width * 4, format, &handle, ());
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
        self.pump(session);
        (surface, toplevel)
    }
}

#[test]
fn a_game_with_the_whole_screen_keeps_it() {
    let whole = Rect::new(0, 0, 1920, 1080);
    let small = Rect::new(760, 440, 400, 200);
    let targets = |session: &mut Session| {
        let layers = session.recorder().layers.iter();
        layers.map(|layer| layer.target).collect::<Vec<_>>()
    };
    for is_exclusive in [false, true] {
        let mut session = Session::new();
        session.server.set_exclusive(is_exclusive);
        let handle = session.queue.handle();
        let _keyboard = session.seat.get_keyboard(&handle, ());
        let mut other = Program::new(&mut session);

        let (game, toplevel) = session.window(1920, 1080);
        game.attach(Some(&session.hardware_image(7)), 0, 0);
        game.commit();
        session.pump();
        let (_first, first) = other.window(&mut session, (400, 200));
        assert_eq!(targets(&mut session), [whole, small]);
        first.destroy();
        other.pump(&mut session);
        assert_eq!(targets(&mut session), [whole]);

        toplevel.set_fullscreen(None);
        session.log();
        let (_updater, updater) = other.window(&mut session, (400, 200));
        let has_left = session.app.take().iter().any(|line| line == "blur");
        assert_eq!(has_left, !is_exclusive);
        if !is_exclusive {
            assert_eq!(targets(&mut session), [whole, small]);
            continue;
        }
        assert_eq!(targets(&mut session), [whole]);

        let (_question, question) = session.window(400, 200);
        assert_eq!(targets(&mut session), [whole, small]);
        question.destroy();
        session.pump();

        session.server.let_one_window_in();
        let (_manager, manager) = other.window(&mut session, (400, 200));
        assert_eq!(targets(&mut session), [whole, small]);
        manager.destroy();
        other.pump(&mut session);

        let (_next, next) = other.window(&mut session, (1920, 1080));
        assert_eq!(targets(&mut session), [whole]);
        next.set_fullscreen(None);
        other.pump(&mut session);
        assert_eq!(targets(&mut session).len(), 2);
        next.destroy();
        other.pump(&mut session);
        assert_eq!(targets(&mut session), [whole]);
        toplevel.destroy();
        session.pump();
        assert_eq!(targets(&mut session), [small]);
        updater.destroy();
    }
}

#[test]
fn a_truncated_file_is_not_shown_and_harms_nobody() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(64, 64);
    session.log();
    session.recorder().uploads.clear();
    let (buffer, file) = session.buffer(64, 64, [1; 4]);
    file.set_len(100).unwrap();
    surface.attach(Some(&buffer), 0, 0);
    surface.commit();
    assert_eq!(session.log(), ["release"]);
    assert!(session.recorder().uploads.is_empty());
    assert!(session.recorder().layers.is_empty());
}

#[test]
fn an_image_outside_of_its_pool_disconnects_only_its_client() {
    let mut session = Session::new();
    session.pump();
    let handle = session.queue.handle();
    let file = tempfile::tempfile().unwrap();
    let pool = session.shm.create_pool(file.as_fd(), 4096, &handle, ());
    let format = wl_shm::Format::Argb8888;
    pool.create_buffer(0, 1 << 14, 1 << 14, 1 << 16, format, &handle, ());
    let error = session.try_pump().unwrap_err();
    assert!(error.contains("Protocol error 1"), "{error}");
    let path = session._directory.path().join("wayland-0");
    let mut other = UnixStream::connect(path).unwrap();
    let request = [1u32, 12 << 16, 2].map(u32::to_ne_bytes).concat();
    other.write_all(&request).unwrap();
    session.server.dispatch().unwrap();
    let mut answer = [0; 12];
    other.read_exact(&mut answer).unwrap();
    assert_eq!(answer[..4], 2u32.to_ne_bytes());
}

fn fence(name: &str) -> OwnedFd {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(name.as_bytes()).unwrap();
    std::io::Seek::rewind(&mut file).unwrap();
    file.into()
}

#[test]
fn images_made_at_once_for_different_moments_are_all_displayed() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(1920, 1080);
    let handle = session.queue.handle();
    let sync = session.buffers.get_surface_sync(&surface, &handle, ());
    session.pump();
    let images = [session.hardware_image(1), session.hardware_image(2)];
    for (image, second) in images.iter().zip([7, 8]) {
        sync.set_target_time(0, second, 0);
        surface.attach(Some(image), 0, 0);
        surface.commit();
    }
    session.pump();
    let frames = std::mem::take(&mut session.recorder().frames);
    let shown: Vec<_> = (frames.iter())
        .map(|frame| (*frame.image, frame.target_time))
        .collect();
    assert_eq!(shown, [(1, Some(7_000_000_000)), (2, Some(8_000_000_000))]);

    for image in &images {
        surface.attach(Some(image), 0, 0);
        surface.commit();
    }
    session.pump();
    let frames = std::mem::take(&mut session.recorder().frames);
    assert_eq!(frames.len(), 1);
}

#[test]
fn a_rendered_image_travels_with_its_fences_and_is_never_copied() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(1920, 1080);
    let handle = session.queue.handle();
    let sync = session.buffers.get_surface_sync(&surface, &handle, ());
    session.log();
    session.recorder().uploads.clear();

    let first = session.hardware_image(1);
    sync.set_acquire_fence(fence("rendered").as_fd());
    sync.set_target_time(0, 7, 500);
    surface.attach(Some(&first), 0, 0);
    surface.commit();
    assert!(session.log().is_empty());
    assert!(session.recorder().uploads.is_empty());
    let frame = session.recorder().frames.pop().unwrap();
    assert_eq!((*frame.image, frame.commit), (1, 1));
    assert_eq!(frame.target_time, Some(7_000_000_500));
    let mut acquire = String::new();
    File::from(frame.acquire.unwrap())
        .read_to_string(&mut acquire)
        .unwrap();
    assert_eq!(acquire, "rendered");

    let second = session.hardware_image(2);
    surface.attach(Some(&second), 0, 0);
    surface.commit();
    session.pump();
    let shown = session.recorder().frames.pop().unwrap();
    assert_eq!((*shown.image, shown.commit), (2, 2));
    assert!(shown.acquire.is_none() && shown.target_time.is_none());

    let id = shown.surface;
    session.server.presented(id, 2, 8_000_000_001);
    session.server.retired(id, Some(fence("scan-out")));
    assert_eq!(
        session.log(),
        ["presented 2 at 8.000000001", "released after scan-out"]
    );
    session.server.retired(id, None);
    assert_eq!(session.log(), ["release"]);
    session.server.retired(id, None);
    assert!(session.log().is_empty());
}

#[test]
fn the_limit_chosen_during_a_game_reaches_every_surface() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(1920, 1080);
    let handle = session.queue.handle();
    let _sync = session.buffers.get_surface_sync(&surface, &handle, ());
    assert!(!session.log().iter().any(|line| line.starts_with("limit")));
    let rate = |limit, refresh| FrameRate { limit, refresh };
    session.server.limit_frame_rate(rate(60, 120_000));
    assert_eq!(session.log(), ["limit 60 at 120000"]);
    let other = session.surface();
    let _other = session.buffers.get_surface_sync(&other, &handle, ());
    assert_eq!(session.log(), ["limit 60 at 120000"]);
    session.server.limit_frame_rate(rate(0, 144_000));
    assert_eq!(session.log(), ["limit 0 at 144000"; 2]);
}

#[test]
fn what_is_added_to_the_images_can_change_during_a_game() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(1920, 1080);
    let handle = session.queue.handle();
    let _sync = session.buffers.get_surface_sync(&surface, &handle, ());
    session.log();
    session.server.finish_images(Finishing {
        images: 2,
        flow: 60,
    });
    assert_eq!(session.log(), ["finishing 2, flow 60"]);
    session.server.finish_images(Finishing {
        images: 1,
        flow: 20,
    });
    assert_eq!(session.log(), ["finishing 1, flow 20"]);
    let other = session.surface();
    let _other = session.buffers.get_surface_sync(&other, &handle, ());
    assert_eq!(session.log(), ["finishing 1, flow 20"]);
}

#[test]
fn an_image_replaced_before_being_shown_is_given_back_at_once() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(1920, 1080);
    session.log();
    for image in [1, 2] {
        let buffer = session.hardware_image(image);
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
    }
    assert_eq!(session.log(), ["release"]);
    let frames = std::mem::take(&mut session.recorder().frames);
    assert_eq!(frames.iter().map(|f| *f.image).collect::<Vec<_>>(), [2]);
}

#[test]
fn a_game_faster_than_the_screen_shows_its_newest_image_at_each_refresh() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(1920, 1080);
    let handle = session.queue.handle();
    let sync = session.buffers.get_surface_sync(&surface, &handle, ());
    session.log();
    let make = |session: &mut Session, image| {
        let buffer = session.hardware_image(image);
        sync.set_acquire_fence(fence(&format!("drawing {image}")).as_fd());
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
        let log = session.log();
        let frames = std::mem::take(&mut session.recorder().frames);
        (log, frames.iter().map(|f| *f.image).collect::<Vec<_>>())
    };
    assert_eq!(make(&mut session, 1), (vec![], vec![1]));
    assert_eq!(make(&mut session, 2), (vec![], vec![]));
    let back = |image| vec![format!("released after drawing {image}")];
    assert_eq!(make(&mut session, 3), (back(2), vec![]));
    assert_eq!(make(&mut session, 4), (back(3), vec![]));
    assert!(session.server.wants_vsync());
    session.server.vsync(9_000_000_000);
    assert!(session.log().is_empty());
    let frames = std::mem::take(&mut session.recorder().frames);
    assert_eq!(frames.iter().map(|f| *f.image).collect::<Vec<_>>(), [4]);
    assert_eq!(make(&mut session, 5), (vec![], vec![]));
    session.server.vsync(9_016_000_000);
    session.log();
    session.recorder().frames.clear();

    let id = frames[0].surface;
    let made = session.server.take_made();
    assert_eq!(made.len(), 5);
    assert!(made.iter().all(|&(surface, _)| surface == id));
    assert!(made.windows(2).all(|pair| pair[0].1 <= pair[1].1));
    assert!(session.server.is_free(id) && session.server.take_made().is_empty());

    session.server.vsync(9_033_000_000);
    session.log();
    assert!(!session.server.wants_vsync());

    sync.set_target_time(0, 10, 0);
    make(&mut session, 6);
    assert!(!session.server.is_free(id) && session.server.take_made().is_empty());

    make(&mut session, 7);
    assert!(session.server.is_free(id));
    let (buffer, _file) = session.buffer(64, 64, [1; 4]);
    surface.attach(Some(&buffer), 0, 0);
    surface.commit();
    session.pump();
    assert!(!session.server.is_free(id));
}

#[test]
fn free_images_are_shown_when_their_moment_comes() {
    const HOUR: u64 = 3_600_000_000_000;
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(1920, 1080);
    let handle = session.queue.handle();
    let buffers: directec_buffer_manager_v1::DirectecBufferManagerV1 =
        session.globals.bind(&handle, 5..=5, ()).unwrap();
    let sync = buffers.get_surface_sync(&surface, &handle, ());
    session.log();
    let start = {
        let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        now.tv_sec as u64 * 1_000_000_000 + HOUR
    };
    let refresh = 1_000_000_000_000 / 144_000;
    let make = |session: &mut Session, image, moment: u64| {
        let buffer = session.hardware_image(image);
        sync.set_acquire_fence(fence(&format!("drawing {image}")).as_fd());
        let (high, low, nanoseconds) = directec_buffer_protocol::split_time(moment);
        sync.set_target_time(high, low, nanoseconds);
        sync.set_free();
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
        session.log()
    };
    let shown = |session: &mut Session, time| {
        session.server.vsync(time);
        let log = session.log();
        let frames = std::mem::take(&mut session.recorder().frames);
        assert!(frames.iter().all(|frame| frame.target_time.is_none()));
        (log, frames.iter().map(|f| *f.image).collect::<Vec<_>>())
    };
    let back = |image| format!("released after drawing {image}");

    assert!(make(&mut session, 1, start).is_empty());
    assert!(make(&mut session, 2, start + refresh).is_empty());
    assert!(session.recorder().frames.is_empty() && session.server.wants_vsync());
    assert_eq!(shown(&mut session, start), (vec![], vec![1]));
    assert_eq!(shown(&mut session, start + refresh), (vec![], vec![2]));

    let next = start + 2 * refresh;
    for (image, part) in (3..).zip(0..4) {
        assert!(make(&mut session, image, next + part * refresh / 4).is_empty());
    }
    let (log, images) = shown(&mut session, next);
    assert_eq!((log, images), (vec![back(3), back(4)], vec![5]));
    assert_eq!(shown(&mut session, next + refresh), (vec![], vec![6]));

    assert_eq!(session.server.take_made().len(), 6);

    for image in 10..16 {
        make(&mut session, image, start + HOUR);
    }
    let (_, images) = shown(&mut session, next + 2 * refresh);
    assert_eq!(images, [11]);

    let buffer = session.hardware_image(20);
    surface.attach(Some(&buffer), 0, 0);
    surface.commit();
    let log = session.log();
    assert_eq!(
        log.iter()
            .filter(|line| line.starts_with("released"))
            .count(),
        4
    );
    let (_, images) = shown(&mut session, next + 3 * refresh);
    assert_eq!(images, [20]);
}

#[test]
fn a_game_whose_window_is_hidden_is_not_left_waiting() {
    let mut session = Session::new();
    let surface = session.surface();
    let handle = session.queue.handle();
    let sync = session.buffers.get_surface_sync(&surface, &handle, ());
    session.log();
    assert!(!session.server.wants_vsync());

    for image in [1, 2] {
        let buffer = session.hardware_image(image);
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
    }
    assert_eq!(session.log(), ["release"]);
    assert!(session.server.wants_vsync());
    session.server.vsync(9_000_000_002);
    assert_eq!(session.log(), ["presented 2 at 9.000000002"]);
    assert!(!session.server.wants_vsync());
    session.server.vsync(9_100_000_000);
    assert!(session.log().is_empty());

    assert!(session.recorder().frames.is_empty());
    let (window, _toplevel) = session.window(1920, 1080);
    let place = session
        .subcompositor
        .get_subsurface(&surface, &window, &handle, ());
    place.set_desync();
    window.commit();
    session.pump();
    let frame = session.recorder().frames.pop().unwrap();
    assert_eq!((*frame.image, frame.commit), (2, 2));
    session.server.vsync(9_200_000_000);
    assert!(!session.server.wants_vsync());
    drop(sync);
}

#[test]
fn each_image_says_what_its_colours_mean() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(1920, 1080);
    let images = [
        session.hardware_image(1),
        session.hdr10_image(2),
        session.hardware_image(3),
    ];
    let mut shown = Vec::new();
    for image in &images {
        surface.attach(Some(image), 0, 0);
        surface.commit();
        session.pump();
        let frame = session.recorder().frames.pop().unwrap();
        shown.push((*frame.image, frame.is_hdr10));
    }
    assert_eq!(shown, [(1, false), (2, true), (3, false)]);
}

#[test]
fn a_promised_image_that_never_comes_does_not_block_the_session() {
    let mut session = Session::new();
    let handle = session.queue.handle();
    let (_silent, theirs) = UnixStream::pair().unwrap();
    session
        .buffers
        .create_buffer(theirs.as_fd(), 1920, 1080, &handle, ());
    let error = session.try_pump().unwrap_err();
    assert!(error.contains("no usable image") || error.contains("Protocol error 0"));
}

#[test]
fn a_paused_session_keeps_the_last_image_for_later() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(1920, 1080);
    session.log();
    session.server.set_paused(true);
    for image in [1, 2] {
        let buffer = session.hardware_image(image);
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
        session.pump();
    }
    assert_eq!(session.log(), ["release"]);
    assert!(session.recorder().frames.is_empty());
    session.recorder().layers.clear();

    session.server.set_paused(false);
    session.pump();
    assert_eq!(*session.recorder().frames[0].image, 2);
    assert_eq!(session.recorder().layers.len(), 1);
    session.recorder().layers.clear();
    session.server.set_paused(false);
    session.pump();
    assert_eq!(session.recorder().layers.len(), 1);
    assert_eq!(session.recorder().frames.len(), 1);
}

const fn motion(x: f64, y: f64) -> InputEvent {
    InputEvent::PointerMotion { x, y }
}

const fn delta(dx: f64, dy: f64) -> InputEvent {
    InputEvent::PointerDelta { dx, dy }
}

#[test]
fn a_wheel_and_two_fingers_both_give_whole_notches() {
    let mut session = Session::new();
    let _pointer = session.seat.get_pointer(&session.queue.handle(), ());
    let (_surface, _toplevel) = session.window(1920, 1080);
    session.log();
    let scroll = |dy| InputEvent::PointerScroll { dx: 0.0, dy };
    assert_eq!(session.send(scroll(-15.0)), ["notches -1", "scroll -15"]);
    assert_eq!(session.send(scroll(10.0)), ["scroll 10"]);
    assert_eq!(session.send(scroll(10.0)), ["notches 1", "scroll 10"]);
    assert_eq!(session.send(scroll(40.0)), ["notches 3", "scroll 40"]);
}

#[test]
fn a_game_can_hold_the_mouse_to_look_around() {
    let mut session = Session::new();
    let handle = session.queue.handle();
    let pointer = session.seat.get_pointer(&handle, ());
    let constraints: zwp_pointer_constraints_v1::ZwpPointerConstraintsV1 =
        session.globals.bind(&handle, 1..=1, ()).unwrap();
    let movements: zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1 =
        session.globals.bind(&handle, 1..=1, ()).unwrap();
    let (surface, _toplevel) = session.window(1920, 1080);
    session.send(motion(100.0, 100.0));
    assert!(!session.server.pointer().is_locked);

    let lifetime = zwp_pointer_constraints_v1::Lifetime::Persistent;
    let locked = constraints.lock_pointer(&surface, &pointer, None, lifetime, &handle, ());
    let relative = movements.get_relative_pointer(&pointer, &handle, ());
    assert_eq!(session.log(), ["locked"]);
    assert!(session.server.pointer().is_locked);
    assert_eq!(session.send(delta(-3.5, 2.0)), ["moved -3.5,2 at 5000"]);
    assert!(session.send(motion(500.0, 500.0)).is_empty());

    let (_other, dialog) = session.window(1920, 1080);
    let log = session.log();
    assert!(log.contains(&"unlocked".to_owned()), "{log:?}");
    assert!(!session.server.pointer().is_locked);
    dialog.destroy();
    let log = session.log();
    assert!(log.contains(&"locked".to_owned()), "{log:?}");

    locked.set_cursor_position_hint(960.0, 540.0);
    locked.destroy();
    relative.destroy();
    session.pump();
    assert!(!session.server.pointer().is_locked);
    assert_eq!(session.send(delta(1.0, 1.0)), ["motion 961,541"]);
    assert_eq!(session.send(delta(-5000.0, 9000.0)), ["motion 0,1079"]);
}

#[test]
fn movements_are_told_together_and_before_a_click() {
    let mut session = Session::new();
    let handle = session.queue.handle();
    let pointer = session.seat.get_pointer(&handle, ());
    let movements: zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1 =
        session.globals.bind(&handle, 1..=1, ()).unwrap();
    let _relative = movements.get_relative_pointer(&pointer, &handle, ());
    let (_surface, _toplevel) = session.window(1920, 1080);
    session.send(motion(100.0, 100.0));
    for _ in 0..3 {
        session.server.input(delta(0.5, 2.0), 5);
    }
    let press = InputEvent::PointerButton {
        button: 272,
        pressed: true,
    };
    assert_eq!(
        session.send(press),
        [
            "moved 1.5,6 at 5000",
            "motion 101.5,106",
            "button 272 Pressed"
        ]
    );
    assert!(!session.server.wants_vsync());
}

#[test]
fn a_busy_program_is_neither_cut_off_nor_flooded() {
    let mut session = Session::new();
    let handle = session.queue.handle();
    let pointer = session.seat.get_pointer(&handle, ());
    let _keyboard = session.seat.get_keyboard(&handle, ());
    let movements: zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1 =
        session.globals.bind(&handle, 1..=1, ()).unwrap();
    let _relative = movements.get_relative_pointer(&pointer, &handle, ());
    let (_surface, _toplevel) = session.window(1920, 1080);
    session.send(motion(0.0, 0.0));
    session.log();

    const MOVEMENTS: usize = 50_000;
    const KEYS: usize = 20_000;
    for _ in 0..MOVEMENTS {
        session.server.input(delta(1.0, 0.0), 5);
        session.server.dispatch().unwrap();
    }
    for index in 0..KEYS {
        let pressed = index % 2 == 0;
        session
            .server
            .input(InputEvent::Key { code: 30, pressed }, 5);
        session.server.dispatch().unwrap();
    }
    assert!(session.server.wants_vsync());

    session.try_read().unwrap();
    for _ in 0..1000 {
        if !session.server.wants_vsync() {
            break;
        }
        session.server.dispatch().unwrap();
        session.try_read().unwrap();
    }
    let log = session.app.take();
    let moved = |line: &String| {
        let (x, _) = line.strip_prefix("moved ")?.split_once(',')?;
        x.parse::<f64>().ok()
    };
    let movements: Vec<_> = log.iter().filter_map(moved).collect();
    assert_eq!(movements.iter().sum::<f64>(), MOVEMENTS as f64);
    assert!(movements.len() < 1000, "{}", movements.len());
    let keys = log.iter().filter(|line| line.starts_with("key ")).count();
    assert_eq!(keys, KEYS);
}

#[test]
fn a_game_can_keep_the_mouse_in_a_part_of_its_window() {
    let mut session = Session::new();
    let handle = session.queue.handle();
    let pointer = session.seat.get_pointer(&handle, ());
    let constraints: zwp_pointer_constraints_v1::ZwpPointerConstraintsV1 =
        session.globals.bind(&handle, 1..=1, ()).unwrap();
    let (surface, _toplevel) = session.window(800, 600);
    session.send(motion(600.0, 300.0));
    let region = session.compositor.create_region(&handle, ());
    region.add(10, 10, 100, 100);
    let lifetime = zwp_pointer_constraints_v1::Lifetime::Persistent;
    let confined =
        constraints.confine_pointer(&surface, &pointer, Some(&region), lifetime, &handle, ());
    assert_eq!(session.log(), ["confined"]);
    assert!(!session.server.pointer().is_locked);
    assert_eq!(session.send(motion(0.0, 0.0)), ["motion 10,10"]);
    assert_eq!(session.send(delta(500.0, 20.0)), ["motion 109,30"]);

    confined.set_region(None);
    session.pump();
    assert_eq!(session.send(motion(1919.0, 1079.0)), ["motion 799,599"]);
    confined.destroy();
    session.pump();
    assert_eq!(session.send(motion(0.0, 0.0)), ["leave"]);

    constraints.lock_pointer(&surface, &pointer, None, lifetime, &handle, ());
    constraints.lock_pointer(&surface, &pointer, None, lifetime, &handle, ());
    let error = session.try_pump().unwrap_err();
    assert!(error.contains("Protocol error 1"), "{error}");
}

#[test]
fn the_cursor_is_the_one_of_the_game() {
    let mut session = Session::new();
    let handle = session.queue.handle();
    let pointer = session.seat.get_pointer(&handle, ());
    let shapes: wp_cursor_shape_manager_v1::WpCursorShapeManagerV1 =
        session.globals.bind(&handle, 1..=2, ()).unwrap();
    let device = shapes.get_pointer(&pointer, &handle, ());
    let (_surface, toplevel) = session.window(1920, 1080);
    let cursor = |session: &mut Session| {
        session.pump();
        session.server.pointer().cursor
    };
    assert_eq!(session.server.pointer(), PointerState::default());
    device.set_shape(1, wp_cursor_shape_device_v1::Shape::Text);
    assert_eq!(cursor(&mut session), "text");

    let image = session.surface();
    session.show(&image, 32, 32, [7; 4]);
    pointer.set_cursor(1, Some(&image), 4, 5);
    assert_eq!(cursor(&mut session), "none");
    session.send(motion(100.0, 100.0));
    assert!(session.server.wants_vsync());
    session.server.vsync(20_000_000);
    session.pump();
    let target = session.recorder().layers.last().unwrap().target;
    assert_eq!(target, Rect::new(96, 95, 32, 32));
    assert!(!session.server.wants_vsync());

    pointer.set_cursor(1, None, 0, 0);
    assert_eq!(cursor(&mut session), "none");
    assert_eq!(session.recorder().layers.len(), 1);
    toplevel.destroy();
    assert_eq!(cursor(&mut session), "default");
}

#[test]
fn the_text_of_the_screen_keyboard_reaches_the_program() {
    let mut session = Session::new();
    let handle = session.queue.handle();
    let manager: zwp_text_input_manager_v3::ZwpTextInputManagerV3 =
        session.globals.bind(&handle, 1..=1, ()).unwrap();
    let input = manager.get_text_input(&session.seat, &handle, ());
    let (_surface, toplevel) = session.window(800, 600);
    let log = session.log();
    assert_eq!(log.last().unwrap(), "text focus");
    session.server.commit_text("a");
    assert!(session.log().is_empty());

    input.enable();
    input.commit();
    session.pump();
    session.server.commit_text("Épée €");
    assert_eq!(session.log(), ["text Some(\"Épée €\")", "done 1"]);

    toplevel.destroy();
    assert_eq!(session.log(), ["text blur"]);
    session.server.commit_text("b");
    assert!(session.log().is_empty());
}

#[test]
fn texts_are_copied_between_windows_and_android() {
    const TEXT: &str = "text/plain;charset=utf-8";
    let mut session = Session::new();
    let handle = session.queue.handle();
    let manager: zwlr_data_control_manager_v1::ZwlrDataControlManagerV1 =
        session.globals.bind(&handle, 1..=1, ()).unwrap();
    session.log();
    let device = manager.get_data_device(&session.seat, &handle, ());
    assert_eq!(session.log(), ["nothing"]);

    let long = "é".repeat(100_000);
    session.server.set_clipboard(&long);
    assert_eq!(session.log(), [TEXT, "offer"]);
    let paste = |session: &mut Session, kind: &str| {
        let (mut ours, theirs) = std::io::pipe().unwrap();
        let offer = session.app.offer.clone().unwrap();
        offer.receive(kind.into(), theirs.as_fd());
        drop(theirs);
        session.pump();
        let mut text = String::new();
        ours.read_to_string(&mut text).unwrap();
        text
    };
    assert_eq!(paste(&mut session, TEXT), long);
    assert_eq!(paste(&mut session, "image/png"), "");
    assert!(session.server.take_copied().is_none());

    let source = manager.create_data_source(&handle, ());
    source.offer("text/rtf".into());
    source.offer(TEXT.into());
    device.set_selection(Some(&source));
    let send = format!("send {TEXT}");
    assert_eq!(session.log(), ["text/rtf", TEXT, "offer", &send]);
    let mut text = String::new();
    let copied = session.server.take_copied().unwrap();
    File::from(copied).read_to_string(&mut text).unwrap();
    assert_eq!(text, "from Windows");
    assert_eq!(paste(&mut session, "text/rtf"), "from Windows");
    assert_eq!(session.log(), ["send text/rtf"]);

    let picture = manager.create_data_source(&handle, ());
    picture.offer("image/png".into());
    device.set_selection(Some(&picture));
    assert_eq!(session.log(), ["cancelled", "image/png", "offer"]);
    assert!(session.server.take_copied().is_none());

    picture.destroy();
    assert_eq!(session.log(), ["nothing"]);
}

#[test]
fn interpolated_buffers_do_not_contribute_to_either_game_counter() {
    let mut session = Session::new();
    let (surface, _toplevel) = session.window(1920, 1080);
    let handle = session.queue.handle();
    let buffers: directec_buffer_manager_v1::DirectecBufferManagerV1 =
        session.globals.bind(&handle, 6..=6, ()).unwrap();
    let sync = buffers.get_surface_sync(&surface, &handle, ());
    session.log();
    for image in 1..=4 {
        let buffer = session.hardware_image(image);
        if image == 1 || image == 3 {
            sync.set_generated();
        }
        if image >= 3 {
            sync.set_target_time(0, 10 + u32::from(image), 0);
        }
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
        session.log();
        assert_eq!(session.server.take_made().len(), usize::from(image == 2));
        if image >= 3 {
            let frames = std::mem::take(&mut session.recorder().frames);
            assert!(frames
                .iter()
                .any(|f| *f.image == image && f.count_on_present == (image == 4)));
        }
    }
}

#[test]
fn portable_pacing_is_versioned_and_replayed_to_new_windows() {
    for version in [6, 7] {
        let mut session = Session::new();
        let (surface, _toplevel) = session.window(1920, 1080);
        let handle = session.queue.handle();
        session.server.set_pico_pacing(true);
        let buffers: directec_buffer_manager_v1::DirectecBufferManagerV1 = session
            .globals
            .bind(&handle, version..=version, ())
            .unwrap();
        let _sync = buffers.get_surface_sync(&surface, &handle, ());
        let votes = |s: &mut Session| {
            s.log()
                .into_iter()
                .filter(|v| v.starts_with("pico "))
                .collect::<Vec<_>>()
        };
        let count = usize::from(version == 7);
        assert_eq!(votes(&mut session), vec!["pico 1"; count]);
        session.server.set_pico_pacing(true);
        assert!(votes(&mut session).is_empty());
        session.server.set_pico_pacing(false);
        assert_eq!(votes(&mut session), vec!["pico 0"; count]);
    }
}

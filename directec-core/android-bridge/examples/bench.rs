// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Runs Windows programs as the application does, without a phone: see `bench/README.md`.
//!
//! `bench <files of the application> <native libraries> install <archive>...`
//! `bench <files of the application> <native libraries> run <session.json> <folder for the pictures>`
//!
//! The picture stays in memory. A program gives orders to the bench by printing lines that
//! begin with `@` and a number of its own, as `@12 key 30 1`: see `Bench::obey`.

#[cfg(not(target_os = "android"))]
fn main() {}

#[cfg(target_os = "android")]
fn main() -> std::process::ExitCode {
    match android::run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(code) => code,
        Err(error) => {
            println!("bench: {error}");
            std::process::ExitCode::from(125)
        }
    }
}

#[cfg(target_os = "android")]
mod android {
    use directec::{monitor_size, Core, Phone, SessionRequest};
    use directec_compositor::input::InputEvent;
    use directec_compositor::scene::{Layer, SurfaceId};
    use directec_compositor::server::{Finishing, Frame, Image, Monitor, Presenter, Server};
    use directec_direct_debug::{Capture, Source};
    use directec_gamepad_hub::{Hub, Pad, SOCKET};
    use directec_hardware_buffer::{self as graphics, HardwareBuffer};
    use directec_runtime::LaunchPlan;
    use directec_session::launch::{Host, Launch, Phase};
    use directec_session::process::{is_guest, is_running, stop_all, Exit, Program};
    use rustix::event::{eventfd, poll, EventfdFlags, PollFd, PollFlags, Timespec};
    use rustix::fs::{fcntl_getfl, fcntl_setfl, OFlags};
    use rustix::time::{clock_gettime, ClockId};
    use serde::Deserialize;
    use serde_json::json;
    use std::cell::{Cell, RefCell};
    use std::collections::{HashMap, VecDeque};
    use std::error::Error;
    use std::io::{self, Read, Write};
    use std::os::fd::{AsFd, OwnedFd};
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    const PANEL: (i32, i32) = (1280, 720);
    /// Code of a session that had to be stopped.
    const TOO_LONG: u8 = 124;

    #[derive(Deserialize)]
    struct Session {
        request: SessionRequest,
        /// The session is stopped after this time.
        seconds: u64,
        /// How long it is kept without program nor window.
        #[serde(default)]
        patience: u64,
        /// For the programs that give none: seconds since the start, then the order. In order.
        #[serde(default)]
        orders: VecDeque<(u64, String)>,
    }

    pub fn run(arguments: &[String]) -> Result<ExitCode, Box<dyn Error>> {
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match arguments[..] {
            [files, libraries, "install", ref archives @ ..] => {
                let core = Core::new(files, libraries).map_err(|e| e.detail)?;
                for archive in archives {
                    let request = json!({ "job": "bench", "archive": archive });
                    println!("{}", core.call("components/install", &request.to_string()));
                }
                Ok(ExitCode::SUCCESS)
            }
            [files, libraries, "run", session, pictures] => {
                let core = Core::new(files, libraries).map_err(|e| e.detail)?;
                let session = serde_json::from_str(&std::fs::read_to_string(session)?)?;
                run_session(&core, session, pictures.into())
            }
            _ => Err("wrong arguments: see the first lines of bench.rs".into()),
        }
    }

    fn run_session(
        core: &Core,
        session: Session,
        pictures: PathBuf,
    ) -> Result<ExitCode, Box<dyn Error>> {
        let mut request = session.request;
        let phone = Phone {
            keyboard: "fr".into(),
            language: "fr-FR".into(),
            dns: vec!["127.0.0.53".into()],
        };
        phone.complete(&mut request.settings);
        let layout = core.layout().clone();
        layout.prepare()?;
        let mut stack = core.stack(&request).map_err(|e| e.detail)?;
        let dlss = (core.replace_dlss(&mut request, &mut stack)).map_err(|e| e.detail)?;
        if let Err(refusal) = &dlss {
            println!("== {refusal}");
        }
        let launch = Launch {
            stack,
            dlss: dlss.ok().flatten(),
            prefix: core.prefix(&request).map_err(|e| e.detail)?,
            layout: layout.clone(),
            settings: request.settings,
            fingerprint: request.fingerprint,
            target: request.target,
            build: request.build,
            panel: PANEL,
        };
        let (width, height) = monitor_size(&launch.settings, PANEL);
        let monitor = Monitor {
            width,
            height,
            refresh: 60_000,
        };
        let start = Instant::now();
        let pads = Hub::new(&layout.run().join(SOCKET), move |rumble| {
            println!("rumble {} {} {}", rumble.slot, rumble.low, rumble.high);
        })?;
        let screen = Screen::start(layout.run().join("wayland-0"), monitor, pictures)?;
        let log = std::fs::File::create(layout.logs().join("session.log"))?;
        let bench = Bench {
            capture: Arc::new(Capture::new(50_000).with_log(log, 64 << 20)),
            screen,
            pads,
            start,
            limit: Duration::from_secs(session.seconds),
            patience: Duration::from_secs(session.patience),
            read: Cell::new(0),
            orders: RefCell::new(session.orders),
        };
        let result = launch.run(&bench);
        // What the last processes wrote may still be on its way.
        std::thread::sleep(Duration::from_millis(200));
        bench.follow();
        for finding in bench.capture.findings() {
            println!("finding {}", serde_json::to_string(&finding)?);
        }
        println!("== over after {} ms", start.elapsed().as_millis());
        Ok(match result? {
            Some(Exit::Code(code)) => {
                println!("== code {code}");
                ExitCode::from(u8::try_from(code).unwrap_or(1))
            }
            Some(exit) => {
                println!("== {exit:?}");
                ExitCode::FAILURE
            }
            None => {
                println!("== stopped: the program had not ended");
                ExitCode::from(TOO_LONG)
            }
        })
    }

    struct Bench {
        capture: Arc<Capture>,
        screen: Screen,
        pads: Hub,
        start: Instant,
        limit: Duration,
        patience: Duration,
        /// Last event printed.
        read: Cell<u64>,
        orders: RefCell<VecDeque<(u64, String)>>,
    }

    impl Bench {
        /// Prints what the programs wrote, and does what they ask for.
        fn follow(&self) {
            let mut output = io::stdout().lock();
            for event in self.capture.events_after(self.read.get(), usize::MAX) {
                self.read.set(event.seq);
                let origin = if event.source == Source::Program {
                    String::new()
                } else {
                    format!("{:?} {:?} {} ", event.source, event.level, event.channel)
                };
                let _ = write!(output, "{:>7} {origin}{}", event.at_ms, event.text);
                let _ = match event.repeats {
                    0 | 1 => writeln!(output),
                    count => writeln!(output, " (x{count})"),
                };
                if let Some(order) = event.text.strip_prefix('@') {
                    // Its number only makes each line different.
                    let order = order.split_once(' ').map_or("", |(_, order)| order);
                    if self.obey(order).is_none() {
                        let _ = writeln!(output, "bench: order not understood");
                    }
                }
            }
        }

        fn obey(&self, order: &str) -> Option<()> {
            let mut words = order.split_whitespace();
            let name = words.next()?;
            if name == "picture" {
                self.screen.send(Command::Picture(words.next()?.to_owned()));
                return Some(());
            }
            if name == "phone" {
                self.screen.send(Command::Phone);
                return Some(());
            }
            let numbers: Vec<i32> = words.map(str::parse).collect::<Result<_, _>>().ok()?;
            match (name, numbers.as_slice()) {
                ("key", &[code, pressed]) => self.input(InputEvent::Key {
                    code: code as u32,
                    pressed: pressed != 0,
                }),
                ("motion", &[x, y]) => self.input(InputEvent::PointerMotion {
                    x: x.into(),
                    y: y.into(),
                }),
                ("delta", &[dx, dy]) => self.input(InputEvent::PointerDelta {
                    dx: dx.into(),
                    dy: dy.into(),
                }),
                ("button", &[button, pressed]) => self.input(InputEvent::PointerButton {
                    button: button as u32,
                    pressed: pressed != 0,
                }),
                // In notches, upwards, as Android counts them: see `GameView.scroll`.
                ("scroll", &[notches]) => self.input(InputEvent::PointerScroll {
                    dx: 0.0,
                    dy: f64::from(notches) * -15.0,
                }),
                // Images for each one of the game, then the sharpness or -1.
                ("finish", &[images, sharpness]) => {
                    let sharpness = u32::try_from(sharpness).ok();
                    let images = images as u32;
                    self.screen
                        .send(Command::Finish(Finishing { images, sharpness }));
                }
                ("pad", &[slot]) => self.pads.update(slot as usize, None),
                ("pad", &[slot, buttons, ref axes @ ..]) => {
                    let mut pad = Pad {
                        vendor: 0x045e,
                        product: 0x028e,
                        version: 0x0110,
                        buttons: buttons as u32,
                        name: "Bench pad".into(),
                        ..Pad::default()
                    };
                    for (to, from) in pad.axes.iter_mut().zip(axes) {
                        *to = *from as i16;
                    }
                    self.pads.update(slot as usize, Some(pad));
                }
                _ => return None,
            }
            Some(())
        }

        fn input(&self, event: InputEvent) {
            let time = self.start.elapsed().as_millis() as u32;
            self.screen.send(Command::Input(event, time));
        }
    }

    impl Host for Bench {
        fn start(&self, plan: &LaunchPlan) -> io::Result<Program> {
            println!("== start {}", plan.arguments.join(" "));
            Program::start(plan, &self.capture)
        }

        fn stop_all(&self) {
            stop_all(is_guest, Duration::from_secs(5));
        }

        fn has_windows(&self) -> bool {
            self.screen.has_windows.load(Ordering::Relaxed)
        }

        fn is_running(&self, part: &str) -> bool {
            is_running(is_guest, part)
        }

        /// Asked ten times a second while a program runs.
        fn is_cancelled(&self) -> bool {
            self.follow();
            let now = self.start.elapsed().as_secs();
            let mut orders = self.orders.borrow_mut();
            while orders.front().is_some_and(|(at, _)| *at <= now) {
                let order = orders.pop_front().map(|(_, order)| order);
                if order.and_then(|order| self.obey(&order)).is_none() {
                    println!("bench: order not understood");
                }
            }
            self.start.elapsed() > self.limit
        }

        fn enter(&self, phase: Phase) {
            println!("== {phase:?} at {} ms", self.start.elapsed().as_millis());
        }

        fn compiled(&self, done: usize, total: usize) {
            if done == 0 || done == total {
                println!("== shaders {done}/{total}");
            }
        }

        fn note(&self, text: &str) {
            println!("== {text}");
        }

        fn patience(&self) -> Duration {
            self.patience
        }
    }

    enum Command {
        Input(InputEvent, u32),
        Finish(Finishing),
        Picture(String),
        /// Copies a text, as the player would. From then on, adds a word to each text that a
        /// program copies.
        Phone,
    }

    /// The compositor of the application, with a picture in memory instead of a panel.
    struct Screen {
        commands: Sender<Command>,
        wake: Arc<OwnedFd>,
        has_windows: Arc<AtomicBool>,
    }

    impl Screen {
        fn start(socket: PathBuf, monitor: Monitor, pictures: PathBuf) -> io::Result<Self> {
            std::fs::create_dir_all(&pictures)?;
            let (commands, received) = channel();
            let wake = Arc::new(eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?);
            let has_windows = Arc::new(AtomicBool::new(false));
            let (is_ready, ready) = channel();
            std::thread::spawn({
                let (wake, has_windows) = (wake.clone(), has_windows.clone());
                move || {
                    let picture = Picture::new(monitor);
                    let mut server = match Server::new(socket, monitor, "fr", picture) {
                        Ok(server) => server,
                        Err(error) => return drop(is_ready.send(Err(error))),
                    };
                    let _ = is_ready.send(Ok(()));
                    if let Err(error) = show(&mut server, &received, &wake, &has_windows, &pictures)
                    {
                        println!("bench: screen: {error}");
                    }
                }
            });
            ready.recv().map_err(io::Error::other)??;
            Ok(Self {
                commands,
                wake,
                has_windows,
            })
        }

        fn send(&self, command: Command) {
            let _ = self.commands.send(command);
            let _ = rustix::io::write(&self.wake, &1u64.to_ne_bytes());
        }
    }

    fn show(
        server: &mut Server<Picture>,
        commands: &Receiver<Command>,
        wake: &OwnedFd,
        has_windows: &AtomicBool,
        pictures: &Path,
    ) -> io::Result<()> {
        let start = Instant::now();
        // The same instant, as games know it.
        let clock = clock_gettime(ClockId::Monotonic);
        let clock = clock.tv_sec as u64 * 1_000_000_000 + clock.tv_nsec as u64;
        let period = Duration::from_nanos(16_666_667);
        let mut next = start + period;
        let mut asked = Vec::new();
        let mut answers = false;
        loop {
            let left = next.saturating_duration_since(Instant::now());
            let left = Timespec {
                tv_sec: 0,
                tv_nsec: left.as_nanos() as _,
            };
            let clients = server.clients_fd().try_clone_to_owned()?;
            let listening = server.listening_fd();
            let mut fds = [
                PollFd::new(wake, PollFlags::IN),
                PollFd::new(&clients, PollFlags::IN),
                PollFd::new(&listening, PollFlags::IN),
            ];
            match poll(&mut fds, Some(&left)) {
                Err(rustix::io::Errno::INTR) | Ok(_) => {}
                Err(error) => return Err(error.into()),
            }
            let _ = rustix::io::read(wake, &mut [0; 8]);
            for command in commands.try_iter() {
                match command {
                    Command::Input(event, time) => server.input(event, time),
                    Command::Finish(finishing) => server.finish_images(finishing),
                    Command::Phone => {
                        server.set_clipboard("Épée du téléphone");
                        answers = true;
                    }
                    Command::Picture(name) => asked.push(pictures.join(format!("{name}.ppm"))),
                }
            }
            if Instant::now() >= next {
                let time = clock + (next - start).as_nanos() as u64;
                next += period;
                let turn = server.presenter().turn(time);
                for surface in turn.retired {
                    server.retired(surface, None);
                }
                for (surface, commit) in turn.presented {
                    server.presented(surface, commit, time);
                }
                for file in asked.drain(..) {
                    server.presenter().save(&file)?;
                }
                server.vsync(time);
            }
            server.dispatch()?;
            if let Some(copied) = server.take_copied().filter(|_| answers) {
                // Its program was just asked for it.
                let mut text = String::new();
                std::fs::File::from(copied).read_to_string(&mut text)?;
                server.set_clipboard(&(text + ", lu"));
            }
            has_windows.store(server.has_windows(), Ordering::Relaxed);
        }
    }

    struct Pixels {
        width: i32,
        height: i32,
        has_alpha: bool,
        /// B, G, R, A.
        bytes: Vec<u8>,
    }

    impl Pixels {
        /// What a game drew, `width` and `height` being the size of the image.
        fn read(image: &HardwareBuffer, (width, height): (i32, i32)) -> Option<Self> {
            let mut bytes = Vec::new();
            let read = image.read(|pixels, stride, format| {
                let size = if format == graphics::FORMAT_R16G16B16A16_FLOAT {
                    8
                } else {
                    4
                };
                for line in pixels.chunks(stride).take(height as usize) {
                    for pixel in line.chunks_exact(size).take(width as usize) {
                        bytes.extend(color_of(pixel, format));
                    }
                }
            });
            read.ok().map(|()| Self {
                width,
                height,
                has_alpha: false,
                bytes,
            })
        }
    }

    /// B, G, R and a fourth byte.
    fn color_of(pixel: &[u8], format: u32) -> [u8; 4] {
        match (format, pixel) {
            (graphics::FORMAT_R8G8B8A8, &[red, green, blue, _]) => [blue, green, red, 255],
            (graphics::FORMAT_R10G10B10A2, &[a, b, c, d]) => {
                let pixel = u32::from_le_bytes([a, b, c, d]);
                let part = |shift: u32| (pixel >> shift >> 2) as u8;
                [part(20), part(10), part(0), 255]
            }
            (graphics::FORMAT_R16G16B16A16_FLOAT, half) => {
                // Linear, one being the white of ordinary images.
                let part = |at: usize| {
                    let half = u16::from_le_bytes([half[at], half[at + 1]]);
                    let (exponent, fraction) = (i32::from(half >> 10 & 31), f32::from(half & 1023));
                    let linear = match (half >> 15, exponent) {
                        (1, _) => 0.0,
                        (_, 0) => fraction / 1024.0 * 2f32.powi(-14),
                        _ => (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
                    };
                    let encoded = if linear <= 0.003_130_8 {
                        linear * 12.92
                    } else {
                        1.055 * linear.powf(1.0 / 2.4) - 0.055
                    };
                    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
                };
                [part(4), part(2), part(0), 255]
            }
            (_, &[blue, green, red, _]) => [blue, green, red, 255],
            _ => [0, 0, 0, 255],
        }
    }

    enum Content {
        Copied(Pixels),
        /// Drawn by the graphics processor, with the size it was announced with.
        Rendered(Arc<Rendered>),
    }

    struct Rendered {
        image: HardwareBuffer,
        size: (i32, i32),
    }

    /// A picture to come, as SurfaceFlinger gets it.
    struct Change {
        layers: Vec<Layer>,
        frames: Vec<Frame<Rendered>>,
        uploads: Vec<(SurfaceId, Pixels)>,
        gone: Vec<SurfaceId>,
    }

    /// What one turn of the screen did.
    #[derive(Default)]
    struct Turn {
        retired: Vec<SurfaceId>,
        presented: Vec<(SurfaceId, u32)>,
    }

    struct Picture {
        size: (i32, i32),
        surfaces: HashMap<SurfaceId, Content>,
        layers: Vec<Layer>,
        /// In order.
        waiting: VecDeque<Change>,
        /// For the next change.
        uploads: Vec<(SurfaceId, Pixels)>,
        gone: Vec<SurfaceId>,
        /// Images drawn by programs and shown since the last picture, and the size of the
        /// last one.
        shown: (usize, (i32, i32)),
    }

    impl Picture {
        fn new(monitor: Monitor) -> Self {
            Self {
                size: (monitor.width, monitor.height),
                surfaces: HashMap::new(),
                layers: Vec::new(),
                waiting: VecDeque::new(),
                uploads: Vec::new(),
                gone: Vec::new(),
                shown: (0, (0, 0)),
            }
        }

        /// Shows everything whose time has come. `now` is in nanoseconds.
        fn turn(&mut self, now: u64) -> Turn {
            let mut turn = Turn::default();
            let is_early = |change: &Change| {
                let targets = change.frames.iter().filter_map(|frame| frame.target_time);
                targets.max().is_some_and(|target| target > now)
            };
            while self.waiting.front().is_some_and(|next| !is_early(next)) {
                let Some(change) = self.waiting.pop_front() else {
                    break;
                };
                let mut replace = |surface, content| {
                    let old = match content {
                        Some(content) => self.surfaces.insert(surface, content),
                        None => self.surfaces.remove(&surface),
                    };
                    if let Some(Content::Rendered(_)) = old {
                        turn.retired.push(surface);
                    }
                };
                for surface in change.gone {
                    replace(surface, None);
                }
                for (surface, pixels) in change.uploads {
                    replace(surface, Some(Content::Copied(pixels)));
                }
                for frame in change.frames {
                    self.shown = (self.shown.0 + 1, frame.image.size);
                    replace(frame.surface, Some(Content::Rendered(frame.image)));
                    turn.presented.push((frame.surface, frame.commit));
                }
                self.layers = change.layers;
            }
            turn
        }

        fn color(&self, surfaces: &HashMap<SurfaceId, &Pixels>, x: i32, y: i32) -> [u8; 3] {
            let mut color = [0; 3];
            for layer in &self.layers {
                let (area, crop) = (layer.target, layer.crop);
                let (dx, dy) = (x - area.x, y - area.y);
                let Some(pixels) = surfaces.get(&layer.surface) else {
                    continue;
                };
                if dx < 0 || dy < 0 || dx >= area.width || dy >= area.height {
                    continue;
                }
                let part = |at: i32, length: i32| (f64::from(at) + 0.5) / f64::from(length);
                let column = (crop.x + part(dx, area.width) * crop.width) as i32;
                let line = (crop.y + part(dy, area.height) * crop.height) as i32;
                if column >= pixels.width || line >= pixels.height {
                    continue;
                }
                let from = (line * pixels.width + column) as usize * 4;
                let Some(&[blue, green, red, alpha]) = pixels.bytes.get(from..from + 4) else {
                    continue;
                };
                let under = if pixels.has_alpha {
                    255 - u32::from(alpha)
                } else {
                    0
                };
                for (to, over) in color.iter_mut().zip([red, green, blue]) {
                    *to = (u32::from(*to) * under / 255 + u32::from(over)).min(255) as u8;
                }
            }
            color
        }

        fn save(&mut self, file: &Path) -> io::Result<()> {
            let (width, height) = self.size;
            let (count, last) = self.shown;
            println!(
                "bench: {count} images shown, the last of {}x{}",
                last.0, last.1
            );
            self.shown.0 = 0;
            let mut read = Vec::new();
            let mut surfaces = HashMap::new();
            for (&surface, content) in &self.surfaces {
                match content {
                    Content::Copied(pixels) => drop(surfaces.insert(surface, pixels)),
                    Content::Rendered(rendered) => {
                        match Pixels::read(&rendered.image, rendered.size) {
                            Some(pixels) => read.push((surface, pixels)),
                            None => println!("bench: an image cannot be read"),
                        }
                    }
                }
            }
            surfaces.extend(read.iter().map(|(surface, pixels)| (*surface, pixels)));
            let mut image = format!("P6\n{width} {height}\n255\n").into_bytes();
            for y in 0..height {
                for x in 0..width {
                    image.extend(self.color(&surfaces, x, y));
                }
            }
            std::fs::write(file, image)
        }
    }

    impl Presenter for Picture {
        type Hardware = Rendered;

        fn import(&mut self, socket: OwnedFd, size: (i32, i32)) -> Option<Rendered> {
            let flags = fcntl_getfl(&socket).ok()?;
            fcntl_setfl(&socket, flags | OFlags::NONBLOCK).ok()?;
            HardwareBuffer::receive(socket.as_fd())
                .ok()
                .filter(|image| image.is_displayable(size))
                .map(|image| Rendered { image, size })
        }

        fn upload(&mut self, surface: SurfaceId, image: Image<'_>) {
            let line = image.width as usize * 4;
            let lines = image.pixels.chunks(image.stride as usize);
            let bytes = lines
                .take(image.height as usize)
                .flat_map(|pixels| &pixels[..line])
                .copied()
                .collect();
            let pixels = Pixels {
                width: image.width,
                height: image.height,
                has_alpha: image.has_alpha,
                bytes,
            };
            self.uploads.push((surface, pixels));
        }

        fn forget(&mut self, surface: SurfaceId) {
            self.uploads.retain(|(other, _)| *other != surface);
            self.gone.push(surface);
        }

        fn present(&mut self, layers: &[Layer], frames: Vec<Frame<Rendered>>) {
            self.waiting.push_back(Change {
                layers: layers.to_vec(),
                frames,
                uploads: std::mem::take(&mut self.uploads),
                gone: std::mem::take(&mut self.gone),
            });
        }
    }
}

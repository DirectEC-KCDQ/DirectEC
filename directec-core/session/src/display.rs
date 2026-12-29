// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::copies::read_copy;
use crate::looper::Looper;
use crate::stats::{FrameTimes, Smoothness};
use directec_compositor::input::InputEvent;
use directec_compositor::scene::{Fit, SurfaceId};
use directec_compositor::server::{Finishing, FrameRate, Monitor, PointerState, Server};
use directec_cores::pico::{display_vote, Pico, Stage, Wishes};
use directec_flux::{tell, Series};
use directec_presenter::{signal_time, Event, SurfacePresenter, Window};
use rustix::event::{eventfd, poll, EventfdFlags, PollFd, PollFlags, Timespec};
use std::fs::File;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

enum Command {
    Attach(Window, (i32, i32)),
    Resize((i32, i32)),
    Detach(SyncSender<()>),
    Input(InputEvent, u32),
    Text(String),
    Clipboard(String),
    ReleaseKeys(u32),
    LimitFrameRate(FrameRate),
    FinishImages(Finishing),
    ShowMenu(bool),
    LetOneWindowIn,
    Stop,
}

pub struct Config {
    pub socket: PathBuf,
    pub monitor: Monitor,
    pub keyboard_layout: String,
    pub wishes: Wishes,
    pub is_exclusive: bool,
}

#[derive(Default)]
struct Status {
    has_windows: AtomicBool,
    has_shown: AtomicBool,
    frames: Mutex<FrameTimes>,
}

pub struct Display {
    commands: Mutex<Sender<Command>>,
    wake: Arc<OwnedFd>,
    monitor: (i32, i32),
    fit: Mutex<Fit>,
    status: Arc<Status>,
    thread: Option<JoinHandle<()>>,
}

impl Display {
    pub fn start(
        config: Config,
        window: Window,
        size: (i32, i32),
        on_pointer: impl Fn(PointerState) + Send + 'static,
        on_copy: impl Fn(String) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let monitor = (config.monitor.width, config.monitor.height);
        let (commands, received) = channel();
        let (sender, is_ready) = sync_channel(1);
        let status = Arc::new(Status::default());
        let wake = Arc::new(eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?);
        let thread = std::thread::Builder::new()
            .name("directec-display".into())
            .spawn({
                let (wake, status) = (wake.clone(), status.clone());
                let listeners = Listeners {
                    on_pointer: Box::new(on_pointer),
                    on_copy: Arc::new(on_copy),
                };
                move || match Loop::new(config, &window, size, received, wake, status, listeners) {
                    Ok(mut display) => {
                        let _ = sender.send(Ok(()));
                        if let Err(error) = display.run() {
                            eprintln!("directec-display: {error}");
                        }
                    }
                    Err(error) => {
                        let _ = sender.send(Err(error));
                    }
                }
            })?;
        is_ready
            .recv()
            .unwrap_or_else(|_| Err(io::Error::other("the display thread crashed")))?;
        Ok(Self {
            commands: Mutex::new(commands),
            wake,
            monitor,
            fit: Mutex::new(Fit::new(monitor, size)),
            status,
            thread: Some(thread),
        })
    }

    fn send(&self, command: Command) {
        let commands = self.commands.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = commands.send(command);
        let _ = rustix::io::write(&self.wake, &1u64.to_ne_bytes());
    }

    fn set_size(&self, size: (i32, i32)) {
        *self.fit.lock().unwrap_or_else(PoisonError::into_inner) = Fit::new(self.monitor, size);
    }

    pub fn attach(&self, window: Window, size: (i32, i32)) {
        self.set_size(size);
        self.send(Command::Attach(window, size));
    }

    pub fn resize(&self, size: (i32, i32)) {
        self.set_size(size);
        self.send(Command::Resize(size));
    }

    pub fn detach(&self) {
        let (sender, is_done) = sync_channel(1);
        self.send(Command::Detach(sender));
        let _ = is_done.recv();
    }

    pub fn to_monitor(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        self.fit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .to_monitor(x, y, self.monitor)
    }

    pub fn has_windows(&self) -> bool {
        self.status.has_windows.load(Ordering::Relaxed)
    }

    pub fn has_shown(&self) -> bool {
        self.status.has_shown.load(Ordering::Relaxed)
    }

    pub fn smoothness(&self) -> Smoothness {
        let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        let now = now.tv_sec as u64 * 1_000_000_000 + now.tv_nsec as u64;
        let frames = &self.status.frames;
        let frames = frames.lock().unwrap_or_else(PoisonError::into_inner);
        frames.smoothness(now)
    }

    pub fn input(&self, event: InputEvent, time: u32) {
        self.send(Command::Input(event, time));
    }

    pub fn commit_text(&self, text: String) {
        self.send(Command::Text(text));
    }

    pub fn set_clipboard(&self, text: String) {
        self.send(Command::Clipboard(text));
    }

    pub fn limit_frame_rate(&self, rate: FrameRate) {
        self.send(Command::LimitFrameRate(rate));
    }

    pub fn finish_images(&self, finishing: Finishing) {
        self.send(Command::FinishImages(finishing));
    }

    pub fn show_menu(&self, is_shown: bool) {
        self.send(Command::ShowMenu(is_shown));
    }

    pub fn let_one_window_in(&self) {
        self.send(Command::LetOneWindowIn);
    }

    pub fn release_keys(&self, time: u32) {
        self.send(Command::ReleaseKeys(time));
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        self.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

const MAX_AWAITED: usize = 256;

struct Awaited {
    fence: OwnedFd,
    surface: SurfaceId,
    commit: u32,
    count_on_present: Option<bool>,
    latch_time: u64,
}

struct Listeners {
    on_pointer: Box<dyn Fn(PointerState) + Send>,
    on_copy: Arc<dyn Fn(String) + Send + Sync>,
}

struct Loop {
    looper: Looper,
    server: Server<SurfacePresenter>,
    commands: Receiver<Command>,
    wake: Arc<OwnedFd>,
    status: Arc<Status>,
    awaited: Vec<Awaited>,
    pointer: PointerState,
    listeners: Listeners,
    pico: Pico,
    pico_rate: FrameRate,
    stage: Stage,
    has_menu: bool,
    is_detached: bool,
    last: u64,
    shown: Series<1>,
}

impl Loop {
    fn new(
        config: Config,
        window: &Window,
        size: (i32, i32),
        commands: Receiver<Command>,
        wake: Arc<OwnedFd>,
        status: Arc<Status>,
        listeners: Listeners,
    ) -> io::Result<Self> {
        let looper = Looper::new().ok_or_else(|| io::Error::other("no looper"))?;
        let monitor = config.monitor;
        let notify = Arc::clone(&wake);
        let pico = Pico::start_with_wake(config.wishes, move || {
            let _ = rustix::io::write(&notify, &1u64.to_ne_bytes());
        });
        let presenter = SurfacePresenter::new(window, size, (monitor.width, monitor.height))?;
        let mut server = Server::new(config.socket, monitor, &config.keyboard_layout, presenter)?;
        server.set_exclusive(config.is_exclusive);
        looper.add(wake.as_ref().as_fd())?;
        looper.add(server.listening_fd())?;
        looper.add(server.clients_fd())?;
        looper.add(server.presenter().events_fd())?;
        Ok(Self {
            looper,
            server,
            commands,
            wake,
            status,
            awaited: Vec::new(),
            pointer: PointerState::default(),
            listeners,
            pico,
            pico_rate: FrameRate {
                limit: 0,
                refresh: u32::try_from(monitor.refresh).unwrap_or_default(),
            },
            stage: Stage::Loading,
            has_menu: false,
            is_detached: false,
            last: 0,
            shown: Series::new("shown", ["step"]),
        })
    }

    fn run(&mut self) -> io::Result<()> {
        loop {
            if let Some(time) = self.looper.wait()? {
                self.server.vsync(u64::try_from(time).unwrap_or_default());
            }
            let _ = rustix::io::read(&self.wake, &mut [0; 8]);
            while let Ok(command) = self.commands.try_recv() {
                if !self.execute(command)? {
                    return Ok(());
                }
            }
            self.server.dispatch()?;
            let has_windows = self.server.has_windows();
            self.status
                .has_windows
                .store(has_windows, Ordering::Relaxed);
            if has_windows {
                self.status.has_shown.store(true, Ordering::Relaxed);
            }
            self.enter(match (self.is_detached, self.has_menu, has_windows) {
                (true, _, _) => Stage::Paused,
                (_, true, _) => Stage::Menu,
                (_, _, true) => Stage::Playing,
                _ => Stage::Loading,
            });
            let active = self.stage == Stage::Playing && self.pico.portable_active();
            self.server.set_pico_pacing(active);
            let vote = display_vote(active, self.pico_rate.refresh, self.pico_rate.limit);
            self.server.presenter().pico_rate(vote);
            let pointer = self.server.pointer();
            if pointer != self.pointer {
                self.pointer = pointer;
                (self.listeners.on_pointer)(pointer);
            }
            if let Some(copied) = self.server.take_copied() {
                let on_copy = self.listeners.on_copy.clone();
                let _ = std::thread::Builder::new()
                    .name("directec-copy".into())
                    .spawn(move || read_copy(File::from(copied)).map(|text| on_copy(text)));
            }
            for (surface, time, generated) in self.server.take_submissions() {
                self.count(surface, time, generated);
            }
            self.report()?;
            if self.server.wants_vsync() {
                self.looper.request_vsync();
            }
        }
    }

    fn enter(&mut self, stage: Stage) {
        if stage != self.stage {
            self.stage = stage;
            tell!("stage", now = &format!("{stage:?}"));
            self.pico.enter(stage);
        }
    }

    fn execute(&mut self, command: Command) -> io::Result<bool> {
        match command {
            Command::Attach(window, size) => {
                self.server.presenter().attach(&window, size)?;
                self.server.set_paused(false);
                self.is_detached = false;
            }
            Command::Resize(size) => {
                self.server.presenter().resize(size);
                self.server.refresh();
            }
            Command::Detach(done) => {
                self.server.set_paused(true);
                self.server.presenter().detach();
                self.is_detached = true;
                let _ = done.send(());
            }
            Command::Input(event, time) => self.server.input(event, time),
            Command::Text(text) => self.server.commit_text(&text),
            Command::Clipboard(text) => self.server.set_clipboard(&text),
            Command::ReleaseKeys(time) => self.server.release_keys(time),
            Command::LimitFrameRate(rate) => {
                self.pico_rate.limit = rate.limit;
                if rate.refresh != 0 {
                    self.pico_rate.refresh = rate.refresh;
                }
                self.server.limit_frame_rate(rate);
            }
            Command::FinishImages(finishing) => self.server.finish_images(finishing),
            Command::ShowMenu(is_shown) => self.has_menu = is_shown,
            Command::LetOneWindowIn => self.server.let_one_window_in(),
            Command::Stop => return Ok(false),
        }
        Ok(true)
    }

    fn report(&mut self) -> io::Result<()> {
        for event in self.server.presenter().events() {
            match event {
                Event::Retired { surface, fence } => self.server.retired(surface, fence),
                Event::Presented {
                    surface,
                    commit,
                    count_on_present,
                    fence: Some(fence),
                    latch_time,
                } => {
                    if self.awaited.len() >= MAX_AWAITED {
                        self.collect_presented();
                        if self.awaited.len() >= MAX_AWAITED {
                            let stale = self.awaited.remove(0);
                            self.looper.remove(stale.fence.as_fd());
                            tell!("presentation_backlog", discarded = stale.commit);
                        }
                    }
                    self.looper.add(fence.as_fd())?;
                    self.awaited.push(Awaited {
                        fence,
                        surface,
                        commit,
                        count_on_present,
                        latch_time,
                    });
                }
                Event::Presented {
                    surface,
                    commit,
                    count_on_present,
                    fence: None,
                    latch_time,
                } => self.presented(surface, commit, latch_time, count_on_present),
            }
        }
        self.collect_presented();
        Ok(())
    }

    fn collect_presented(&mut self) {
        let mut index = 0;
        while let Some(awaited) = self.awaited.get(index) {
            let mut fds = [PollFd::new(&awaited.fence, PollFlags::IN)];
            let ready = match poll(&mut fds, Some(&Timespec::default())) {
                Ok(0) | Err(rustix::io::Errno::INTR) => {
                    index += 1;
                    continue;
                }
                Ok(_) => fds[0].revents() == PollFlags::IN,
                Err(_) => false,
            };
            let awaited = self.awaited.remove(index);
            self.looper.remove(awaited.fence.as_fd());
            if !ready {
                tell!("presentation_fence_failed", commit = awaited.commit);
                continue;
            }
            let time = signal_time(awaited.fence.as_fd()).unwrap_or(awaited.latch_time);
            self.presented(
                awaited.surface,
                awaited.commit,
                time,
                awaited.count_on_present,
            );
        }
    }

    fn presented(
        &mut self,
        surface: SurfaceId,
        commit: u32,
        time: u64,
        count_on_present: Option<bool>,
    ) {
        if let Some(game) = count_on_present {
            self.count(surface, time, !game);
        }
        self.server.presented(surface, commit, time);
    }

    fn count(&mut self, surface: SurfaceId, time: u64, generated: bool) {
        if generated {
            self.status
                .frames
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .generated(surface, time);
            return;
        }
        let step = time.saturating_sub(std::mem::replace(&mut self.last, time));
        self.shown.push([step as i64 / 1000]);
        let frames = &self.status.frames;
        let mut frames = frames.lock().unwrap_or_else(PoisonError::into_inner);
        let is_late = frames.push(surface, time);
        drop(frames);
        if is_late {
            self.pico.late();
        }
    }
}

impl Drop for Loop {
    fn drop(&mut self) {
        for awaited in self.awaited.drain(..) {
            self.looper.remove(awaited.fence.as_fd());
        }
        self.looper.remove(self.wake.as_ref().as_fd());
        self.looper.remove(self.server.listening_fd());
        self.looper.remove(self.server.clients_fd());
        self.looper.remove(self.server.presenter().events_fd());
    }
}

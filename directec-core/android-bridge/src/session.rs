// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::core::{
    check_page_file, forget_requests, monitor_size, Core, Failure, Phone, SessionRequest,
};
use crate::epic::Player;
use directec_auto_profiler::Dlss;
use directec_compositor::server::{Monitor, PointerState};
use directec_cores::pico::Wishes;
use directec_direct_debug::{redact, Capture, Severity, PHASE, RUNNING};
use directec_direct_doctor::{End, Journal, Playing};
use directec_epic_network::Epic;
use directec_flux::{tell, watch::Watch};
use directec_gamepad_hub::{Hub, SOCKET};
use directec_presenter::Window;
use directec_runtime::{Answered, LaunchPlan, PrefixError, Refusal, Target};
use directec_saves::{Place, Vault};
use directec_session::display::{Config, Display};
use directec_session::launch::{Host, Launch, LaunchError, Phase};
use directec_session::process::{is_guest, is_running, processes, stop_all, Exit, Program};
use directec_session::steam;
use directec_steam_agent::saves::{Differing, Keep};
use serde_json::{json, Value};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const GRACE: Duration = Duration::from_secs(5);
pub(crate) const LOG_EVENTS: usize = 5_000;
pub(crate) const LOG_BYTES: u64 = 16 << 20;

pub struct Panel {
    pub window: Window,
    pub size: (i32, i32),
    pub refresh: i32,
}

pub struct Session {
    pub display: Arc<Display>,
    pub pads: Hub,
    pub capture: Arc<Capture>,
    events: Mutex<Receiver<Value>>,
    is_cancelled: Arc<AtomicBool>,
    is_impatient: Arc<AtomicBool>,
    kept: Arc<Mutex<Option<Keep>>>,
    manager: LaunchPlan,
    thread: Option<JoinHandle<()>>,
    stream: Option<Stream>,
    prefix: PathBuf,
}

struct Saves {
    vault: Vault,
    place: Place,
}

struct AndroidHost {
    saves: Saves,
    epic: Option<(Player, PathBuf)>,
    display: Arc<Display>,
    capture: Arc<Capture>,
    is_cancelled: Arc<AtomicBool>,
    is_impatient: Arc<AtomicBool>,
    kept: Arc<Mutex<Option<Keep>>>,
    events: Sender<Value>,
}

impl Host for AndroidHost {
    fn start(&self, plan: &LaunchPlan) -> io::Result<Program> {
        Program::start(plan, &self.capture)
    }

    fn stop_all(&self) {
        stop_all(is_guest, GRACE);
    }

    fn has_windows(&self) -> bool {
        self.display.has_windows()
    }

    fn is_running(&self, part: &str) -> bool {
        is_running(is_guest, part)
    }

    fn is_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::Relaxed)
    }

    fn created(&self) {
        let Some(last) = self.saves.vault.list().into_iter().next() else {
            return;
        };
        if let Err(error) = self.saves.vault.restore(&self.saves.place, last.id) {
            let line = format!("err:directec:saves not restored: {error}");
            self.capture.push(line.as_bytes());
        }
    }

    fn compiled(&self, done: usize, total: usize) {
        tell!("shaders", done = done, total = total);
        let _ = (self.events).send(json!({ "type": "shaders", "done": done, "total": total }));
    }

    fn is_impatient(&self) -> bool {
        self.is_impatient.load(Ordering::Relaxed)
    }

    fn falls(&self) -> u32 {
        let findings = self.capture.findings();
        let falls = (findings.iter()).filter(|f| f.id == "crash" || f.id == "illegal-instruction");
        falls.map(|finding| finding.occurrences).sum()
    }

    fn note(&self, text: &str) {
        let line = format!("warn:directec:{text}");
        self.capture.push(line.as_bytes());
    }

    fn last_words(&self) -> Result<Vec<String>, LaunchError> {
        let Some((player, folder)) = &self.epic else {
            return Ok(Vec::new());
        };
        self.enter(Phase::Greeting);
        let words = player.words(&Epic::new(1), folder);
        words.map_err(|error| LaunchError::Store(error.name(), error.to_string()))
    }

    fn kept_saves(&self) -> Option<Keep> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.take()
    }

    fn enter(&self, phase: Phase) {
        let differing = match phase {
            Phase::Saves(differing) => differing,
            _ => Differing::default(),
        };
        let phase = match phase {
            Phase::Preparing => "preparing",
            Phase::Booting => "booting",
            Phase::Translating => "translating",
            Phase::Shaders => "shaders",
            Phase::Connecting => "connecting",
            Phase::Greeting => "greeting",
            Phase::Offline => "offline",
            Phase::Saves(_) => "saves",
            Phase::Running => RUNNING,
            Phase::Closing => "closing",
        };
        tell!("phase", now = phase);
        self.capture.push(format!("{PHASE}{phase}").as_bytes());
        let _ = self.events.send(json!({
            "type": "phase", "phase": phase, "here": differing.here, "cloud": differing.cloud,
        }));
    }
}

impl From<LaunchError> for Failure {
    fn from(error: LaunchError) -> Self {
        match error {
            LaunchError::Prefix(PrefixError::Io(error)) => error.into(),
            LaunchError::Prefix(PrefixError::Archive(error)) => error.into(),
            LaunchError::Start(error) => Self::new("start-failed", error),
            error @ LaunchError::Boot(_) => Self::new("windows-failed", error),
            LaunchError::Steam(end) => crate::steam::refused(end),
            LaunchError::Store(code, reason) => Self::new(code, reason),
        }
    }
}

fn describe(exit: Option<Exit>) -> Value {
    match exit {
        Some(Exit::Code(code)) => json!({ "code": code }),
        Some(Exit::Signal(signal)) => json!({ "signal": signal }),
        Some(Exit::Unknown) | None => Value::Null,
    }
}

struct Stream(Option<Watch>);

impl Drop for Stream {
    fn drop(&mut self) {
        self.0 = None;
        directec_flux::close();
    }
}

fn follow(folder: &Path, started: u64, request: &SessionRequest, panel: &Panel) -> Option<Stream> {
    directec_flux::open(folder, started).ok()?;
    let settings = json!(request.settings).to_string();
    tell!(
        "session",
        version = env!("CARGO_PKG_VERSION"),
        epoch_ms = started,
        game = &request.fingerprint,
        settings = &*redact(&settings),
        width = panel.size.0,
        height = panel.size.1,
        refresh_mhz = panel.refresh
    );
    Some(Stream(Some(Watch::start(|| {
        let mut watched = processes(&is_guest);
        watched.push(std::process::id() as i32);
        watched
    }))))
}

pub(crate) fn launch(
    core: &Core,
    mut request: SessionRequest,
    panel: (i32, i32),
) -> Result<(Launch, Option<Refusal>), Failure> {
    directec_runtime::play_safe_if_asked(&mut request.settings, &request.target);
    let mut stack = core.stack(&request)?;
    let dlss = core.replace_dlss(&request, &mut stack)?;
    let refusal = dlss.as_ref().err().copied();
    let launch = Launch {
        stack,
        dlss: dlss.ok().flatten(),
        player: None,
        prefix: core.prefix(&request)?,
        games: request.games,
        layout: core.layout().clone(),
        settings: request.settings,
        fingerprint: request.fingerprint,
        target: request.target,
        build: request.build,
        panel,
    };
    Ok((launch, refusal))
}

impl Session {
    pub fn start(
        core: &Core,
        mut request: SessionRequest,
        panel: Panel,
        phone: Phone,
    ) -> Result<Self, Failure> {
        phone.complete(&mut request.settings);
        check_page_file(&mut request.settings);
        let layout = core.layout().clone();
        layout.prepare()?;
        forget_requests(&layout, Duration::ZERO);
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_millis() as u64);
        let stream = phone
            .is_developer
            .then(|| follow(&layout.logs().join("flux"), started, &request, &panel))
            .flatten();
        let saves = Saves {
            vault: core.vault(&request.prefix)?,
            place: Place {
                prefix: core.prefix(&request)?,
                game: match &request.target {
                    Target::Program { folder, .. } => Some(folder.clone()),
                    _ => None,
                },
            },
        };
        let player = request.player.take().and_then(|player| {
            Some(steam::Player {
                id: player.id()?,
                account: player.account,
                token: player.token,
            })
        });
        let folder = match &request.target {
            Target::Program { folder, .. } => folder.clone(),
            _ => PathBuf::new(),
        };
        let epic = request.epic.take().map(|player| (player, folder));
        let (mut launch, refusal) = launch(core, request, panel.size)?;
        let prefix = launch.prefix.clone();
        launch.player = player;
        let (width, height) = monitor_size(&launch.settings, panel.size);
        let is_one_game = match &launch.target {
            Target::Program { .. } => true,
            Target::Steam {
                big_picture,
                app_id,
                ..
            } => !big_picture && app_id.is_some(),
            _ => false,
        };
        let config = Config {
            socket: layout.run().join("wayland-0"),
            monitor: Monitor {
                width,
                height,
                refresh: panel.refresh,
            },
            keyboard_layout: phone.keyboard,
            wishes: Wishes {
                power: directec_runtime::power(launch.settings.power_mode),
                is_turbo: launch.settings.gpu_turbo,
            },
            is_exclusive: launch.settings.exclusive_screen && is_one_game,
        };
        let (sender, events) = channel();
        let rumbles = sender.clone();
        let pads = Hub::new(&layout.run().join(SOCKET), move |rumble| {
            let _ = rumbles.send(json!({
                "type": "rumble",
                "slot": rumble.slot,
                "low": rumble.low,
                "high": rumble.high,
                "milliseconds": rumble.milliseconds,
            }));
        })?;
        let pointers = sender.clone();
        let copies = sender.clone();
        let on_pointer = move |pointer: PointerState| {
            let _ = pointers.send(json!({
                "type": "pointer",
                "is_locked": pointer.is_locked,
                "cursor": pointer.cursor,
            }));
        };
        let on_copy = move |text| {
            let _ = copies.send(json!({ "type": "copied", "text": text }));
        };
        let display = Display::start(config, panel.window, panel.size, on_pointer, on_copy)?;
        let display = Arc::new(display);
        let playing = Playing::start(&layout.logs())?;
        let mut journal = Journal {
            game: launch.fingerprint.clone(),
            settings: serde_json::from_value(json!(launch.settings)).unwrap_or_default(),
            started,
            end: None,
        };
        journal.write(&layout.logs())?;
        let log = File::create(layout.logs().join("session.log"))?;
        let capture = Arc::new(Capture::new(LOG_EVENTS).with_log(log, LOG_BYTES));
        let is_cancelled = Arc::new(AtomicBool::new(false));
        let is_impatient = Arc::new(AtomicBool::new(false));
        let kept = Arc::new(Mutex::new(None));
        let host = AndroidHost {
            saves,
            epic,
            display: display.clone(),
            capture: capture.clone(),
            is_cancelled: is_cancelled.clone(),
            is_impatient: is_impatient.clone(),
            kept: kept.clone(),
            events: sender,
        };
        if let Some(refusal) = refusal {
            host.note(&refusal.to_string());
        }
        let manager = launch.plan(&Target::TaskManager);
        let logs = layout.logs();
        let thread = std::thread::Builder::new()
            .name("directec-session".into())
            .spawn(move || {
                let start = Instant::now();
                let mut end = End::default();
                let event = match launch.run(&host) {
                    Ok(exit) => {
                        match exit {
                            Some(Exit::Code(code)) => end.code = Some(code),
                            Some(Exit::Signal(signal)) => end.signal = Some(signal),
                            Some(Exit::Unknown) | None => {}
                        }
                        json!({ "type": "ended", "exit": describe(exit) })
                    }
                    Err(error) => {
                        let failure = Failure::from(error);
                        end.error = Some(failure.detail.clone());
                        json!({ "type": "failed", "error": failure })
                    }
                };
                end.seconds = start.elapsed().as_secs();
                end.has_shown = Some(host.display.has_shown());
                end.is_closed = host.is_cancelled();
                journal.end = Some(end);
                if let Err(error) = journal.write(&logs) {
                    host.note(&format!("the doctor will not know how it ended: {error}"));
                }
                drop(playing);
                tell!("end", how = &event.to_string());
                let _ = host.events.send(event);
            })?;
        Ok(Self {
            display,
            pads,
            capture,
            events: Mutex::new(events),
            is_cancelled,
            is_impatient,
            kept,
            manager,
            thread: Some(thread),
            stream,
            prefix,
        })
    }

    pub fn next_event(&self, timeout: Duration) -> Option<Value> {
        let events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        events.recv_timeout(timeout).ok()
    }

    pub fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::Relaxed);
    }

    pub fn skip_shaders(&self) {
        self.is_impatient.store(true, Ordering::Relaxed);
    }

    pub fn keep_saves(&self, keep: Keep) {
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(keep);
    }

    pub fn open_task_manager(&self) -> io::Result<()> {
        self.display.let_one_window_in();
        Program::start(&self.manager, &self.capture).map(drop)
    }

    pub fn log(&self, after: u64, limit: usize) -> Value {
        let mut findings = self.capture.findings();
        if self.is_cancelled.load(Ordering::Relaxed) {
            for finding in &mut findings {
                if finding.id == "crash" && finding.program.is_none() {
                    finding.severity = finding.severity.min(Severity::Degraded);
                }
            }
        }
        json!({
            "events": self.capture.events_after(after, limit),
            "findings": findings,
            "totals": self.capture.totals(),
        })
    }
}

impl Session {
    pub fn choose_upscaler(&self, dlss: Dlss) {
        let _ = directec_runtime::choose(&self.prefix, dlss);
    }

    pub fn upscaler(&self) -> Option<Answered> {
        directec_runtime::answered(&self.prefix)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.cancel();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.stream = None;
    }
}

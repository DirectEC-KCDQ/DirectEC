// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::core::{Core, Failure, Phone, SessionRequest};
use crate::session::{launch, LOG_BYTES, LOG_EVENTS};
use directec_direct_debug::Capture;
use directec_runtime::LaunchPlan;
use directec_session::launch::{Host, Phase};
use directec_session::process::{is_guest, is_running, stop_all, Program};
use serde_json::{json, Value};
use std::fs::File;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const GRACE: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Default)]
struct Progress {
    is_code: bool,
    done: usize,
    total: usize,
}

#[derive(Default)]
struct State {
    current: Option<Arc<AtomicBool>>,
    progress: Progress,
}

static STATE: Mutex<State> = Mutex::new(State {
    current: None,
    progress: Progress {
        is_code: false,
        done: 0,
        total: 0,
    },
});
static IS_OVER: Condvar = Condvar::new();

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Turn;

impl Drop for Turn {
    fn drop(&mut self) {
        state().current = None;
        IS_OVER.notify_all();
    }
}

struct Worker {
    capture: Arc<Capture>,
    is_cancelled: Arc<AtomicBool>,
}

impl Host for Worker {
    fn start(&self, plan: &LaunchPlan) -> io::Result<Program> {
        Program::start(plan, &self.capture)
    }

    fn stop_all(&self) {
        stop_all(is_guest, GRACE);
    }

    fn has_windows(&self) -> bool {
        false
    }

    fn is_running(&self, part: &str) -> bool {
        is_running(is_guest, part)
    }

    fn is_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::Relaxed)
    }

    fn enter(&self, phase: Phase) {
        state().progress = Progress {
            is_code: phase == Phase::Translating,
            ..Progress::default()
        };
    }

    fn compiled(&self, done: usize, total: usize) {
        let mut state = state();
        (state.progress.done, state.progress.total) = (done, total);
    }

    fn note(&self, text: &str) {
        self.capture
            .push(format!("warn:directec:{text}").as_bytes());
    }
}

pub fn run(core: &Core, mut request: SessionRequest, phone: &Phone) -> Result<bool, Failure> {
    phone.complete(&mut request.settings);
    let layout = core.layout().clone();
    layout.prepare()?;
    let (launch, _) = launch(core, request, (0, 0))?;
    let log = File::create(layout.logs().join("preparation.log"))?;
    let is_cancelled = Arc::new(AtomicBool::new(false));
    {
        let mut state = state();
        if state.current.is_some() {
            return Err(Failure::new("already-running", "a game is being prepared"));
        }
        state.current = Some(is_cancelled.clone());
        state.progress = Progress::default();
    }
    let worker = Worker {
        capture: Arc::new(Capture::new(LOG_EVENTS).with_log(log, LOG_BYTES)),
        is_cancelled: is_cancelled.clone(),
    };
    let turn = Turn;
    launch.prepare_ahead(&worker);
    drop(turn);
    Ok(!is_cancelled.load(Ordering::Relaxed))
}

pub fn stop() {
    let mut state = state();
    while let Some(is_cancelled) = &state.current {
        is_cancelled.store(true, Ordering::Relaxed);
        state = IS_OVER.wait(state).unwrap_or_else(PoisonError::into_inner);
    }
}

pub fn progress() -> Value {
    let Progress {
        is_code,
        done,
        total,
    } = state().progress;
    json!({ "is_code": is_code, "done": done, "total": total })
}

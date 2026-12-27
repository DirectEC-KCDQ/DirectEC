// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::kgsl::Adreno;
use crate::{thermal, Power};
use directec_flux::tell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const RENEWAL: Duration = Duration::from_millis(50);
const EFFORT: Duration = Duration::from_secs(2);
const HEAT_CHECK: Duration = Duration::from_secs(2);
const TOO_HOT: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Loading,
    Playing,
    Menu,
    Paused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wishes {
    pub power: Power,
    pub is_turbo: bool,
}

pub trait Gpu {
    fn hold(&mut self) -> bool;
    fn release(&mut self);
    fn portable(&self) -> bool {
        false
    }
}

enum News {
    Stage(Stage),
    Late,
}

#[derive(Default)]
struct Pending {
    stage: Option<Stage>,
    late: Option<Instant>,
}

impl Pending {
    fn update(&mut self, message: News, now: Instant) {
        match message {
            News::Stage(stage) => {
                self.stage = Some(stage);
                self.late = None;
            }
            News::Late => self.late = Some(now),
        }
    }
}

struct Portable<F: Fn()> {
    active: Arc<AtomicBool>,
    wake: F,
}

impl<F: Fn()> Portable<F> {
    fn publish(&self, value: bool) {
        if self.active.swap(value, Ordering::AcqRel) != value {
            (self.wake)();
        }
    }
}

impl<F: Fn()> Gpu for Portable<F> {
    fn hold(&mut self) -> bool {
        self.publish(true);
        true
    }
    fn release(&mut self) {
        self.publish(false);
    }
    fn portable(&self) -> bool {
        true
    }
}

impl<F: Fn()> Drop for Portable<F> {
    fn drop(&mut self) {
        self.publish(false);
    }
}

pub fn display_vote(active: bool, refresh: u32, limit: u32) -> u32 {
    if !active || !(1_000..=1_000_000).contains(&refresh) {
        return 0;
    }
    if limit == 0 {
        refresh
    } else {
        refresh.min(limit.saturating_mul(1000))
    }
}

#[derive(Default)]
pub struct RenderAhead {
    enabled: bool,
    busy: u8,
}

impl RenderAhead {
    pub fn enable(&mut self, value: bool) {
        if self.enabled != value {
            self.enabled = value;
            self.busy = 0;
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn reset(&mut self) {
        self.busy = 0;
    }

    pub fn budget(&mut self, pending: bool, period_ns: i64) -> i64 {
        if !self.enabled || !pending || period_ns <= 0 {
            self.reset();
            return 0;
        }
        self.busy = self.busy.saturating_add(1);
        if self.busy < 3 {
            0
        } else {
            (period_ns / 16).min(1_000_000)
        }
    }
}

pub struct Pico {
    portable: Option<Arc<AtomicBool>>,
    news: Option<SyncSender<()>>,
    pending: Arc<Mutex<Pending>>,
    thread: Option<JoinHandle<()>>,
}

impl Pico {
    pub fn start(wishes: Wishes) -> Self {
        Self::start_with_wake(wishes, || {})
    }

    pub fn start_with_wake(wishes: Wishes, wake: impl Fn() + Send + 'static) -> Self {
        if let Some(gpu) = Adreno::find() {
            return Self::with(gpu, thermal::status, wishes);
        }
        let active = Arc::new(AtomicBool::new(false));
        let gpu = Portable {
            active: Arc::clone(&active),
            wake,
        };
        let mut pico = Self::with(gpu, thermal::status, wishes);
        if pico.thread.is_some() {
            pico.portable = Some(active);
            tell!("gpu", backend = "android_pacing");
        } else {
            tell!("gpu", reason = "pico_thread_unavailable");
        }
        pico
    }

    pub fn portable_active(&self) -> bool {
        self.portable
            .as_ref()
            .is_some_and(|active| active.load(Ordering::Acquire))
    }

    fn with(
        gpu: impl Gpu + Send + 'static,
        heat: impl Fn() -> i32 + Send + 'static,
        wishes: Wishes,
    ) -> Self {
        let (news, received) = sync_channel(1);
        let pending = Arc::new(Mutex::new(Pending::default()));
        let latest = Arc::clone(&pending);
        let thread = std::thread::Builder::new()
            .name("directec-pico".into())
            .spawn(move || run(gpu, &heat, wishes, &received, &latest))
            .ok();
        Self {
            portable: None,
            news: thread.is_some().then_some(news),
            pending,
            thread,
        }
    }

    pub fn enter(&self, stage: Stage) {
        self.tell(News::Stage(stage));
    }

    pub fn late(&self) {
        self.tell(News::Late);
    }

    fn tell(&self, news: News) {
        if let Some(sender) = &self.news {
            let mut latest = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            latest.update(news, Instant::now());
            let _ = sender.try_send(());
        }
    }
}

impl Drop for Pico {
    fn drop(&mut self) {
        self.news = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Decision {
    wishes: Wishes,
    stage: Stage,
    late: Option<Instant>,
}

impl Decision {
    fn is_worth_it(&self, now: Instant) -> bool {
        let is_seen = matches!(self.stage, Stage::Loading | Stage::Playing);
        let is_late = (self.late).is_some_and(|late| now.duration_since(late) < EFFORT);
        is_seen
            && (self.wishes.is_turbo
                || match self.wishes.power {
                    Power::Battery => false,
                    Power::Balanced => is_late,
                    Power::Performance => true,
                })
    }
}

fn run(
    mut gpu: impl Gpu,
    heat: &dyn Fn() -> i32,
    wishes: Wishes,
    news: &Receiver<()>,
    pending: &Mutex<Pending>,
) {
    let mut decision = Decision {
        wishes,
        stage: Stage::Loading,
        late: None,
    };
    let portable = gpu.portable();
    let mut warmth: Option<(Instant, i32)> = None;
    let mut is_held = false;
    loop {
        let now = Instant::now();
        let mut wait = None;
        let mut is_wanted = decision.is_worth_it(now);
        if is_wanted {
            let known = warmth.filter(|(read, _)| now.duration_since(*read) < HEAT_CHECK);
            let (sampled, status) = *warmth.insert(known.unwrap_or_else(|| (now, heat())));
            is_wanted = status < TOO_HOT;
            wait = Some(if portable {
                let check = HEAT_CHECK.saturating_sub(now.duration_since(sampled));
                if !wishes.is_turbo && wishes.power == Power::Balanced {
                    decision.late.map_or(check, |late| {
                        check.min(EFFORT.saturating_sub(now.duration_since(late)))
                    })
                } else {
                    check
                }
            } else if is_wanted {
                RENEWAL
            } else {
                HEAT_CHECK
            });
        }
        if is_wanted {
            if !gpu.hold() {
                if is_held {
                    gpu.release();
                }
                tell!("gpu", held = false, refused = true);
                return;
            }
        } else if is_held {
            gpu.release();
        }
        if is_held != is_wanted {
            tell!(
                "gpu",
                held = is_wanted && !portable,
                pacing = is_wanted && portable,
                heat = warmth.map_or(-1, |(_, status)| status)
            );
        }
        is_held = is_wanted;
        let received = match wait {
            Some(wait) => news.recv_timeout(wait),
            None => news.recv().map_err(RecvTimeoutError::from),
        };
        match received {
            Ok(()) => {
                let latest =
                    std::mem::take(&mut *pending.lock().unwrap_or_else(PoisonError::into_inner));
                if let Some(stage) = latest.stage {
                    decision.stage = stage;
                    decision.late = None;
                }
                if latest.late.is_some()
                    && matches!(decision.stage, Stage::Playing | Stage::Loading)
                {
                    decision.late = latest.late;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    if is_held {
        gpu.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicI32;
    use std::sync::{Arc, Mutex};

    fn decision(power: Power, is_turbo: bool, stage: Stage) -> Decision {
        Decision {
            wishes: Wishes { power, is_turbo },
            stage,
            late: None,
        }
    }

    #[test]
    fn the_highest_frequency_is_for_images_that_need_it() {
        let now = Instant::now();
        let is_held = |power, is_turbo, stage| decision(power, is_turbo, stage).is_worth_it(now);
        assert!(is_held(Power::Performance, false, Stage::Playing));
        assert!(is_held(Power::Performance, false, Stage::Loading));
        assert!(!is_held(Power::Performance, true, Stage::Menu));
        assert!(!is_held(Power::Performance, true, Stage::Paused));
        assert!(!is_held(Power::Balanced, false, Stage::Playing));
        assert!(!is_held(Power::Battery, false, Stage::Playing));
        assert!(is_held(Power::Battery, true, Stage::Playing));
    }

    #[test]
    fn a_late_image_counts_for_a_while() {
        let now = Instant::now();
        let mut late = decision(Power::Balanced, false, Stage::Playing);
        late.late = Some(now);
        assert!(late.is_worth_it(now + EFFORT / 2));
        assert!(!late.is_worth_it(now + EFFORT));
        late.wishes.power = Power::Battery;
        assert!(!late.is_worth_it(now));
    }

    #[derive(Clone, Default)]
    struct Fake {
        log: Arc<Mutex<Vec<&'static str>>>,
        refuses: bool,
    }

    impl Fake {
        fn note(&self, text: &'static str) {
            let mut log = self.log.lock().unwrap();
            if log.last() != Some(&text) {
                log.push(text);
            }
        }

        fn log(&self) -> Vec<&'static str> {
            self.log.lock().unwrap().clone()
        }

        fn wait_for(&self, expected: &[&str]) {
            let limit = Instant::now() + Duration::from_secs(10);
            while self.log() != expected {
                assert!(
                    Instant::now() < limit,
                    "{:?} instead of {expected:?}",
                    self.log()
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    impl Gpu for Fake {
        fn hold(&mut self) -> bool {
            self.note("hold");
            !self.refuses
        }
        fn release(&mut self) {
            self.note("release");
        }
    }

    const FAST: Wishes = Wishes {
        power: Power::Performance,
        is_turbo: false,
    };

    #[test]
    fn the_side_bar_and_the_end_let_the_processor_rest() {
        let gpu = Fake::default();
        let pico = Pico::with(gpu.clone(), || 0, FAST);
        gpu.wait_for(&["hold"]);
        pico.enter(Stage::Menu);
        gpu.wait_for(&["hold", "release"]);
        pico.enter(Stage::Playing);
        gpu.wait_for(&["hold", "release", "hold"]);
        drop(pico);
        assert_eq!(gpu.log(), ["hold", "release", "hold", "release"]);
    }

    #[test]
    fn a_hot_phone_is_left_alone_until_it_cools() {
        let (gpu, heat) = (Fake::default(), Arc::new(AtomicI32::new(TOO_HOT)));
        let read = heat.clone();
        let pico = Pico::with(gpu.clone(), move || read.load(Ordering::Relaxed), FAST);
        std::thread::sleep(RENEWAL * 2);
        assert!(gpu.log().is_empty());
        heat.store(0, Ordering::Relaxed);
        gpu.wait_for(&["hold"]);
        drop(pico);
    }

    #[test]
    fn a_refusal_is_final() {
        let gpu = Fake {
            refuses: true,
            ..Default::default()
        };
        let pico = Pico::with(gpu.clone(), || 0, FAST);
        gpu.wait_for(&["hold"]);
        pico.late();
        pico.enter(Stage::Playing);
        drop(pico);
        assert_eq!(gpu.log(), ["hold"]);
    }

    #[test]
    fn only_the_last_real_delay_survives_and_menu_cancels_it() {
        let now = Instant::now();
        let mut latest = Pending::default();
        for n in 0..1000 {
            latest.update(News::Late, now + Duration::from_millis(n));
        }
        assert_eq!(latest.late, Some(now + Duration::from_millis(999)));
        latest.update(News::Stage(Stage::Menu), now + EFFORT);
        assert!(latest.late.is_none());
        assert_eq!(latest.stage, Some(Stage::Menu));
    }

    #[test]
    fn portable_wakes_once_per_transition_and_clears_on_drop() {
        let active = Arc::new(AtomicBool::new(false));
        let wakes = AtomicI32::new(0);
        let mut gpu = Portable {
            active: active.clone(),
            wake: || {
                wakes.fetch_add(1, Ordering::Relaxed);
            },
        };
        assert!(gpu.portable() && gpu.hold() && gpu.hold());
        assert!(active.load(Ordering::Acquire));
        gpu.release();
        gpu.release();
        assert!(!active.load(Ordering::Acquire));
        assert!(gpu.hold());
        drop(gpu);
        assert!(!active.load(Ordering::Acquire));
        assert_eq!(wakes.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn portable_worker_retracts_the_vote_on_pause_and_exit() {
        let active = Arc::new(AtomicBool::new(false));
        let state = active.clone();
        let (send, receive) = std::sync::mpsc::channel();
        let gpu = Portable {
            active,
            wake: move || {
                let _ = send.send(state.load(Ordering::Acquire));
            },
        };
        let pico = Pico::with(gpu, || 0, FAST);
        let next = || receive.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(next());
        pico.enter(Stage::Paused);
        assert!(!next());
        pico.enter(Stage::Playing);
        assert!(next());
        drop(pico);
        assert!(!next());
    }

    #[test]
    fn portable_does_not_vote_when_already_hot() {
        let active = Arc::new(AtomicBool::new(false));
        let signal = active.clone();
        let (send, receive) = std::sync::mpsc::channel();
        let transitions = Arc::new(AtomicI32::new(0));
        let count = transitions.clone();
        let gpu = Portable {
            active,
            wake: move || {
                count.fetch_add(1, Ordering::Relaxed);
            },
        };
        let pico = Pico::with(
            gpu,
            move || {
                let _ = send.send(());
                TOO_HOT
            },
            FAST,
        );
        receive.recv_timeout(Duration::from_secs(5)).unwrap();
        drop(pico);
        assert!(!signal.load(Ordering::Acquire));
        assert_eq!(transitions.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn display_votes_respect_caps_and_fractional_refresh() {
        assert_eq!(display_vote(true, 59_940, 60), 59_940);
        assert_eq!(display_vote(true, 120_000, 45), 45_000);
        assert_eq!(display_vote(true, 144_000, 0), 144_000);
        assert_eq!(display_vote(false, 120_000, 0), 0);
        assert_eq!(display_vote(true, 0, 60), 0);
        assert_eq!(display_vote(true, 120_000, u32::MAX), 120_000);
    }

    #[test]
    fn a_sustained_gpu_queue_has_a_bounded_wait() {
        let mut queue = RenderAhead::default();
        for _ in 0..5 {
            assert_eq!(queue.budget(true, 16_000_000), 0);
        }
        queue.enable(true);
        for expected in [0, 0, 500_000, 500_000] {
            assert_eq!(queue.budget(true, 8_000_000), expected);
        }
        assert_eq!(queue.budget(true, 33_333_333), 1_000_000);
        assert_eq!(queue.budget(false, 8_000_000), 0);
        assert_eq!(queue.budget(true, 8_000_000), 0);
        queue.enable(false);
        queue.enable(true);
        assert_eq!(queue.budget(true, 8_000_000), 0);
    }
}

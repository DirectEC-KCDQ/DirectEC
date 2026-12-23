// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The Pico Engine: keeps the graphics processor from slowing down between two images.
//!
//! Its driver lowers the frequency as soon as it waits, and takes several images to raise it
//! again. The game stutters each time the scene gets heavier.

use crate::kgsl::Adreno;
use crate::{thermal, Power};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The kernel forgets the wish after some eighty milliseconds.
const RENEWAL: Duration = Duration::from_millis(50);
/// How long a late image counts.
const EFFORT: Duration = Duration::from_secs(2);
const HEAT_CHECK: Duration = Duration::from_secs(2);
/// `ATHERMAL_STATUS_SEVERE`: the phone slows down by itself, more heat would slow it further.
const TOO_HOT: i32 = 3;

/// What the player sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Nothing of the game yet.
    Loading,
    Playing,
    /// The side bar is over the game.
    Menu,
    /// Another application is.
    Paused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wishes {
    pub power: Power,
    /// The player wants the highest frequency all the time.
    pub is_turbo: bool,
}

/// A graphics processor whose frequency can be held.
pub trait Gpu {
    /// Asks for the highest one, again every [`RENEWAL`]. `false` when it is refused.
    fn hold(&mut self) -> bool;
    fn release(&mut self);
}

enum News {
    Stage(Stage),
    Late,
}

pub struct Pico {
    news: Option<Sender<News>>,
    thread: Option<JoinHandle<()>>,
}

impl Pico {
    /// Does nothing on a phone whose graphics processor cannot be asked.
    pub fn start(wishes: Wishes) -> Self {
        match Adreno::find() {
            Some(gpu) => Self::with(gpu, thermal::status, wishes),
            None => Self {
                news: None,
                thread: None,
            },
        }
    }

    fn with(
        gpu: impl Gpu + Send + 'static,
        heat: impl Fn() -> i32 + Send + 'static,
        wishes: Wishes,
    ) -> Self {
        let (news, received) = channel();
        let thread = std::thread::Builder::new()
            .name("directec-pico".into())
            .spawn(move || run(gpu, &heat, wishes, &received))
            .ok();
        Self {
            news: thread.is_some().then_some(news),
            thread,
        }
    }

    pub fn enter(&self, stage: Stage) {
        self.tell(News::Stage(stage));
    }

    /// An image came later than those before it.
    pub fn late(&self) {
        self.tell(News::Late);
    }

    fn tell(&self, news: News) {
        if let Some(sender) = &self.news {
            // Fails once the phone has refused.
            let _ = sender.send(news);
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
    /// Whether the highest frequency is worth its heat now, on a phone that is not hot.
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

fn run(mut gpu: impl Gpu, heat: &dyn Fn() -> i32, wishes: Wishes, news: &Receiver<News>) {
    let mut decision = Decision {
        wishes,
        stage: Stage::Loading,
        late: None,
    };
    let mut warmth: Option<(Instant, i32)> = None;
    let mut is_held = false;
    loop {
        let now = Instant::now();
        let mut wait = None;
        let mut is_wanted = decision.is_worth_it(now);
        if is_wanted {
            let known = warmth.filter(|(read, _)| now.duration_since(*read) < HEAT_CHECK);
            let (_, status) = *warmth.insert(known.unwrap_or_else(|| (now, heat())));
            is_wanted = status < TOO_HOT;
            wait = Some(if is_wanted { RENEWAL } else { HEAT_CHECK });
        }
        if is_wanted {
            if !gpu.hold() {
                return;
            }
        } else if is_held {
            gpu.release();
        }
        is_held = is_wanted;
        let received = match wait {
            Some(wait) => news.recv_timeout(wait),
            None => news.recv().map_err(RecvTimeoutError::from),
        };
        match received {
            Ok(News::Stage(stage)) => decision.stage = stage,
            Ok(News::Late) => decision.late = Some(Instant::now()),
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
    use std::sync::atomic::{AtomicI32, Ordering};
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
        // What the player asked for by name comes first.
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
}

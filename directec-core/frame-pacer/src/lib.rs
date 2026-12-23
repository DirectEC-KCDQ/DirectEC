// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Frame pacing for DirectEC.
//!
//! The pacer answers one question: *at which vsync should this frame be latched?*
//! It never touches a clock, a thread or a graphics API. The caller feeds it
//! timestamps in `CLOCK_MONOTONIC` nanoseconds, which makes every behaviour
//! reproducible on a simulated timeline (see the tests at the bottom).
//!
//! Three rules drive the design:
//! 1. a frame is shown for a whole number of refresh periods (no judder);
//! 2. at most `max_queued` frames wait in the compositor (no buffer stuffing);
//! 3. the divisor only changes after sustained evidence, so a single shader
//!    compilation spike does not halve the frame rate.

#![forbid(unsafe_code)]

mod rates;

pub use rates::divisor_for;

/// Nanoseconds on `CLOCK_MONOTONIC`.
pub type Nanos = i64;

const NANOS_PER_SEC: f64 = 1e9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PacerConfig {
    /// Display refresh period.
    pub refresh_period: Nanos,
    /// Frame rate ceiling chosen by the player. `None` means "as fast as the panel".
    pub target_fps: Option<f64>,
    /// Upper bound of frames submitted but not yet shown.
    pub max_queued: u32,
    /// Let the pacer drop to a lower whole divisor when the game cannot keep up.
    pub adaptive: bool,
}

impl Default for PacerConfig {
    fn default() -> Self {
        Self {
            refresh_period: 16_666_667,
            target_fps: None,
            max_queued: 2,
            adaptive: true,
        }
    }
}

/// What the compositor must do with a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentPlan {
    /// Monotonic identifier, echoed back to [`Pacer::on_presented`].
    pub frame_id: u64,
    /// Vsync at which the frame should become visible.
    pub present_at: Nanos,
    /// Value for `ASurfaceTransaction_setDesiredPresentTime`: half a period
    /// before the vsync, so that rounding never pushes the frame one period late.
    pub desired_present_time: Nanos,
    /// Refresh periods the frame stays on screen.
    pub divisor: u32,
}

/// An image to display between two frames of the game, or the last of these.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Between {
    pub plan: PresentPlan,
    /// What it shows: 0 is the previous frame, 1 the new one.
    pub time: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PacerStats {
    pub presented: u64,
    /// Frames shown later than planned by more than half a period.
    pub late: u64,
    /// Frames replaced before being shown.
    pub dropped: u64,
    /// Times the timeline was restarted after a stall.
    pub resyncs: u64,
    /// Smoothed interval between two frames becoming ready.
    pub mean_interval: f64,
    /// Smoothed absolute deviation of that interval.
    pub jitter: f64,
}

/// Exponential moving average of a value and of its absolute deviation.
#[derive(Debug, Clone, Copy, Default)]
struct Ewma {
    mean: f64,
    deviation: f64,
    samples: u32,
}

impl Ewma {
    const ALPHA: f64 = 0.10;

    fn push(&mut self, value: f64) {
        if self.samples == 0 {
            self.mean = value;
        } else {
            let error = value - self.mean;
            self.mean += Self::ALPHA * error;
            self.deviation += Self::ALPHA * (error.abs() - self.deviation);
        }
        self.samples = self.samples.saturating_add(1);
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, Copy)]
struct Pending {
    frame_id: u64,
    present_at: Nanos,
}

pub struct Pacer {
    config: PacerConfig,
    /// A vsync timestamp the grid is anchored to.
    vsync_anchor: Nanos,
    /// Smoothed measured period; starts at the nominal one.
    period: f64,
    divisor: u32,
    next_frame_id: u64,
    last_ready: Option<Nanos>,
    last_present_at: Option<Nanos>,
    pending: Vec<Pending>,
    interval: Ewma,
    /// The part of the interval that the game did not spend waiting for the screen.
    work: Ewma,
    /// When the game last stopped waiting.
    resumed_at: Option<Nanos>,
    slow_votes: u32,
    fast_votes: u32,
    /// Votes wanted before a higher rate is tried.
    patience: u32,
    /// Refresh periods since a higher rate is tried, until it proves right.
    trial: Option<u32>,
    stats: PacerStats,
}

impl Pacer {
    /// Consecutive slow frames required before lowering the rate.
    const SLOW_VOTES: u32 = 12;
    /// Consecutive refresh periods with fast frames required before raising it again.
    /// Larger than `SLOW_VOTES` on purpose: the asymmetry prevents oscillation.
    const FAST_VOTES: u32 = 90;
    /// For a game that failed to keep the higher rate many times.
    const MAX_PATIENCE: u32 = 64 * Self::FAST_VOTES;
    /// A gap longer than this many planned intervals is a stall, not a slow frame.
    const STALL_INTERVALS: f64 = 6.0;
    /// Largest divisor; below that a game is not playable anyway.
    const MAX_DIVISOR: u32 = 8;

    pub fn new(config: PacerConfig) -> Self {
        let period = config.refresh_period.max(1) as f64;
        let mut pacer = Self {
            config,
            vsync_anchor: 0,
            period,
            divisor: 1,
            next_frame_id: 1,
            last_ready: None,
            last_present_at: None,
            pending: Vec::with_capacity(8),
            interval: Ewma::default(),
            work: Ewma::default(),
            resumed_at: None,
            slow_votes: 0,
            fast_votes: 0,
            patience: Self::FAST_VOTES,
            trial: None,
            stats: PacerStats::default(),
        };
        pacer.divisor = pacer.base_divisor();
        pacer
    }

    pub fn config(&self) -> &PacerConfig {
        &self.config
    }

    pub fn divisor(&self) -> u32 {
        self.divisor
    }

    pub fn stats(&self) -> PacerStats {
        PacerStats {
            mean_interval: self.interval.mean,
            jitter: self.interval.deviation,
            ..self.stats
        }
    }

    /// Frames accepted by the compositor and not shown yet.
    pub fn queued(&self) -> usize {
        self.pending.len()
    }

    /// True when the producer has to wait before rendering another frame.
    pub fn must_throttle(&self) -> bool {
        self.pending.len() >= self.config.max_queued.max(1) as usize
    }

    /// With a ceiling, when a game that just handed a frame over may go on.
    ///
    /// Known without any answer of the compositor, which does not show the
    /// frames of a hidden game: it is never more than a few frames away.
    pub fn resume_at(&self) -> Option<Nanos> {
        self.config.target_fps?;
        let step = self.period * f64::from(self.divisor);
        let ahead = step * f64::from(self.config.max_queued.max(1) - 1);
        Some(self.last_present_at? - ahead as Nanos)
    }

    /// Reports that the game goes on, after it waited for the screen.
    pub fn on_resume(&mut self, time: Nanos) {
        self.resumed_at = Some(time);
    }

    /// Reports a vsync observed by the choreographer.
    pub fn on_vsync(&mut self, vsync: Nanos) {
        if self.vsync_anchor != 0 {
            let elapsed = (vsync - self.vsync_anchor) as f64;
            let periods = (elapsed / self.period).round();
            // Ignore callbacks after a long pause: they carry no period information.
            if (1.0..=8.0).contains(&periods) {
                let measured = elapsed / periods;
                let nominal = self.config.refresh_period as f64;
                if (measured - nominal).abs() < nominal * 0.05 {
                    self.period += 0.05 * (measured - self.period);
                }
            }
        }
        self.vsync_anchor = vsync;
    }

    /// The panel switched to another mode, or the player changed the ceiling.
    pub fn reconfigure(&mut self, config: PacerConfig) {
        if config == self.config {
            return;
        }
        self.config = config;
        self.period = config.refresh_period.max(1) as f64;
        self.restart();
    }

    /// What slowed the game may be gone: starts again from the rate that is wanted.
    pub fn restart(&mut self) {
        self.divisor = self.base_divisor();
        self.patience = Self::FAST_VOTES;
        self.trial = None;
        self.reset_votes();
        self.reset_measures();
        self.last_present_at = None;
    }

    /// The swapchain was recreated or the surface was lost.
    pub fn on_surface_lost(&mut self) {
        self.stats.dropped += self.pending.len() as u64;
        self.pending.clear();
        self.last_present_at = None;
        self.last_ready = None;
        self.reset_measures();
        self.reset_votes();
    }

    /// Plans a frame that finished rendering at `ready`.
    pub fn plan(&mut self, ready: Nanos) -> PresentPlan {
        self.observe(ready);
        let present_at = self.place(ready);
        self.register(present_at)
    }

    /// Plans a frame that finished rendering at `ready`, after images generated between
    /// the previous one and it: at most `factor` in all, the frame of the game last.
    ///
    /// The frame waits for these images. Each shows the moment at which it is displayed:
    /// even with an uneven number of refresh periods, what moves does so steadily.
    pub fn plan_filled(&mut self, ready: Nanos, factor: u32) -> Vec<Between> {
        self.observe(ready);
        let previous = self.last_present_at;
        let images = factor.min(self.divisor).max(1);
        let first = f64::from(self.divisor) / f64::from(images);
        let wait = (f64::from(self.divisor) - first.round()) * self.period;
        let present_at = self.place(ready + wait as Nanos);

        let earliest = self.vsync_after(ready);
        let mut moments = Vec::with_capacity(images as usize);
        if let Some(previous) = previous {
            let whole = |time: Nanos| (time as f64 / self.period).round();
            let periods = whole(present_at - previous);
            // After a late frame, what is left of the wait is used all the same.
            let soonest = whole(earliest - previous).max(1.0);
            for index in 1..images {
                let after = (periods * f64::from(index) / f64::from(images)).round();
                let after = after.max(soonest);
                if after < periods {
                    let moment = self.snap(previous as f64 + after * self.period);
                    moments.push((moment, (after / periods) as f32));
                }
            }
            moments.dedup_by_key(|&mut (moment, _)| moment);
        }
        moments.push((present_at, 1.0));
        (moments.into_iter())
            .map(|(moment, time)| Between {
                plan: self.register(moment),
                time,
            })
            .collect()
    }

    /// Chooses the vsync of a frame.
    fn place(&self, ready: Nanos) -> Nanos {
        let step = self.period * f64::from(self.divisor);
        let earliest = self.vsync_after(ready);
        let present_at = match self.last_present_at {
            Some(last) => {
                let ideal = self.snap(last as f64 + step);
                if ideal >= earliest {
                    // Never plan further than the queue bound allows.
                    let horizon = ready as f64 + step * f64::from(self.config.max_queued.max(1));
                    ideal.min(self.vsync_after(horizon as Nanos))
                } else {
                    earliest
                }
            }
            None => earliest,
        };
        // Two frames must never target the same vsync.
        match self.last_present_at {
            Some(last) if (present_at - last) as f64 <= self.period * 0.5 => {
                self.snap(last as f64 + self.period)
            }
            _ => present_at,
        }
    }

    fn register(&mut self, present_at: Nanos) -> PresentPlan {
        let frame_id = self.next_frame_id;
        self.next_frame_id += 1;
        self.last_present_at = Some(present_at);
        self.pending.push(Pending {
            frame_id,
            present_at,
        });
        PresentPlan {
            frame_id,
            present_at,
            desired_present_time: present_at - (self.period * 0.5) as Nanos,
            divisor: self.divisor,
        }
    }

    /// Feedback from the compositor: `frame_id` became visible at `actual`.
    pub fn on_presented(&mut self, frame_id: u64, actual: Nanos) {
        let Some(index) = self.pending.iter().position(|p| p.frame_id == frame_id) else {
            return;
        };
        // Older frames still pending were superseded.
        self.stats.dropped += index as u64;
        let planned = self.pending[index].present_at;
        self.pending.drain(..=index);
        self.stats.presented += 1;

        let error = (actual - planned) as f64;
        if error > self.period * 0.5 {
            self.stats.late += 1;
            // Re-anchor on reality, otherwise every following frame is late too.
            if let Some(last) = self.last_present_at {
                if self.pending.is_empty() && last < actual {
                    self.last_present_at = Some(actual);
                }
            }
        }
        self.on_vsync(actual);
    }

    fn observe(&mut self, ready: Nanos) {
        let Some(previous) = self.last_ready.replace(ready) else {
            return;
        };
        let interval = (ready - previous) as f64;
        if interval <= 0.0 {
            return;
        }
        let planned = self.period * f64::from(self.divisor);
        if interval > planned * Self::STALL_INTERVALS {
            // Loading screen, shader compilation, app switch: restart the
            // timeline and do not let the outlier vote.
            self.stats.resyncs += 1;
            self.last_present_at = None;
            self.reset_measures();
            self.reset_votes();
            return;
        }
        self.interval.push(interval);
        let start = self.resumed_at.map_or(previous, |time| time.max(previous));
        self.work.push((ready - start).max(0) as f64);
        if self.config.adaptive {
            self.adapt(interval);
        }
    }

    fn adapt(&mut self, interval: f64) {
        let planned = self.period * f64::from(self.divisor);
        if interval > planned * 1.10 {
            self.slow_votes += 1;
            self.fast_votes = 0;
        } else {
            self.slow_votes = self.slow_votes.saturating_sub(1);
            let faster = self.period * f64::from(self.divisor.saturating_sub(1));
            // A game that waits for the screen is never faster than it, but works less.
            if self.divisor > self.base_divisor() && self.work.mean < faster * 1.02 {
                self.fast_votes += self.divisor;
            } else {
                self.fast_votes = 0;
            }
        }

        if let Some(periods) = &mut self.trial {
            *periods += self.divisor;
            if *periods >= self.patience {
                self.trial = None;
                self.patience = Self::FAST_VOTES;
            }
        }

        if self.slow_votes >= Self::SLOW_VOTES && self.interval.mean > planned * 1.10 {
            let needed = (self.interval.mean / self.period - 0.10).ceil() as u32;
            self.divisor = needed
                .max(self.divisor + 1)
                .min(Self::MAX_DIVISOR.max(self.base_divisor()));
            if self.trial.take().is_some() {
                self.patience = (self.patience * 2).min(Self::MAX_PATIENCE);
            }
            self.reset_votes();
        } else if self.fast_votes >= self.patience {
            self.divisor -= 1;
            self.trial = Some(0);
            self.reset_votes();
        }
    }

    fn reset_measures(&mut self) {
        self.interval.reset();
        self.work.reset();
    }

    fn reset_votes(&mut self) {
        self.slow_votes = 0;
        self.fast_votes = 0;
    }

    fn base_divisor(&self) -> u32 {
        match self.config.target_fps {
            Some(fps) => divisor_for(NANOS_PER_SEC / self.period, fps),
            None => 1,
        }
    }

    /// First vsync strictly after `t`.
    fn vsync_after(&self, t: Nanos) -> Nanos {
        let offset = (t - self.vsync_anchor) as f64;
        let n = (offset / self.period).floor() + 1.0;
        self.vsync_anchor + (n * self.period).round() as Nanos
    }

    /// Nearest vsync to `t`.
    fn snap(&self, t: f64) -> Nanos {
        let n = ((t - self.vsync_anchor as f64) / self.period).round();
        self.vsync_anchor + (n * self.period).round() as Nanos
    }
}

#[cfg(test)]
mod tests;

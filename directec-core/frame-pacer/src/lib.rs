// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![forbid(unsafe_code)]

mod rates;

pub use rates::divisor_for;

pub type Nanos = i64;

const NANOS_PER_SEC: f64 = 1e9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PacerConfig {
    pub refresh_period: Nanos,
    pub target_fps: Option<f64>,
    pub max_queued: u32,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentPlan {
    pub frame_id: u64,
    pub present_at: Nanos,
    pub desired_present_time: Nanos,
    pub divisor: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Between {
    pub plan: PresentPlan,
    pub time: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PacerStats {
    pub presented: u64,
    pub late: u64,
    pub dropped: u64,
    pub resyncs: u64,
    pub mean_interval: f64,
    pub jitter: f64,
}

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
    vsync_anchor: Nanos,
    period: f64,
    divisor: u32,
    next_frame_id: u64,
    last_ready: Option<Nanos>,
    last_present_at: Option<Nanos>,
    due: Option<f64>,
    lag: f64,
    pending: Vec<Pending>,
    interval: Ewma,
    work: Ewma,
    resumed_at: Option<Nanos>,
    slow_votes: u32,
    fast_votes: u32,
    patience: u32,
    trial: Option<u32>,
    stats: PacerStats,
}

impl Pacer {
    const SLOW_VOTES: u32 = 12;
    const FAST_VOTES: u32 = 90;
    const MAX_PATIENCE: u32 = 64 * Self::FAST_VOTES;
    const CATCH_UP: f64 = 0.20;
    const LATE: f64 = 0.25;
    const IN_TIME: f64 = 0.002;
    const SAME: f64 = 0.1;
    const STALL_INTERVALS: f64 = 6.0;
    const SLOWEST: f64 = 100e6;
    const HITCH: f64 = 3.0;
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
            due: None,
            lag: 0.0,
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

    pub fn queued(&self) -> usize {
        self.pending.len()
    }

    pub fn must_throttle(&self) -> bool {
        self.pending.len() >= self.config.max_queued.max(1) as usize
    }

    pub fn resume_at(&self) -> Option<Nanos> {
        self.config.target_fps?;
        let step = self.period * f64::from(self.divisor);
        let ahead = step * f64::from(self.config.max_queued.max(1) - 1);
        Some(self.last_present_at? - ahead as Nanos)
    }

    pub fn on_resume(&mut self, time: Nanos) {
        self.resumed_at = Some(time);
    }

    pub fn on_vsync(&mut self, vsync: Nanos) {
        if self.vsync_anchor != 0 {
            let elapsed = (vsync - self.vsync_anchor) as f64;
            let periods = (elapsed / self.period).round();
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

    pub fn reconfigure(&mut self, config: PacerConfig) {
        if config == self.config {
            return;
        }
        self.config = config;
        self.period = config.refresh_period.max(1) as f64;
        self.restart();
    }

    pub fn restart(&mut self) {
        self.divisor = self.base_divisor();
        self.patience = Self::FAST_VOTES;
        self.trial = None;
        self.reset_votes();
        self.reset_measures();
        self.last_present_at = None;
    }

    pub fn on_surface_lost(&mut self) {
        self.stats.dropped += self.pending.len() as u64;
        self.pending.clear();
        self.last_present_at = None;
        self.last_ready = None;
        self.reset_measures();
        self.reset_votes();
    }

    pub fn plan(&mut self, ready: Nanos) -> PresentPlan {
        self.observe(ready);
        let present_at = self.place(ready);
        self.register(present_at)
    }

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

    pub fn is_ahead(&self) -> bool {
        self.interval.samples >= Self::SLOW_VOTES && self.interval.mean < 0.98 * self.step()
    }

    pub fn pass(&mut self, ready: Nanos) {
        self.observe(ready);
        self.last_present_at = None;
        self.due = None;
    }

    fn step(&self) -> f64 {
        self.period * f64::from(self.base_divisor())
    }

    pub fn plan_flowing(&mut self, ready: Nanos, most: u32) -> Vec<Between> {
        self.observe(ready);
        let step = self.step();
        let interval = self.interval.mean.max(step);
        let drawn = ready + self.lag as Nanos;
        let earliest = self.vsync_after(drawn);
        let margin = self.period * 0.5 + (self.interval.deviation * 1.5).min(interval * 0.5);
        let wanted = drawn as f64 + margin;
        let known = (self.due.zip(self.last_present_at))
            .filter(|(due, _)| (wanted - due).abs() < interval * 2.0);
        let Some((due, last)) = known else {
            self.due = Some(wanted + interval);
            let present_at = self.after_last(self.snap(wanted + interval).max(earliest));
            return vec![Between {
                plan: self.register(present_at),
                time: 1.0,
            }];
        };
        let next = due + interval + Self::CATCH_UP * (wanted - due);
        self.due = Some(next);
        let share = |moment: Nanos| (moment as f64 - due) / (next - due);
        let same = Self::SAME * step / (next - due);
        let mut moments: Vec<(Nanos, f64)> = Vec::new();
        let mut moment = self.snap(last as f64 + step).max(earliest);
        while share(moment) <= 1.0 + same {
            if share(moment) > 0.0 {
                moments.push((moment, share(moment)));
            }
            moment = self.snap(moment as f64 + step);
        }
        if moments.is_empty() {
            moments.push((self.after_last(self.snap(next).max(earliest)), 1.0));
        }
        let count = moments.len();
        let kept = count.min(most.max(1) as usize);
        (1..=kept)
            .map(|index| moments[index * count / kept - 1])
            .map(|(moment, time)| Between {
                plan: self.register(moment),
                time: if time > 1.0 - same { 1.0 } else { time as f32 },
            })
            .collect()
    }

    fn after_last(&self, moment: Nanos) -> Nanos {
        match self.last_present_at {
            Some(last) if (moment - last) as f64 <= self.period * 0.5 => {
                self.snap(last as f64 + self.period)
            }
            _ => moment,
        }
    }

    fn place(&self, ready: Nanos) -> Nanos {
        let step = self.period * f64::from(self.divisor);
        let earliest = self.vsync_after(ready);
        let present_at = match self.last_present_at {
            Some(last) => {
                let ideal = self.snap(last as f64 + step);
                if ideal >= earliest {
                    let horizon = ready as f64 + step * f64::from(self.config.max_queued.max(1));
                    ideal.min(self.vsync_after(horizon as Nanos))
                } else {
                    earliest
                }
            }
            None => earliest,
        };
        self.after_last(present_at)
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

    pub fn on_presented(&mut self, frame_id: u64, actual: Nanos) {
        let Some(index) = self.pending.iter().position(|p| p.frame_id == frame_id) else {
            return;
        };
        self.stats.dropped += index as u64;
        let planned = self.pending[index].present_at;
        self.pending.drain(..=index);
        self.stats.presented += 1;

        let error = (actual - planned) as f64;
        self.lag = if error > self.period * 0.5 {
            (self.lag + Self::LATE * error).min(self.interval.mean.max(self.period) * 2.0)
        } else {
            (self.lag - Self::IN_TIME * self.period).max(0.0)
        };
        if error > self.period * 0.5 {
            self.stats.late += 1;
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
        let longest = if self.due.is_none() {
            self.period * f64::from(self.divisor) * Self::STALL_INTERVALS
        } else if self.interval.samples == 0 {
            Self::SLOWEST
        } else {
            Self::SLOWEST.min(self.interval.mean * Self::HITCH)
        };
        if interval > longest {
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

    fn vsync_after(&self, t: Nanos) -> Nanos {
        let offset = (t - self.vsync_anchor) as f64;
        let n = (offset / self.period).floor() + 1.0;
        self.vsync_anchor + (n * self.period).round() as Nanos
    }

    fn snap(&self, t: f64) -> Nanos {
        let n = ((t - self.vsync_anchor as f64) / self.period).round();
        self.vsync_anchor + (n * self.period).round() as Nanos
    }
}

#[cfg(test)]
mod tests;

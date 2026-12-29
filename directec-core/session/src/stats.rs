// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use std::collections::VecDeque;

const CAPACITY: usize = 600;
const SECOND: u64 = 1_000_000_000;
const USUAL_IMAGES: usize = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Smoothness {
    pub fps: f64,
    pub one_percent_low: f64,
    pub worst_ms: f64,
}

#[derive(Debug, Default)]
pub struct FrameTimes {
    window: u64,
    times: VecDeque<u64>,
    generated: VecDeque<u64>,
}

impl FrameTimes {
    fn select_window(&mut self, window: u64) {
        if self.window != window {
            self.window = window;
            self.times.clear();
            self.generated.clear();
        }
    }

    pub fn generated(&mut self, window: u64, time: u64) {
        self.select_window(window);
        if self.generated.back().is_some_and(|&last| time <= last) {
            return;
        }
        let since = time.saturating_sub(SECOND);
        while self.generated.front().is_some_and(|&stamp| stamp <= since)
            || self.generated.len() >= 2 * CAPACITY
        {
            self.generated.pop_front();
        }
        self.generated.push_back(time);
    }

    pub fn push(&mut self, window: u64, time: u64) -> bool {
        self.select_window(window);
        if self.times.back().is_some_and(|&last| time <= last) {
            return false;
        }
        let is_late = self.is_late(time);
        if self.times.len() == CAPACITY {
            self.times.pop_front();
        }
        self.times.push_back(time);
        is_late
    }

    fn is_late(&self, time: u64) -> bool {
        let mut last = self.times.iter().rev();
        let (Some(&newest), Some(&oldest)) = (last.next(), last.nth(USUAL_IMAGES - 1)) else {
            return false;
        };
        let usual = (newest - oldest) / USUAL_IMAGES as u64;
        let gap = time - newest;
        gap > usual * 3 / 2 && gap < SECOND / 2
    }

    pub fn smoothness(&self, now: u64) -> Smoothness {
        let since = now.saturating_sub(SECOND);
        let recent = self.times.iter().filter(|&&time| time > since).count();
        if recent == 0 {
            return Smoothness::default();
        }
        let mut gaps: Vec<u64> = self
            .times
            .iter()
            .zip(self.times.iter().skip(1))
            .map(|(before, after)| after - before)
            .collect();
        let worst = gaps.iter().rev().take(recent).max().copied().unwrap_or(0);
        gaps.sort_unstable_by(|a, b| b.cmp(a));
        let slowest = &gaps[..gaps.len().div_ceil(100)];
        let total: u64 = slowest.iter().sum();
        Smoothness {
            fps: (recent
                + self
                    .generated
                    .iter()
                    .rev()
                    .take_while(|&&stamp| stamp > since)
                    .count()) as f64,
            one_percent_low: if total == 0 {
                0.0
            } else {
                slowest.len() as f64 * SECOND as f64 / total as f64
            },
            worst_ms: worst as f64 / 1e6,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: u64 = SECOND / 100;

    #[test]
    fn actual_submissions_follow_switches_without_changing_game_timing() {
        let mut frames = FrameTimes::default();
        for (second, factor) in [1u64, 2, 3, 1, 3].into_iter().enumerate() {
            for i in 1..=250 {
                let t = second as u64 * SECOND + i * 4_000_000;
                for extra in 1..factor {
                    frames.generated(7, t - extra.abs_diff(factor) * 1000);
                }
                assert!(!frames.push(7, t));
            }
            let stats = frames.smoothness((second as u64 + 1) * SECOND);
            assert_eq!(stats.fps, 250.0 * factor as f64);
            assert_eq!(stats.one_percent_low, 250.0);
            assert_eq!(stats.worst_ms, 4.0);
        }
        frames.push(8, 6 * SECOND);
        assert_eq!(frames.smoothness(6 * SECOND).fps, 1.0);
    }

    #[test]
    fn missing_interpolations_never_inflate_the_rate() {
        let mut frames = FrameTimes::default();
        for i in 1..=30 {
            if i % 2 == 0 {
                frames.generated(1, i * 30_000_000 - 1);
                frames.generated(1, i * 30_000_000 - 1);
            }
            frames.push(1, i * 30_000_000);
        }
        assert_eq!(frames.smoothness(SECOND).fps, 45.0);
        assert_eq!(frames.smoothness(2 * SECOND).fps, 0.0);
    }

    #[test]
    fn a_steady_game_is_steady() {
        let mut times = FrameTimes::default();
        for frame in 1..=300 {
            times.push(1, frame * FRAME);
        }
        let smoothness = times.smoothness(300 * FRAME);
        assert_eq!(smoothness.fps, 100.0);
        assert!((smoothness.one_percent_low - 100.0).abs() < 1e-6);
        assert_eq!(smoothness.worst_ms, 10.0);
    }

    #[test]
    fn a_stutter_shows_in_the_low_rate() {
        let mut times = FrameTimes::default();
        let mut now = 0;
        for frame in 0..200 {
            now += if frame == 150 { 10 * FRAME } else { FRAME };
            times.push(1, now);
        }
        let smoothness = times.smoothness(now);
        assert_eq!(smoothness.worst_ms, 100.0);
        assert!((smoothness.one_percent_low - 2.0 / 0.11).abs() < 1e-6);
    }

    #[test]
    fn nothing_is_claimed_without_images() {
        let mut times = FrameTimes::default();
        assert_eq!(times.smoothness(SECOND), Smoothness::default());
        times.push(1, FRAME);
        times.push(1, FRAME);
        assert_eq!(times.smoothness(FRAME).fps, 1.0);
        assert_eq!(times.smoothness(FRAME).one_percent_low, 0.0);
        assert_eq!(times.smoothness(5 * SECOND), Smoothness::default());
        times.push(2, 2 * FRAME);
        assert_eq!(times.smoothness(2 * FRAME).fps, 1.0);
    }

    #[test]
    fn an_image_is_late_compared_with_those_before_it() {
        const PERIOD: u64 = 16_666_667;
        let mut frames = FrameTimes::default();
        assert!((1..=9).all(|image| !frames.push(1, image * PERIOD)));
        assert!(!frames.push(1, 10 * PERIOD + PERIOD / 4));
        assert!(frames.push(1, 12 * PERIOD));
        assert!(!frames.push(1, 12 * PERIOD));
        assert!(!frames.push(1, 12 * PERIOD + SECOND));
        assert!(!frames.push(2, 14 * PERIOD + SECOND));
    }
}

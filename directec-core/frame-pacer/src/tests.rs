// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use super::*;

const HZ60: Nanos = 16_666_667;
const HZ120: Nanos = 8_333_333;

/// Deterministic noise in `[-1, 1]`, so failures are reproducible.
struct Noise(u64);
impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % 20_001) as f64 / 10_000.0 - 1.0
    }
}

/// Runs a game that needs `cost(i)` ns per frame on a panel that latches each
/// frame exactly when planned. Returns the visible timestamps.
fn simulate(pacer: &mut Pacer, frames: usize, mut cost: impl FnMut(usize) -> Nanos) -> Vec<Nanos> {
    let mut now: Nanos = 1_000_000_000;
    pacer.on_vsync(now);
    let mut shown = Vec::new();
    let mut in_flight: Vec<PresentPlan> = Vec::new();
    for i in 0..frames {
        // Back-pressure: the producer sleeps until a slot is free.
        while pacer.must_throttle() {
            let plan = in_flight.remove(0);
            now = now.max(plan.present_at);
            pacer.on_presented(plan.frame_id, plan.present_at);
            shown.push(plan.present_at);
        }
        now += cost(i);
        in_flight.push(pacer.plan(now));
    }
    shown
}

fn intervals(shown: &[Nanos]) -> Vec<Nanos> {
    shown.windows(2).map(|w| w[1] - w[0]).collect()
}

#[test]
fn a_fast_game_is_shown_on_every_vsync() {
    let mut pacer = Pacer::new(PacerConfig {
        refresh_period: HZ120,
        ..Default::default()
    });
    let shown = simulate(&mut pacer, 600, |_| 4_000_000);
    for interval in &intervals(&shown)[20..] {
        assert!((interval - HZ120).abs() < 1_000, "interval {interval}");
    }
    assert_eq!(pacer.stats().late, 0);
}

#[test]
fn a_ceiling_produces_a_constant_whole_divisor() {
    let mut pacer = Pacer::new(PacerConfig {
        refresh_period: HZ120,
        target_fps: Some(40.0),
        ..Default::default()
    });
    assert_eq!(pacer.divisor(), 3);
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
    let shown = simulate(&mut pacer, 600, |_| {
        12_000_000 + (noise.next() * 3e6) as Nanos
    });
    for interval in &intervals(&shown)[20..] {
        assert!((interval - 3 * HZ120).abs() < 2_000, "interval {interval}");
    }
}

#[test]
fn an_overloaded_game_settles_on_the_next_divisor_without_oscillating() {
    let mut pacer = Pacer::new(PacerConfig {
        refresh_period: HZ60,
        max_queued: 1,
        ..Default::default()
    });
    let mut noise = Noise(42);
    let mut changes = 0;
    let mut previous = pacer.divisor();
    let mut now = 1_000_000_000;
    pacer.on_vsync(now);
    for _ in 0..2_000 {
        now += 21_000_000 + (noise.next() * 1.5e6) as Nanos;
        let plan = pacer.plan(now);
        now = now.max(plan.present_at);
        pacer.on_presented(plan.frame_id, plan.present_at);
        if pacer.divisor() != previous {
            changes += 1;
            previous = pacer.divisor();
        }
    }
    assert_eq!(pacer.divisor(), 2);
    assert!(changes <= 1, "divisor changed {changes} times");
}

#[test]
fn a_single_spike_does_not_change_the_rate() {
    let mut pacer = Pacer::new(PacerConfig {
        refresh_period: HZ60,
        ..Default::default()
    });
    simulate(&mut pacer, 400, |i| {
        if i == 200 {
            45_000_000
        } else {
            9_000_000
        }
    });
    assert_eq!(pacer.divisor(), 1);
}

#[test]
fn the_rate_recovers_after_a_heavy_scene() {
    let mut pacer = Pacer::new(PacerConfig {
        refresh_period: HZ60,
        max_queued: 1,
        ..Default::default()
    });
    let mut now = 1_000_000_000;
    pacer.on_vsync(now);
    let mut run = |pacer: &mut Pacer, frames: usize, cost: Nanos| {
        for _ in 0..frames {
            now += cost;
            let plan = pacer.plan(now);
            pacer.on_presented(plan.frame_id, plan.present_at);
        }
    };
    run(&mut pacer, 100, 25_000_000);
    assert_eq!(pacer.divisor(), 2);
    run(&mut pacer, 400, 12_000_000);
    assert_eq!(pacer.divisor(), 1);
}

#[test]
fn a_long_stall_restarts_the_timeline_instead_of_catching_up() {
    let mut pacer = Pacer::new(PacerConfig {
        refresh_period: HZ60,
        ..Default::default()
    });
    simulate(&mut pacer, 100, |_| 8_000_000);
    let before = pacer.stats().resyncs;
    let resume = 60_000_000_000;
    let plan = pacer.plan(resume);
    assert_eq!(pacer.stats().resyncs, before + 1);
    assert!(plan.present_at > resume && plan.present_at <= resume + HZ60 + 1);
    assert_eq!(pacer.divisor(), 1);
}

#[test]
fn two_frames_never_target_the_same_vsync() {
    let mut pacer = Pacer::new(PacerConfig {
        refresh_period: HZ60,
        max_queued: 4,
        ..Default::default()
    });
    pacer.on_vsync(1_000_000_000);
    let mut last = 0;
    for i in 0..50 {
        // The game bursts four frames in the same millisecond.
        let plan = pacer.plan(1_000_000_000 + i / 4 * HZ60 + i * 1_000);
        assert!(plan.present_at - last > HZ60 / 2);
        last = plan.present_at;
        if i % 4 == 3 {
            pacer.on_presented(plan.frame_id, plan.present_at);
        }
    }
}

#[test]
fn a_game_without_any_brake_keeps_to_the_ceiling() {
    let mut pacer = Pacer::new(PacerConfig {
        refresh_period: HZ120,
        ..Default::default()
    });
    pacer.on_vsync(1_000_000_000);
    pacer.plan(1_001_000_000);
    assert_eq!(pacer.resume_at(), None);
    pacer.reconfigure(PacerConfig {
        target_fps: Some(60.0),
        ..*pacer.config()
    });
    // Nothing tells the game that its frames were shown.
    let mut now = 1_002_000_000;
    let mut shown = Vec::new();
    for _ in 0..100 {
        shown.push(pacer.plan(now).present_at);
        let resumes = pacer.resume_at().unwrap();
        assert!(resumes - now <= 3 * HZ60);
        now = now.max(resumes) + 100_000;
    }
    for interval in intervals(&shown) {
        assert!((interval - 2 * HZ120).abs() < 1_000, "interval {interval}");
    }
}

#[test]
fn losing_the_surface_forgets_pending_frames() {
    let mut pacer = Pacer::new(PacerConfig::default());
    pacer.on_vsync(1_000_000_000);
    pacer.plan(1_001_000_000);
    pacer.plan(1_010_000_000);
    assert!(pacer.must_throttle());
    pacer.on_surface_lost();
    assert_eq!(pacer.queued(), 0);
    assert_eq!(pacer.stats().dropped, 2);
}

#[test]
fn the_period_tracks_a_panel_that_is_slightly_off_nominal() {
    let mut pacer = Pacer::new(PacerConfig {
        refresh_period: HZ120,
        ..Default::default()
    });
    let real = 8_341_000;
    let mut t = 1_000_000_000;
    for _ in 0..400 {
        t += real;
        pacer.on_vsync(t);
    }
    let plan = pacer.plan(t + 100);
    assert!((plan.present_at - (t + real)).abs() < 1_500);
}

#[test]
fn a_late_frame_is_counted_and_reanchors_the_grid() {
    let mut pacer = Pacer::new(PacerConfig {
        refresh_period: HZ60,
        ..Default::default()
    });
    pacer.on_vsync(1_000_000_000);
    let plan = pacer.plan(1_001_000_000);
    pacer.on_presented(plan.frame_id, plan.present_at + HZ60);
    assert_eq!(pacer.stats().late, 1);
    let next = pacer.plan(plan.present_at + HZ60 + 1_000_000);
    assert!(next.present_at > plan.present_at + HZ60);
}

#[test]
fn divisors_tolerate_fractional_refresh_rates() {
    assert_eq!(divisor_for(59.94, 60.0), 1);
    assert_eq!(divisor_for(119.88, 60.0), 2);
    assert_eq!(divisor_for(144.0, 60.0), 3);
    assert_eq!(divisor_for(120.0, 0.0), 1);
    assert_eq!(divisor_for(f64::NAN, 60.0), 1);
}

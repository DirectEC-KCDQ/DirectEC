// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use super::*;

const HZ60: Nanos = 16_666_667;
const HZ120: Nanos = 8_333_333;

struct Noise(u64);
impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % 20_001) as f64 / 10_000.0 - 1.0
    }
}

fn simulate(pacer: &mut Pacer, frames: usize, mut cost: impl FnMut(usize) -> Nanos) -> Vec<Nanos> {
    let mut now: Nanos = 1_000_000_000;
    pacer.on_vsync(now);
    let mut shown = Vec::new();
    let mut in_flight: Vec<PresentPlan> = Vec::new();
    for i in 0..frames {
        while pacer.must_throttle() {
            let plan = in_flight.remove(0);
            if plan.present_at > now {
                now = plan.present_at;
                pacer.on_resume(now);
            }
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
fn the_rate_recovers_even_if_the_game_waits_for_the_screen() {
    let mut pacer = Pacer::new(PacerConfig::default());
    let shown = simulate(&mut pacer, 400, |frame| {
        if frame < 60 {
            90_000_000
        } else {
            5_000_000
        }
    });
    let gaps = intervals(&shown);
    assert!(gaps[..60].iter().any(|&gap| gap > 5 * HZ60));
    assert_eq!(pacer.divisor(), 1);
    let time = shown.last().unwrap() - shown[60];
    assert!(time < 12_000_000_000, "after {time} ns");
}

#[test]
fn a_rate_the_game_cannot_keep_is_tried_less_and_less() {
    let mut pacer = Pacer::new(PacerConfig::default());
    let mut now: Nanos = 1_000_000_000;
    pacer.on_vsync(now);
    let mut shown = Vec::new();
    for _ in 0..6_000 {
        now += 2_000_000;
        let plan = pacer.plan(now);
        now = plan.present_at.max(now + 22_000_000);
        pacer.on_resume(now);
        pacer.on_presented(plan.frame_id, now);
        shown.push(now);
    }
    let steady = |gaps: &[Nanos]| {
        let count = gaps
            .iter()
            .filter(|gap| (*gap - 2 * HZ60).abs() < 1_000_000);
        count.count() * 100 / gaps.len()
    };
    let gaps = intervals(&shown);
    assert!(steady(&gaps) >= 95, "{} %", steady(&gaps));
    let end = &gaps[gaps.len() - 1_500..];
    assert!(steady(end) >= 98, "{} % at the end", steady(end));
}

#[test]
fn a_new_start_forgets_that_the_game_was_slow() {
    let mut pacer = Pacer::new(PacerConfig::default());
    simulate(&mut pacer, 60, |_| 90_000_000);
    pacer.restart();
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

fn simulate_filled(
    pacer: &mut Pacer,
    factor: u32,
    mut cost: impl FnMut(usize) -> Nanos,
) -> Vec<(Nanos, f64)> {
    let mut now: Nanos = 1_000_000_000;
    pacer.on_vsync(now);
    let mut shown = Vec::new();
    let mut in_flight: Vec<PresentPlan> = Vec::new();
    for frame in 0..600 {
        while in_flight.len() >= 2 {
            let plan = in_flight.remove(0);
            if plan.present_at > now {
                now = plan.present_at;
                pacer.on_resume(now);
            }
            pacer.on_presented(plan.frame_id, plan.present_at);
        }
        now += cost(frame);
        let images = pacer.plan_filled(now, factor);
        for image in &images {
            assert!(image.plan.present_at > now, "displayed before it is ready");
            assert!(image.time > 0.0 && image.time <= 1.0);
            shown.push((
                image.plan.present_at,
                frame as f64 - 1.0 + f64::from(image.time),
            ));
        }
        in_flight.push(images.last().unwrap().plan);
    }
    shown
}

fn at_120_hz() -> Pacer {
    Pacer::new(PacerConfig {
        refresh_period: HZ120,
        ..Default::default()
    })
}

#[test]
fn generated_images_double_a_game_at_half_the_rate() {
    let shown = simulate_filled(&mut at_120_hz(), 2, |_| 14_000_000);
    for pair in shown[100..].windows(2) {
        assert!((pair[1].0 - pair[0].0 - HZ120).abs() < 1_000, "{pair:?}");
        assert!((pair[1].1 - pair[0].1 - 0.5).abs() < 1e-3, "{pair:?}");
    }
}

#[test]
fn motion_stays_steady_when_images_do_not_last_the_same_time() {
    for factor in [2, 3, 4] {
        let shown = simulate_filled(&mut at_120_hz(), factor, |_| 23_000_000);
        for pair in shown[100..].windows(2) {
            let time = (pair[1].0 - pair[0].0) as f64 / (3 * HZ120) as f64;
            let motion = pair[1].1 - pair[0].1;
            assert!((time - motion).abs() < 1e-3, "{factor}: {pair:?}");
        }
        let per_frame = shown.len() as f64 / 600.0;
        let most = f64::from(factor.min(3));
        assert!(per_frame > most - 0.1 && per_frame <= most, "{per_frame}");
    }
}

#[test]
fn a_game_as_fast_as_the_screen_needs_no_generated_image() {
    let shown = simulate_filled(&mut at_120_hz(), 2, |_| 4_000_000);
    assert_eq!(shown.len(), 600);
}

#[test]
fn a_late_frame_still_gets_its_images() {
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
    let shown = simulate_filled(&mut at_120_hz(), 2, |_| {
        14_000_000 + (noise.next() * 4e6) as Nanos
    });
    assert!(shown.windows(2).all(|pair| pair[1].0 > pair[0].0));
    assert!(shown.windows(2).all(|pair| pair[1].1 > pair[0].1));
    assert!(shown.len() >= 1_200 - 12, "{}", shown.len());
}

#[test]
fn nothing_is_generated_across_a_stall() {
    let mut pacer = at_120_hz();
    simulate_filled(&mut pacer, 2, |_| 14_000_000);
    let later = 1_000_000_000_000;
    assert_eq!(pacer.plan_filled(later, 2).len(), 1);
    assert_eq!(pacer.plan_filled(later + 14_000_000, 2).len(), 2);
}

fn simulate_flowing(
    pacer: &mut Pacer,
    most: u32,
    mut cost: impl FnMut(usize) -> Nanos,
) -> Vec<(Nanos, f64)> {
    let mut now: Nanos = 1_000_000_000;
    pacer.on_vsync(now);
    let mut shown = Vec::new();
    for frame in 0..600 {
        now += cost(frame);
        for image in pacer.plan_flowing(now, most) {
            assert!(image.plan.present_at > now, "displayed before it is ready");
            assert!(image.time > 0.0 && image.time <= 1.0, "{}", image.time);
            shown.push((
                image.plan.present_at,
                frame as f64 - 1.0 + f64::from(image.time),
            ));
            pacer.on_presented(image.plan.frame_id, image.plan.present_at);
        }
    }
    shown
}

#[test]
fn a_game_at_any_rate_fills_the_screen() {
    for rate in [31.0, 45.0, 50.0, 72.0, 90.0, 100.0] {
        let cost = (1e9 / rate) as Nanos;
        let shown = simulate_flowing(&mut at_120_hz(), 6, |_| cost);
        for pair in shown[200..].windows(2) {
            assert!(
                (pair[1].0 - pair[0].0 - HZ120).abs() < 1_000,
                "{rate}: {pair:?}"
            );
            let motion = (pair[1].1 - pair[0].1) * 120.0 / rate;
            assert!((motion - 1.0).abs() < 0.12, "{rate}: {pair:?} {motion}");
        }
    }
}

#[test]
fn a_flowing_game_never_gets_more_images_than_wanted() {
    let shown = simulate_flowing(&mut at_120_hz(), 2, |_| 33_333_333);
    let per_frame = shown.len() as f64 / 600.0;
    assert!((1.95..=2.0).contains(&per_frame), "{per_frame}");
}

#[test]
fn an_uneven_game_keeps_going_forward() {
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
    let shown = simulate_flowing(&mut at_120_hz(), 6, |_| {
        18_000_000 + (noise.next() * 6e6) as Nanos
    });
    let settled = &shown[200..];
    assert!(settled.windows(2).all(|pair| pair[1].0 > pair[0].0));
    assert!(settled.windows(2).all(|pair| pair[1].1 > pair[0].1));
    let holes = (settled.windows(2))
        .filter(|pair| pair[1].0 - pair[0].0 > HZ120 + 1_000)
        .count();
    assert!(holes * 50 < settled.len(), "{holes} of {}", settled.len());
}

#[test]
fn a_game_as_fast_as_the_screen_flows_without_generated_images() {
    let shown = simulate_flowing(&mut at_120_hz(), 6, |_| HZ120);
    let generated = (shown[200..].iter())
        .filter(|(_, moment)| moment.fract().abs() > 1e-6)
        .count();
    assert_eq!(generated, 0);
}

#[test]
fn a_slow_game_flows_as_well() {
    for time in [50_500_000, 83_333_333] {
        let shown = simulate_flowing(&mut at_120_hz(), 6, |_| time);
        let per_frame = shown.len() as f64 / 600.0;
        assert!((5.9..=6.0).contains(&per_frame), "{time}: {per_frame}");
    }
}

#[test]
fn a_hitch_of_a_flowing_game_is_not_its_rhythm() {
    let mut pacer = at_120_hz();
    simulate_flowing(&mut pacer, 6, |frame| {
        if frame == 599 {
            90_000_000
        } else {
            20_000_000
        }
    });
    assert!(pacer.interval.mean < 21e6, "{}", pacer.interval.mean);
}

#[test]
fn a_flowing_game_starts_again_after_a_stall() {
    let mut pacer = at_120_hz();
    simulate_flowing(&mut pacer, 6, |_| 20_000_000);
    let later = 1_000_000_000_000;
    let alone = pacer.plan_flowing(later, 6);
    assert_eq!(alone.len(), 1);
    assert_eq!(alone[0].time, 1.0);
    assert!(pacer.plan_flowing(later + 20_000_000, 6).len() >= 2);
}

#[test]
fn a_flowing_game_leaves_time_to_the_graphics_processor() {
    const DRAWING: Nanos = 14_000_000;
    let mut pacer = at_120_hz();
    let mut now: Nanos = 1_000_000_000;
    pacer.on_vsync(now);
    let (mut late, mut count) = (0, 0);
    for frame in 0..2_000 {
        now += 25_000_000;
        for image in pacer.plan_flowing(now, 6) {
            let soonest = pacer.vsync_after(now + DRAWING);
            let shown = image.plan.present_at.max(soonest);
            pacer.on_presented(image.plan.frame_id, shown);
            if frame > 200 {
                count += 1;
                late += u32::from(shown > image.plan.present_at);
            }
        }
    }
    assert!(count > 5_000, "{count}");
    assert!(late * 25 < count, "{late} of {count}");
}

#[test]
fn a_game_faster_than_the_screen_is_ahead() {
    let mut pacer = at_120_hz();
    assert!(!pacer.is_ahead());
    for frame in 1..100 {
        pacer.pass(frame * 5_000_000);
    }
    assert!(pacer.is_ahead());
    for frame in 1..100 {
        pacer.pass(500_000_000 + frame * 12_000_000);
    }
    assert!(!pacer.is_ahead());
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Relations between a panel's refresh rates and a game's frame rate.

/// Smallest whole divisor that keeps `refresh_hz / divisor` at or under `fps`.
///
/// A 2 % tolerance absorbs panels that report 59.94 Hz or 119.88 Hz.
pub fn divisor_for(refresh_hz: f64, fps: f64) -> u32 {
    if !(fps.is_finite() && refresh_hz.is_finite()) || fps <= 0.0 || refresh_hz <= 0.0 {
        return 1;
    }
    ((refresh_hz / (fps * 1.02)).ceil() as u32).max(1)
}

/// Frame rates that a panel can show without judder, highest first.
pub fn sustainable_rates(refresh_hz: f64, floor_fps: f64) -> Vec<u32> {
    let mut rates = Vec::new();
    for divisor in 1..=8u32 {
        let rate = refresh_hz / f64::from(divisor);
        if rate + 0.5 < floor_fps {
            break;
        }
        let rounded = rate.round() as u32;
        // Keep exact divisions only: 120/7 is not a rate a player should pick.
        if (rate - f64::from(rounded)).abs() < 0.15 && !rates.contains(&rounded) {
            rates.push(rounded);
        }
    }
    rates
}

/// Picks the panel mode for a given frame rate: the lowest refresh rate that is
/// a whole multiple of `fps`. Fewer scan-outs mean less heat for the same motion.
pub fn best_display_mode(modes_hz: &[f64], fps: f64) -> Option<f64> {
    if fps <= 0.0 {
        return modes_hz.iter().copied().reduce(f64::max);
    }
    let is_multiple = |hz: f64| {
        let ratio = hz / fps;
        ratio > 0.98 && (ratio - ratio.round()).abs() < 0.02
    };
    modes_hz
        .iter()
        .copied()
        .filter(|&hz| is_multiple(hz))
        .reduce(f64::min)
        .or_else(|| modes_hz.iter().copied().reduce(f64::max))
}

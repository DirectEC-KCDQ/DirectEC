// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

pub fn divisor_for(refresh_hz: f64, fps: f64) -> u32 {
    if !(fps.is_finite() && refresh_hz.is_finite()) || fps <= 0.0 || refresh_hz <= 0.0 {
        return 1;
    }
    ((refresh_hz / (fps * 1.02)).ceil() as u32).max(1)
}

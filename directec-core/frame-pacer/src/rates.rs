// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

pub fn divisor_for(refresh_hz: f64, fps: f64) -> u32 {
    if !(fps.is_finite() && refresh_hz.is_finite()) || fps <= 0.0 || refresh_hz <= 0.0 {
        return 1;
    }
    ((refresh_hz / (fps * 1.02)).ceil() as u32).max(1)
}

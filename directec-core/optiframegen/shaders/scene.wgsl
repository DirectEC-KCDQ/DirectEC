// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// A single pixel: 1 if both images show different scenes, for which no motion explains
// the differences. first: previous luma, second: new luma, third: motion.

@fragment
fn main() -> @location(0) vec4<f32> {
    var left = 0.0;
    var all_ = 0.0;
    for (var y = 0; y < 16; y++) {
        for (var x = 0; x < 16; x++) {
            let at = (vec2<f32>(f32(x), f32(y)) + 0.5) / 16.0;
            left += textureSampleLevel(third, linear, at, 0.0).z;
            all_ += abs(textureSampleLevel(first, linear, at, 0.0).r
                - textureSampleLevel(second, linear, at, 0.0).r);
        }
    }
    left /= 256.0;
    all_ /= 256.0;
    let is_other = left > 0.03 && left > 0.25 * all_;
    return vec4<f32>(select(0.0, 1.0, is_other), left, all_, 1.0);
}

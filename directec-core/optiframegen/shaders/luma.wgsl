// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Half the size, as brightness then color, for the search. What is brighter than white has no place in a search
// on 8 bits.

@fragment
fn main(@location(0) at: vec2<f32>) -> @location(0) vec4<f32> {
    let color = textureSampleLevel(first, linear, at, 0.0).rgb;
    let kept = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    let luma = dot(kept, vec3<f32>(0.299, 0.587, 0.114));
    return vec4<f32>(luma, 0.5 + 0.5 * (kept.b - luma), 0.5 + 0.5 * (kept.r - luma), 1.0);
}

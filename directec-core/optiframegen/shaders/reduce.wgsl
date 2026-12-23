// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Half the size again, slightly blurred so that a search never sees what is finer than
// its own steps.

@fragment
fn main(@location(0) at: vec2<f32>) -> @location(0) vec4<f32> {
    let step = pass_.texel * 0.375;
    let sum = textureSampleLevel(first, linear, at + vec2<f32>(-step.x, -step.y), 0.0)
        + textureSampleLevel(first, linear, at + vec2<f32>(step.x, -step.y), 0.0)
        + textureSampleLevel(first, linear, at + vec2<f32>(-step.x, step.y), 0.0)
        + textureSampleLevel(first, linear, at + vec2<f32>(step.x, step.y), 0.0);
    return sum * 0.25;
}

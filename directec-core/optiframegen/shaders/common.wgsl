// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Shared by all the passes: each draws one triangle that covers its target.

struct Pass {
    /// Size of a texel of the target, in texture coordinates.
    texel: vec2<f32>,
    /// Size of a pixel of the game.
    pixel: vec2<f32>,
    /// When the generated image is shown: 0 is the previous image, 1 the new one.
    time: f32,
    /// 0 for the coarsest search, 1 for those that start from another one.
    seeded: f32,
}

var<immediate> pass_: Pass;

@group(0) @binding(0) var linear: sampler;
@group(0) @binding(1) var first: texture_2d<f32>;
@group(0) @binding(2) var second: texture_2d<f32>;
@group(0) @binding(3) var third: texture_2d<f32>;
@group(0) @binding(4) var fourth: texture_2d<f32>;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
}

@vertex
fn corner(@builtin(vertex_index) index: u32) -> Corner {
    let at = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return Corner(vec4<f32>(at * 2.0 - 1.0, 0.0, 1.0), at);
}

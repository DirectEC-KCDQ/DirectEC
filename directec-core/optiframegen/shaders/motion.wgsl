// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Finds where what is at a place of the generated image comes from, and where it goes.
//
// The motion belongs to the generated image itself, not to one of the images of the game:
// it needs no projection, so it leaves no hole. first: previous luma, second: new luma,
// third: motion found at half this size, as (x, y, difference, -) in pixels of the game.

/// Average difference of brightness and color around a place, if it moved by `motion`.
fn difference(at: vec2<f32>, motion: vec2<f32>) -> f32 {
    let before = at - motion * pass_.pixel * pass_.time;
    let after = at + motion * pass_.pixel * (1.0 - pass_.time);
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2<f32>(f32(x), f32(y)) * pass_.texel * 1.5;
            let gap = abs(textureSampleLevel(first, linear, before + offset, 0.0).rgb
                - textureSampleLevel(second, linear, after + offset, 0.0).rgb);
            sum += gap.r + gap.g + gap.b;
        }
    }
    return sum / 9.0;
}

/// Best motion so far, with its cost.
var<private> best: vec3<f32>;
var<private> expected: vec2<f32>;

/// Among motions that look alike, the closest to that of the surroundings wins.
fn consider(at: vec2<f32>, motion: vec2<f32>, size: f32) {
    let away = length(motion - expected) / size;
    let cost = difference(at, motion) + 0.0015 * min(away, 8.0);
    if cost < best.z {
        best = vec3<f32>(motion, cost);
    }
}

/// The step that cancels what is left of the difference, from the slopes of the image.
fn settle(at: vec2<f32>, motion: vec2<f32>, size: f32) -> vec2<f32> {
    let before = at - motion * pass_.pixel * pass_.time;
    let after = at + motion * pass_.pixel * (1.0 - pass_.time);
    var xx = 0.0;
    var xy = 0.0;
    var yy = 0.0;
    var xt = 0.0;
    var yt = 0.0;
    let right = vec2<f32>(pass_.texel.x, 0.0);
    let down = vec2<f32>(0.0, pass_.texel.y);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2<f32>(f32(x), f32(y)) * pass_.texel;
            let a = before + offset;
            let b = after + offset;
            let slope = 0.25 * vec2<f32>(
                textureSampleLevel(first, linear, a + right, 0.0).r
                    - textureSampleLevel(first, linear, a - right, 0.0).r
                    + textureSampleLevel(second, linear, b + right, 0.0).r
                    - textureSampleLevel(second, linear, b - right, 0.0).r,
                textureSampleLevel(first, linear, a + down, 0.0).r
                    - textureSampleLevel(first, linear, a - down, 0.0).r
                    + textureSampleLevel(second, linear, b + down, 0.0).r
                    - textureSampleLevel(second, linear, b - down, 0.0).r,
            );
            let change = textureSampleLevel(second, linear, b, 0.0).r
                - textureSampleLevel(first, linear, a, 0.0).r;
            xx += slope.x * slope.x;
            xy += slope.x * slope.y;
            yy += slope.y * slope.y;
            xt += slope.x * change;
            yt += slope.y * change;
        }
    }
    xx += 0.0004;
    yy += 0.0004;
    let scale = 1.0 / (xx * yy - xy * xy);
    let step = -vec2<f32>(yy * xt - xy * yt, xx * yt - xy * xt) * scale;
    return clamp(step, vec2<f32>(-1.0), vec2<f32>(1.0)) * size;
}

@fragment
fn main(@location(0) at: vec2<f32>) -> @location(0) vec4<f32> {
    // Pixels of the game in a texel of this level.
    let size = pass_.texel.x / pass_.pixel.x;
    best = vec3<f32>(0.0, 0.0, 1e9);
    expected = vec2<f32>(0.0);
    if pass_.seeded > 0.5 {
        let around = pass_.texel * 2.0;
        let seeds = array<vec2<f32>, 5>(
            textureSampleLevel(third, linear, at, 0.0).xy,
            textureSampleLevel(third, linear, at + vec2<f32>(around.x, 0.0), 0.0).xy,
            textureSampleLevel(third, linear, at - vec2<f32>(around.x, 0.0), 0.0).xy,
            textureSampleLevel(third, linear, at + vec2<f32>(0.0, around.y), 0.0).xy,
            textureSampleLevel(third, linear, at - vec2<f32>(0.0, around.y), 0.0).xy,
        );
        expected = seeds[0];
        consider(at, seeds[0], size);
        consider(at, seeds[1], size);
        consider(at, seeds[2], size);
        consider(at, seeds[3], size);
        consider(at, seeds[4], size);
        consider(at, vec2<f32>(0.0), size);
        let start = best.xy;
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                if x != 0 || y != 0 {
                    consider(at, start + vec2<f32>(f32(x), f32(y)) * size, size);
                }
            }
        }
    }
    // A level where the details are lost may mislead the next ones: each of the coarse
    // ones, which are small, also searches by itself.
    if pass_.seeded < 0.5 || size >= 16.0 {
        for (var y = -3; y <= 3; y++) {
            for (var x = -3; x <= 3; x++) {
                consider(at, vec2<f32>(f32(x), f32(y)) * size, size);
            }
        }
    }
    let settled = best.xy + settle(at, best.xy, size);
    let left = difference(at, settled);
    if left <= difference(at, best.xy) {
        return vec4<f32>(settled, left, 1.0);
    }
    return vec4<f32>(best.xy, best.z, 1.0);
}

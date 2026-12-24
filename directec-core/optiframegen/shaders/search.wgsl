// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Portions Copyright (C) 2024 Advanced Micro Devices, Inc., see licenses/MIT-FidelityFX.txt

var<private> texel: vec2<f32>;
var<private> expected: vec2<f32>;
var<private> best: vec3<f32>;
var<private> size: vec2<f32>;

fn difference(at: vec2<f32>, motion: vec2<f32>) -> f32 {
    let half_way = 0.5 * motion * pass_.pixel;
    var sum = vec3<f32>(0.0);
    for (var y = -3; y <= 3; y += 2) {
        for (var x = -3; x <= 3; x += 2) {
            let place = at + vec2<f32>(f32(x), f32(y)) * texel;
            sum += abs(textureSampleLevel(first, linear, place - half_way, 0.0).rgb
                - textureSampleLevel(second, linear, place + half_way, 0.0).rgb);
        }
    }
    return dot(sum, vec3<f32>(1.0 / 16.0));
}

fn consider(at: vec2<f32>, motion: vec2<f32>) {
    let away = length((motion - expected) / size);
    let cost = difference(at, motion) + 0.0008 * min(away, 12.0);
    if cost < best.z {
        best = vec3<f32>(motion, cost);
    }
}

fn median(at: vec2<f32>) -> vec2<f32> {
    let step = 1.0 / vec2<f32>(textureDimensions(third));
    var around: array<vec2<f32>, 9>;
    for (var index = 0; index < 9; index++) {
        let offset = vec2<f32>(f32(index % 3 - 1), f32(index / 3 - 1));
        around[index] = textureSampleLevel(third, linear, at + offset * step, 0.0).xy;
    }
    var found = vec3<f32>(around[4], 1e9);
    for (var index = 0; index < 9; index++) {
        var far = 0.0;
        for (var other = 0; other < 9; other++) {
            far += distance(around[index], around[other]);
        }
        if far < found.z {
            found = vec3<f32>(around[index], far);
        }
    }
    return found.xy;
}

@fragment
fn main(@location(0) at: vec2<f32>) -> @location(0) vec4<f32> {
    texel = 1.0 / vec2<f32>(textureDimensions(first));
    size = texel / pass_.pixel;
    best = vec3<f32>(0.0, 0.0, 1e9);
    expected = vec2<f32>(0.0);
    var reach = 8;
    if pass_.seeded > 0.5 {
        expected = median(at);
        consider(at, expected);
        let step = 0.5 / vec2<f32>(textureDimensions(third));
        consider(at, textureSampleLevel(third, linear, at + vec2<f32>(step.x, step.y), 0.0).xy);
        consider(at, textureSampleLevel(third, linear, at + vec2<f32>(-step.x, step.y), 0.0).xy);
        consider(at, textureSampleLevel(third, linear, at + vec2<f32>(step.x, -step.y), 0.0).xy);
        consider(at, textureSampleLevel(third, linear, at + vec2<f32>(-step.x, -step.y), 0.0).xy);
        reach = select(3, 5, size.x > 6.0);
    }
    consider(at, vec2<f32>(0.0));
    let start = best.xy;
    for (var y = -reach; y <= reach; y++) {
        for (var x = -reach; x <= reach; x++) {
            consider(at, start + vec2<f32>(f32(x), f32(y)) * size);
        }
    }
    return vec4<f32>(best.xy, best.z, 1.0);
}

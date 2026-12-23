// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Enlarges an image in a single pass: a bicubic filter that turns along the edges, so
// that they are neither blurred nor jagged, then what sharpness the contrast allows.
// first: the image. pixel: size of its texels. time: sharpness, from 0 to 1.

const COUNT: i32 = 12;

/// Radial version of the filter of Catmull and Rom.
fn weight(distance: f32) -> f32 {
    let far = min(distance, 2.0);
    let near = (1.5 * far - 2.5) * far * far + 1.0;
    let beyond = ((-0.5 * far + 2.5) * far - 4.0) * far + 2.0;
    return select(beyond, near, far < 1.0);
}

fn light(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.299, 0.587, 0.114));
}

@fragment
fn main(@location(0) at: vec2<f32>) -> @location(0) vec4<f32> {
    let place = at / pass_.pixel - 0.5;
    let corner_ = floor(place);
    let inside = place - corner_;
    // The four nearest texels, then those around, without the far corners.
    let offsets = array<vec2<f32>, 12>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 0.0), vec2<f32>(2.0, 0.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(2.0, 1.0), vec2<f32>(0.0, 2.0), vec2<f32>(1.0, 2.0),
    );
    var colors: array<vec4<f32>, 12>;
    var lights: array<f32, 12>;
    for (var index = 0; index < COUNT; index++) {
        let texel = (corner_ + offsets[index] + 0.5) * pass_.pixel;
        colors[index] = textureSampleLevel(first, linear, texel, 0.0);
        lights[index] = light(colors[index].rgb);
    }

    // Slope of the brightness at the four nearest texels, mixed at this place.
    let slopes = array<vec2<f32>, 4>(
        vec2<f32>(lights[1] - lights[6], lights[2] - lights[4]),
        vec2<f32>(lights[7] - lights[0], lights[3] - lights[5]),
        vec2<f32>(lights[3] - lights[8], lights[10] - lights[0]),
        vec2<f32>(lights[9] - lights[2], lights[11] - lights[1]),
    );
    let shares = array<f32, 4>(
        (1.0 - inside.x) * (1.0 - inside.y), inside.x * (1.0 - inside.y),
        (1.0 - inside.x) * inside.y, inside.x * inside.y,
    );
    var slope = vec2<f32>(0.0);
    var total = 0.0001;
    for (var index = 0; index < 4; index++) {
        slope += slopes[index] * shares[index];
        total += length(slopes[index]) * shares[index];
    }
    // 1 on a clean edge, 0 where slopes cancel each other or where nothing changes.
    let steep = length(slope);
    let edge = clamp(steep / total * 1.6 - 0.6, 0.0, 1.0) * smoothstep(0.01, 0.06, steep);
    let across = select(vec2<f32>(1.0, 0.0), slope / max(steep, 0.0001), steep > 0.0001);

    var sum = vec4<f32>(0.0);
    var weights = 0.0;
    var least = colors[0];
    var most = colors[0];
    for (var index = 0; index < COUNT; index++) {
        let away = offsets[index] - inside;
        let turned = vec2<f32>(dot(away, across), away.y * across.x - away.x * across.y);
        // Along the edge, texels further away tell the same thing.
        let share = weight(length(turned * vec2<f32>(1.0, mix(1.0, 0.62, edge))));
        sum += colors[index] * share;
        weights += share;
        if index < 4 {
            least = min(least, colors[index]);
            most = max(most, colors[index]);
        }
    }
    let color = sum / weights;

    // Away from the mean of the surroundings, but never over the texels nearby by more
    // than a part of their contrast: no halo.
    let mean = (colors[4] + colors[5] + colors[6] + colors[7] + colors[8] + colors[9]
        + colors[10] + colors[11]) * 0.0625 + (colors[0] + colors[1] + colors[2] + colors[3]) * 0.125;
    let sharper = color + (color - mean) * pass_.time * 0.8;
    let slack = (most - least) * 0.1 * pass_.time;
    return vec4<f32>(clamp(sharper, least - slack, most + slack).rgb, color.a);
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Draws the generated image. first: previous image, second: new image, third: motion,
// fourth: whether both images show the same scene.

fn brightness(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.299, 0.587, 0.114));
}

/// How much a place differs between both images, if nothing moves. A letter is thin: only
/// two of the pixels around have to be still with this one.
fn change(at: vec2<f32>) -> f32 {
    let right = vec2<f32>(pass_.pixel.x, 0.0);
    let down = vec2<f32>(0.0, pass_.pixel.y);
    let around = array<vec2<f32>, 4>(right, -right, down, -down);
    var least = 1e9;
    var second_least = 1e9;
    for (var index = 0; index < 4; index++) {
        let gap = change_of_pixel(at + around[index]);
        second_least = min(second_least, max(gap, least));
        least = min(least, gap);
    }
    return max(change_of_pixel(at), second_least);
}

fn change_of_pixel(at: vec2<f32>) -> f32 {
    return length(textureSampleLevel(first, linear, at, 0.0).rgb
        - textureSampleLevel(second, linear, at, 0.0).rgb);
}

/// 1 for what does not move at all.
fn stillness(at: vec2<f32>) -> f32 {
    return 1.0 - smoothstep(0.004, 0.02, change(at));
}

fn is_outside(at: vec2<f32>) -> bool {
    return any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(1.0));
}

/// Where motions part, something appears, that only the new image has: 1. Where they
/// meet, something disappears, that only the previous image has: 0. Then how sure it is.
fn appears(at: vec2<f32>) -> vec2<f32> {
    for (var reach = 6.0; reach < 100.0; reach *= 1.6) {
        let far = pass_.pixel * reach;
        let right = textureSampleLevel(third, linear, at + vec2<f32>(far.x, 0.0), 0.0);
        let left = textureSampleLevel(third, linear, at - vec2<f32>(far.x, 0.0), 0.0);
        let down = textureSampleLevel(third, linear, at + vec2<f32>(0.0, far.y), 0.0);
        let up = textureSampleLevel(third, linear, at - vec2<f32>(0.0, far.y), 0.0);
        var spread = 0.0;
        // Only motions that explain what they show.
        if max(right.z, left.z) < 0.02 {
            spread += right.x - left.x;
        }
        if max(down.z, up.z) < 0.02 {
            spread += down.y - up.y;
        }
        if abs(spread) > 2.0 {
            return vec2<f32>(select(0.0, 1.0, spread > 0.0), 1.0);
        }
    }
    return vec2<f32>(0.5, 0.0);
}

@fragment
fn main(@location(0) at: vec2<f32>) -> @location(0) vec4<f32> {
    let time = pass_.time;
    let old = textureSampleLevel(first, linear, at, 0.0);
    let new_ = textureSampleLevel(second, linear, at, 0.0);
    // No motion leads from a scene to another one.
    if textureSampleLevel(fourth, linear, vec2<f32>(0.5), 0.0).r > 0.5 {
        return select(old, new_, time >= 0.5);
    }

    // The motion of the neighbour whose two images agree best: the edges of what moves
    // are finer than the search.
    let step = pass_.pixel * 2.0;
    var motion = vec2<f32>(0.0);
    var before = at;
    var after = at;
    var a = old;
    var b = new_;
    var least = 1e9;
    let places = array<vec2<f32>, 5>(
        vec2<f32>(0.0), vec2<f32>(step.x, 0.0), vec2<f32>(-step.x, 0.0),
        vec2<f32>(0.0, step.y), vec2<f32>(0.0, -step.y),
    );
    for (var index = 0; index < 5; index++) {
        let candidate = textureSampleLevel(third, linear, at + places[index], 0.0).xy;
        let from_ = at - candidate * pass_.pixel * time;
        let to = at + candidate * pass_.pixel * (1.0 - time);
        let color_a = textureSampleLevel(first, linear, from_, 0.0);
        let color_b = textureSampleLevel(second, linear, to, 0.0);
        let gap = length(color_a.rgb - color_b.rgb) + select(0.02, 0.0, index == 0);
        if gap < least {
            least = gap;
            motion = candidate;
            before = from_;
            after = to;
            a = color_a;
            b = color_b;
        }
    }

    // What only one of the images shows has no motion of its own: that of the surroundings
    // tells which image it is.
    let apart = smoothstep(0.06, 0.20, least);
    var share = time;
    if apart > 0.0 {
        let side = appears(at);
        share = mix(time, side.x, apart * side.y);
    }

    // What comes from outside of an image is only in the other one.
    share = select(share, 1.0, is_outside(before));
    share = select(share, 0.0, is_outside(after));

    // A text over a landscape hides a part of it in both images, not the same one.
    if dot(motion, motion) > 1.0 {
        let hidden_a = stillness(before);
        let hidden_b = stillness(after);
        share = clamp(share + hidden_a - hidden_b, 0.0, 1.0);
    }
    // It stays sharp itself, whatever moves behind it.
    return mix(mix(a, b, share), new_, stillness(at));
}

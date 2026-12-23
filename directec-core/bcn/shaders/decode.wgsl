// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//
// Decodes the textures that the games of a computer bring, BC1 to BC7, for the drivers
// that cannot read them. One invocation decodes one block of 4 x 4 pixels.
// Written from the Khronos Data Format Specification, sections 18 to 20.
//
// It leaves the descriptors and the push constants of the game alone: `build.rs` makes the
// three buffers be reached by their addresses, those of the two first being in the private
// variables, and that of the tables in two specialization constants.

@group(0) @binding(0) var<storage, read> blocks: array<u32>;
@group(0) @binding(1) var<storage, read_write> texels: array<u32>;
@group(0) @binding(2) var<storage, read> tables: array<u32>;
var<private> blocks_at: vec2<u32>;
var<private> texels_at: vec2<u32>;

// The same as `Kind`, in Rust.
const BC1_OPAQUE = 0u;
const BC1 = 1u;
const BC2 = 2u;
const BC3 = 3u;
const BC4 = 4u;
const BC4_SIGNED = 5u;
const BC5 = 6u;
const BC5_SIGNED = 7u;
const BC6 = 8u;
const BC6_SIGNED = 9u;
const BC7 = 10u;

// Where each table begins, the same as in `tables.rs`.
const TWO_PARTS = 0u;
const THREE_PARTS = 64u;
const ANCHORS = 128u;
const BC7_MODES = 192u;
const BC6_MODES = 208u;
const BC6_RUNS = 24u;
// What there is to do, eight words each time: two addresses, a size in blocks, a kind, and
// how many blocks there are from a line to the next.
const JOBS = 1024u;

var<private> block: vec4<u32>;
var<private> pixels: array<vec4<u32>, 16>;

fn bits(start: u32, count: u32) -> u32 {
    let word = start >> 5u;
    let shift = start & 31u;
    var value = block[word] >> shift;
    if shift + count > 32u {
        value |= block[word + 1u] << (32u - shift);
    }
    return value & ((1u << count) - 1u);
}

// Among 4, 8 or 16 steps from 0 to 64.
fn weight(index: u32, width: u32) -> u32 {
    let last = (1u << width) - 1u;
    return (index * 64u + (last >> 1u)) / last;
}

fn mixed(begin: vec4<u32>, finish: vec4<u32>, share: u32) -> vec4<u32> {
    return (begin * (64u - share) + finish * share + 32u) >> vec4(6u);
}

// BC1 to BC5

fn color565(value: u32) -> vec4<u32> {
    let red = value >> 11u;
    let green = (value >> 5u) & 63u;
    let blue = value & 31u;
    return vec4((red << 3u) | (red >> 2u), (green << 2u) | (green >> 4u), (blue << 3u) | (blue >> 2u), 255u);
}

// The colors of the two words from `first`. BC2 and BC3 always have four of them.
fn colors(first: u32, has_three: bool, hole: vec4<u32>) {
    let ends = block[first];
    let begin = color565(ends & 0xffffu);
    let finish = color565(ends >> 16u);
    var palette = array<vec4<u32>, 4>(begin, finish, vec4(0u), hole);
    if has_three && (ends & 0xffffu) <= (ends >> 16u) {
        palette[2] = (begin + finish) / 2u;
    } else {
        palette[2] = (2u * begin + finish + 1u) / 3u;
        palette[3] = (begin + 2u * finish + 1u) / 3u;
    }
    for (var pixel = 0u; pixel < 16u; pixel++) {
        pixels[pixel] = palette[(block[first + 1u] >> (2u * pixel)) & 3u];
    }
}

// Rounds to the nearest, away from zero in the middle.
fn divided(value: i32, by: i32) -> i32 {
    return (value + select(by / 2, -by / 2, value < 0)) / by;
}

// One channel of the two words from `first`: BC3 to BC5.
fn channel(first: u32, target_channel: u32, is_signed: bool) {
    var begin = i32(block[first] & 255u);
    var finish = i32((block[first] >> 8u) & 255u);
    var low = 0;
    var high = 255;
    if is_signed {
        // -128 is another way to write -1.
        begin = max((begin << 24u) >> 24u, -127);
        finish = max((finish << 24u) >> 24u, -127);
        low = -127;
        high = 127;
    }
    for (var pixel = 0u; pixel < 16u; pixel++) {
        let index = i32(bits(32u * first + 16u + 3u * pixel, 3u));
        var value = begin;
        if index == 1 {
            value = finish;
        } else if index > 1 && begin > finish {
            value = divided((8 - index) * begin + (index - 1) * finish, 7);
        } else if index > 1 && index < 6 {
            value = divided((6 - index) * begin + (index - 1) * finish, 5);
        } else if index == 6 {
            value = low;
        } else if index == 7 {
            value = high;
        }
        pixels[pixel][target_channel] = u32(value) & 255u;
    }
}

fn plain_alpha() {
    for (var pixel = 0u; pixel < 16u; pixel++) {
        pixels[pixel].w = 17u * bits(4u * pixel, 4u);
    }
}

// BC6 and BC7

// Which pair of ends a pixel mixes.
fn part_of(pixel: u32, parts: u32, shape: u32) -> u32 {
    if parts == 1u {
        return 0u;
    }
    if parts == 2u {
        return (tables[TWO_PARTS + shape] >> pixel) & 1u;
    }
    return (tables[THREE_PARTS + shape] >> (2u * pixel)) & 3u;
}

// The first index of each part misses its highest bit, always zero.
fn is_anchor(pixel: u32, parts: u32, shape: u32) -> bool {
    if pixel == 0u {
        return true;
    }
    let anchors = tables[ANCHORS + shape];
    if parts == 2u {
        return pixel == (anchors & 15u);
    }
    return parts == 3u && (pixel == ((anchors >> 4u) & 15u) || pixel == ((anchors >> 8u) & 15u));
}

fn bc7() {
    let mode = countTrailingZeros(block.x);
    if mode > 7u {
        for (var pixel = 0u; pixel < 16u; pixel++) {
            pixels[pixel] = vec4(0u);
        }
        return;
    }
    let first = tables[BC7_MODES + 2u * mode];
    let second = tables[BC7_MODES + 2u * mode + 1u];
    let parts = first & 15u;
    let color_bits = (first >> 16u) & 15u;
    let alpha_bits = (first >> 20u) & 15u;
    let index_bits = second & 15u;
    let index_bits2 = (second >> 4u) & 15u;
    var at = mode + 1u;
    let shape = bits(at, (first >> 4u) & 15u);
    at += (first >> 4u) & 15u;
    let rotation = bits(at, (first >> 8u) & 15u);
    at += (first >> 8u) & 15u;
    let is_swapped = bits(at, (first >> 12u) & 15u) == 1u;
    at += (first >> 12u) & 15u;

    var ends: array<vec4<u32>, 6>;
    for (var part = 0u; part < 3u; part++) {
        for (var end = 0u; end < 2u * parts; end++) {
            ends[end][part] = bits(at, color_bits);
            at += color_bits;
        }
    }
    for (var end = 0u; end < 2u * parts; end++) {
        ends[end].w = bits(at, alpha_bits);
        at += alpha_bits;
    }
    // One more low bit, for each end or for the two of a part.
    let own = (first >> 24u) & 1u;
    let shared_bit = (first >> 25u) & 1u;
    let extra = own | shared_bit;
    for (var end = 0u; end < 2u * parts; end++) {
        let place = select(end, end >> 1u, shared_bit == 1u);
        var color = (ends[end] << vec4(extra)) | vec4(bits(at + place, extra));
        let width = color_bits + extra;
        color = (color << vec4(8u - width)) | (color >> vec4(2u * width - 8u));
        if alpha_bits > 0u {
            let wide = alpha_bits + extra;
            let alpha = (ends[end].w << extra) | bits(at + place, extra);
            color.w = (alpha << (8u - wide)) | (alpha >> (2u * wide - 8u));
        } else {
            color.w = 255u;
        }
        ends[end] = color;
    }
    at += own * 2u * parts + shared_bit * parts;

    // The second indices, if any, follow all the first ones.
    var at2 = at + 16u * index_bits - parts;
    for (var pixel = 0u; pixel < 16u; pixel++) {
        let part = part_of(pixel, parts, shape);
        var width = index_bits - u32(is_anchor(pixel, parts, shape));
        var share = weight(bits(at, width), index_bits);
        at += width;
        var share2 = share;
        if index_bits2 > 0u {
            width = index_bits2 - u32(pixel == 0u);
            share2 = weight(bits(at2, width), index_bits2);
            at2 += width;
        }
        if is_swapped {
            let other = share;
            share = share2;
            share2 = other;
        }
        let begin = ends[2u * part];
        let finish = ends[2u * part + 1u];
        var color = mixed(begin, finish, share);
        color.w = mixed(begin, finish, share2).w;
        switch rotation {
            case 1u: { color = color.wyzx; }
            case 2u: { color = color.xwzy; }
            case 3u: { color = color.xywz; }
            default: {}
        }
        pixels[pixel] = color;
    }
}

fn extended(value: i32, width: u32) -> i32 {
    return (value << (32u - width)) >> (32u - width);
}

// Spreads a value of `width` bits over 16.
fn spread(value: i32, width: u32, is_signed: bool) -> i32 {
    if value == 0 {
        return 0;
    }
    if !is_signed {
        if width >= 15u {
            return value;
        }
        if value == i32((1u << width) - 1u) {
            return 0xffff;
        }
        return ((value << 16u) + 0x8000) >> width;
    }
    if width >= 16u {
        return value;
    }
    var size = 0x7fff;
    if abs(value) < i32((1u << (width - 1u)) - 1u) {
        size = ((abs(value) << 15u) + 0x4000) >> (width - 1u);
    }
    return select(size, -size, value < 0);
}

fn bc6(is_signed: bool) {
    var mode = bits(0u, 2u);
    if mode > 1u {
        // The others have five bits, of which the lowest are 10 or 11.
        mode = 2u + bits(2u, 3u) + 8u * (mode & 1u);
    }
    let place = BC6_MODES + (1u + BC6_RUNS) * mode;
    // Those that do not exist are black, and written as such in the table.
    let widths = tables[place];
    if widths == 0u {
        for (var pixel = 0u; pixel < 16u; pixel++) {
            pixels[pixel] = vec4(0u, 0u, 0u, 0x3c00u);
        }
        return;
    }
    let width = widths & 31u;
    let parts = 1u + ((widths >> 20u) & 1u);
    let is_moved = ((widths >> 21u) & 1u) == 1u;

    var raw: array<vec4<u32>, 4>;
    var at = select(5u, 2u, mode < 2u);
    for (var index = 1u; index <= BC6_RUNS; index++) {
        // End, channel, first bit, length and order of a few bits.
        let run = tables[place + index];
        let length = (run >> 8u) & 15u;
        if length == 0u {
            break;
        }
        var value = bits(at, length);
        if (run >> 12u) != 0u {
            value = reverseBits(value) >> (32u - length);
        }
        raw[run & 3u][(run >> 2u) & 3u] |= value << ((run >> 4u) & 15u);
        at += length;
    }
    let shape = select(0u, bits(77u, 5u), parts == 2u);

    var ends: array<vec3<i32>, 4>;
    for (var end = 0u; end < 2u * parts; end++) {
        for (var part = 0u; part < 3u; part++) {
            var value = i32(raw[end][part]);
            if end > 0u && is_moved {
                value = extended(value, (widths >> (5u + 5u * part)) & 31u) + i32(raw[0][part]);
                value &= i32((1u << width) - 1u);
            }
            if is_signed {
                value = extended(value, width);
            }
            ends[end][part] = spread(value, width, is_signed);
        }
    }

    let index_bits = 5u - parts;
    at = select(65u, 82u, parts == 2u);
    for (var pixel = 0u; pixel < 16u; pixel++) {
        let part = part_of(pixel, parts, shape);
        let length = index_bits - u32(is_anchor(pixel, parts, shape));
        let share = i32(weight(bits(at, length), index_bits));
        at += length;
        let value = (ends[2u * part] * (64 - share) + ends[2u * part + 1u] * share + 32) >> vec3(6u);
        if is_signed {
            let size = vec3<u32>((abs(value) * 31) >> vec3(5u));
            pixels[pixel] = vec4(size | select(vec3(0u), vec3(0x8000u), value < vec3(0)), 0x3c00u);
        } else {
            pixels[pixel] = vec4(vec3<u32>((value * 31) >> vec3(6u)), 0x3c00u);
        }
    }
}

// Reads a block, decodes it and writes its pixels. The compiler takes the addresses at the
// very beginning of a function: they must have been set before this one.
fn decode(place: vec2<u32>, size: vec2<u32>, job: u32) {
    let kind = tables[job + 6u];
    let is_small = kind <= BC1 || kind == BC4 || kind == BC4_SIGNED;
    let length = select(4u, 2u, is_small);
    let start = (place.y * tables[job + 7u] + place.x) * length;
    block = vec4(blocks[start], blocks[start + 1u], 0u, 0u);
    if !is_small {
        block.z = blocks[start + 2u];
        block.w = blocks[start + 3u];
    }
    // In words, for four pixels.
    var wide = 4u;
    switch kind {
        case BC1_OPAQUE: { colors(0u, true, vec4(0u, 0u, 0u, 255u)); }
        case BC1: { colors(0u, true, vec4(0u)); }
        case BC2: {
            colors(2u, false, vec4(0u));
            plain_alpha();
        }
        case BC3: {
            colors(2u, false, vec4(0u));
            channel(0u, 3u, false);
        }
        case BC4, BC4_SIGNED: {
            channel(0u, 0u, kind == BC4_SIGNED);
            wide = 1u;
        }
        case BC5, BC5_SIGNED: {
            channel(0u, 0u, kind == BC5_SIGNED);
            channel(2u, 1u, kind == BC5_SIGNED);
            wide = 2u;
        }
        case BC6, BC6_SIGNED: {
            bc6(kind == BC6_SIGNED);
            wide = 8u;
        }
        default: { bc7(); }
    }

    for (var y = 0u; y < 4u; y++) {
        let row = ((4u * place.y + y) * size.x + place.x) * wide;
        let four = array<vec4<u32>, 4>(pixels[4u * y], pixels[4u * y + 1u], pixels[4u * y + 2u], pixels[4u * y + 3u]);
        if wide == 1u {
            texels[row] = four[0].x | (four[1].x << 8u) | (four[2].x << 16u) | (four[3].x << 24u);
        } else if wide == 2u {
            texels[row] = four[0].x | (four[0].y << 8u) | (four[1].x << 16u) | (four[1].y << 24u);
            texels[row + 1u] = four[2].x | (four[2].y << 8u) | (four[3].x << 16u) | (four[3].y << 24u);
        } else {
            for (var x = 0u; x < 4u; x++) {
                let color = four[x];
                if wide == 4u {
                    texels[row + x] = color.x | (color.y << 8u) | (color.z << 16u) | (color.w << 24u);
                } else {
                    texels[row + 2u * x] = color.x | (color.y << 16u);
                    texels[row + 2u * x + 1u] = color.z | (color.w << 16u);
                }
            }
        }
    }
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) place: vec3<u32>) {
    // The first group of a dispatch says which job it is.
    let job = JOBS + 8u * place.z;
    let size = vec2(tables[job + 4u], tables[job + 5u]);
    if any(place.xy >= size) {
        return;
    }
    blocks_at = vec2(tables[job], tables[job + 1u]);
    texels_at = vec2(tables[job + 2u], tables[job + 3u]);
    decode(place.xy, size, job);
}

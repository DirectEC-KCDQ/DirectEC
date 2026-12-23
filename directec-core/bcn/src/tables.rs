// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the formats BC6 and BC7 fix once for all, from the Khronos Data Format
//! Specification. The shader reads them as one array of words: see its constants.

/// Which of two parts each pixel belongs to: a bit for each, the first one lowest.
const TWO_PARTS: [u16; 64] = [
    0xcccc, 0x8888, 0xeeee, 0xecc8, 0xc880, 0xfeec, 0xfec8, 0xec80, 0xc800, 0xffec, 0xfe80, 0xe800,
    0xffe8, 0xff00, 0xfff0, 0xf000, 0xf710, 0x008e, 0x7100, 0x08ce, 0x008c, 0x7310, 0x3100, 0x8cce,
    0x088c, 0x3110, 0x6666, 0x366c, 0x17e8, 0x0ff0, 0x718e, 0x399c, 0xaaaa, 0xf0f0, 0x5a5a, 0x33cc,
    0x3c3c, 0x55aa, 0x9696, 0xa55a, 0x73ce, 0x13c8, 0x324c, 0x3bdc, 0x6996, 0xc33c, 0x9966, 0x0660,
    0x0272, 0x04e4, 0x4e40, 0x2720, 0xc936, 0x936c, 0x39c6, 0x639c, 0x9336, 0x9cc6, 0x817e, 0xe718,
    0xccf0, 0x0fcc, 0x7744, 0xee22,
];

/// The same for three parts, with two bits for each pixel.
const THREE_PARTS: [u32; 64] = [
    0xaa685050, 0x6a5a5040, 0x5a5a4200, 0x5450a0a8, 0xa5a50000, 0xa0a05050, 0x5555a0a0, 0x5a5a5050,
    0xaa550000, 0xaa555500, 0xaaaa5500, 0x90909090, 0x94949494, 0xa4a4a4a4, 0xa9a59450, 0x2a0a4250,
    0xa5945040, 0x0a425054, 0xa5a5a500, 0x55a0a0a0, 0xa8a85454, 0x6a6a4040, 0xa4a45000, 0x1a1a0500,
    0x0050a4a4, 0xaaa59090, 0x14696914, 0x69691400, 0xa08585a0, 0xaa821414, 0x50a4a450, 0x6a5a0200,
    0xa9a58000, 0x5090a0a8, 0xa8a09050, 0x24242424, 0x00aa5500, 0x24924924, 0x24499224, 0x50a50a50,
    0x500aa550, 0xaaaa4444, 0x66660000, 0xa5a0a5a0, 0x50a050a0, 0x69286928, 0x44aaaa44, 0x66666600,
    0xaa444444, 0x54a854a8, 0x95809580, 0x96969600, 0xa85454a8, 0x80959580, 0xaa141414, 0x96960000,
    0xaaaa1414, 0xa05050a0, 0xa0a5a5a0, 0x96000000, 0x40804080, 0xa9a8a9a8, 0xaaaaaa44, 0x2a4a5254,
];

/// The pixel whose index is shorter, in the second of two parts.
const ANCHORS_OF_TWO: [u32; 64] = [
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 2, 8, 2, 2, 8, 8, 15, 2, 8,
    2, 2, 8, 8, 2, 2, 15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6, 6, 2, 6, 8, 15, 15, 2,
    2, 15, 15, 15, 15, 15, 2, 2, 15,
];

/// The same in the second and in the last of three.
const ANCHORS_OF_THREE: [[u32; 64]; 2] = [
    [
        3, 3, 15, 15, 8, 3, 15, 15, 8, 8, 6, 6, 6, 5, 3, 3, 3, 3, 8, 15, 3, 3, 6, 10, 5, 8, 8, 6,
        8, 5, 15, 15, 8, 15, 3, 5, 6, 10, 8, 15, 15, 3, 15, 5, 15, 15, 15, 15, 3, 15, 5, 5, 5, 8,
        5, 10, 5, 10, 8, 13, 15, 12, 3, 3,
    ],
    [
        15, 8, 8, 3, 15, 15, 3, 8, 15, 15, 15, 15, 15, 15, 15, 8, 15, 8, 15, 3, 15, 8, 15, 8, 3,
        15, 6, 10, 15, 15, 10, 8, 15, 3, 15, 10, 10, 8, 9, 10, 6, 15, 8, 15, 3, 6, 6, 8, 15, 3, 15,
        15, 15, 15, 15, 15, 15, 15, 15, 15, 3, 15, 15, 8,
    ],
];

/// For each mode of BC7: parts; bits of the partition, of the rotation, of the swap of
/// indices, of a color, of alpha; one more bit for each end, or for each part; bits of the
/// first and of the second indices.
const BC7_MODES: [[u32; 10]; 8] = [
    [3, 4, 0, 0, 4, 0, 1, 0, 3, 0],
    [2, 6, 0, 0, 6, 0, 0, 1, 3, 0],
    [3, 6, 0, 0, 5, 0, 0, 0, 2, 0],
    [2, 6, 0, 0, 7, 0, 1, 0, 2, 0],
    [1, 0, 2, 1, 5, 6, 0, 0, 2, 3],
    [1, 0, 2, 0, 7, 8, 0, 0, 2, 2],
    [1, 0, 0, 0, 7, 7, 1, 0, 4, 0],
    [2, 6, 0, 0, 5, 5, 1, 0, 2, 0],
];

/// A mode of BC6: bits of the first end, then of each channel of the others.
struct Layout {
    width: u32,
    others: [u32; 3],
    has_two_parts: bool,
    /// The others are written as their distance to the first.
    is_moved: bool,
    /// Where the bits go, in their order: a channel, an end (`w` to `z`), then a bit, or the
    /// lowest one and `+` their number, or the highest one and `-` their number.
    bits: &'static str,
}

const fn two(width: u32, others: [u32; 3], bits: &'static str) -> Layout {
    Layout {
        width,
        others,
        has_two_parts: true,
        is_moved: true,
        bits,
    }
}

const fn one(width: u32, others: u32, bits: &'static str) -> Layout {
    Layout {
        width,
        others: [others; 3],
        has_two_parts: false,
        is_moved: true,
        bits,
    }
}

const BC6_MODES: [Layout; 14] = [
    two(10, [5, 5, 5], "gy4 by4 bz4 rw0+10 gw0+10 bw0+10 rx0+5 gz4 gy0+4 gx0+5 bz0 gz0+4 bx0+5 bz1 by0+4 ry0+5 bz2 rz0+5 bz3"),
    two(7, [6, 6, 6], "gy5 gz4 gz5 rw0+7 bz0 bz1 by4 gw0+7 by5 bz2 gy4 bw0+7 bz3 bz5 bz4 rx0+6 gy0+4 gx0+6 gz0+4 bx0+6 by0+4 ry0+6 rz0+6"),
    two(11, [5, 4, 4], "rw0+10 gw0+10 bw0+10 rx0+5 rw10 gy0+4 gx0+4 gw10 bz0 gz0+4 bx0+4 bw10 bz1 by0+4 ry0+5 bz2 rz0+5 bz3"),
    two(11, [4, 5, 4], "rw0+10 gw0+10 bw0+10 rx0+4 rw10 gz4 gy0+4 gx0+5 gw10 gz0+4 bx0+4 bw10 bz1 by0+4 ry0+4 bz0 bz2 rz0+4 gy4 bz3"),
    two(11, [4, 4, 5], "rw0+10 gw0+10 bw0+10 rx0+4 rw10 by4 gy0+4 gx0+4 gw10 bz0 gz0+4 bx0+5 bw10 by0+4 ry0+4 bz1 bz2 rz0+4 bz4 bz3"),
    two(9, [5, 5, 5], "rw0+9 by4 gw0+9 gy4 bw0+9 bz4 rx0+5 gz4 gy0+4 gx0+5 bz0 gz0+4 bx0+5 bz1 by0+4 ry0+5 bz2 rz0+5 bz3"),
    two(8, [6, 5, 5], "rw0+8 gz4 by4 gw0+8 bz2 gy4 bw0+8 bz3 bz4 rx0+6 gy0+4 gx0+5 bz0 gz0+4 bx0+5 bz1 by0+4 ry0+6 rz0+6"),
    two(8, [5, 6, 5], "rw0+8 bz0 by4 gw0+8 gy5 gy4 bw0+8 gz5 bz4 rx0+5 gz4 gy0+4 gx0+6 gz0+4 bx0+5 bz1 by0+4 ry0+5 bz2 rz0+5 bz3"),
    two(8, [5, 5, 6], "rw0+8 bz1 by4 gw0+8 by5 gy4 bw0+8 bz5 bz4 rx0+5 gz4 gy0+4 gx0+5 bz0 gz0+4 bx0+6 by0+4 ry0+5 bz2 rz0+5 bz3"),
    Layout {
        width: 6,
        others: [6; 3],
        has_two_parts: true,
        is_moved: false,
        bits: "rw0+6 gz4 bz0 bz1 by4 gw0+6 gy5 by5 bz2 gy4 bw0+6 gz5 bz3 bz5 bz4 rx0+6 gy0+4 gx0+6 gz0+4 bx0+6 by0+4 ry0+6 rz0+6",
    },
    Layout {
        width: 10,
        others: [10; 3],
        has_two_parts: false,
        is_moved: false,
        bits: "rw0+10 gw0+10 bw0+10 rx0+10 gx0+10 bx0+10",
    },
    one(11, 9, "rw0+10 gw0+10 bw0+10 rx0+9 rw10 gx0+9 gw10 bx0+9 bw10"),
    one(12, 8, "rw0+10 gw0+10 bw0+10 rx0+8 rw11-2 gx0+8 gw11-2 bx0+8 bw11-2"),
    one(16, 4, "rw0+10 gw0+10 bw0+10 rx0+4 rw15-6 gx0+4 gw15-6 bx0+4 bw15-6"),
];

/// The codes of modes that exist, or that are reserved.
const BC6_CODES: usize = 18;
/// Room for the bits of a mode, in runs.
const BC6_RUNS: usize = 24;

/// End, channel, lowest bit, length, and whether the highest bit comes first.
fn run(text: &str) -> [u32; 5] {
    let mut letters = text.chars();
    let mut index = |names: &str| {
        let letter = letters.next().expect("two letters");
        names.find(letter).expect("a known name") as u32
    };
    let (channel, end) = (index("rgb"), index("wxyz"));
    let number = |text: &str| text.parse::<u32>().expect("a number");
    let place = &text[2..];
    if let Some((low, length)) = place.split_once('+') {
        [end, channel, number(low), number(length), 0]
    } else if let Some((high, length)) = place.split_once('-') {
        let length = number(length);
        [end, channel, number(high) + 1 - length, length, 1]
    } else {
        [end, channel, number(place), 1, 0]
    }
}

/// All of them, as the shader reads them.
pub fn words() -> Vec<u32> {
    let mut words: Vec<u32> = TWO_PARTS.iter().map(|&parts| parts.into()).collect();
    words.extend(THREE_PARTS);
    words.extend((0..64).map(|index| {
        ANCHORS_OF_TWO[index] | ANCHORS_OF_THREE[0][index] << 4 | ANCHORS_OF_THREE[1][index] << 8
    }));
    for [parts, partition, rotation, swap, color, alpha, own, shared, first, second] in BC7_MODES {
        words.push(
            parts
                | partition << 4
                | rotation << 8
                | swap << 12
                | color << 16
                | alpha << 20
                | own << 24
                | shared << 25,
        );
        words.push(first | second << 4);
    }
    let start = words.len();
    for layout in &BC6_MODES {
        let next = words.len() + 1 + BC6_RUNS;
        let [red, green, blue] = layout.others;
        words.push(
            layout.width
                | red << 5
                | green << 10
                | blue << 15
                | u32::from(layout.has_two_parts) << 20
                | u32::from(layout.is_moved) << 21,
        );
        words.extend(layout.bits.split(' ').map(run).map(
            |[end, channel, low, length, is_reversed]| {
                end | channel << 2 | low << 4 | length << 8 | is_reversed << 12
            },
        ));
        words.resize(next, 0);
    }
    words.resize(start + BC6_CODES * (1 + BC6_RUNS), 0);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bit_of_a_bc6_block_has_one_place() {
        for (index, layout) in BC6_MODES.iter().enumerate() {
            let mut seen = [[0u32; 3]; 4];
            let mut length = if index < 2 { 2 } else { 5 };
            for [end, channel, low, count, _] in layout.bits.split(' ').map(run) {
                let bits = ((1 << count) - 1) << low;
                let place = &mut seen[end as usize][channel as usize];
                assert_eq!(*place & bits, 0, "mode {index}");
                *place |= bits;
                length += count;
            }
            let ends = if layout.has_two_parts { 4 } else { 2 };
            assert_eq!(length, if ends == 4 { 77 } else { 65 }, "mode {index}");
            for (end, channels) in seen.iter().enumerate().take(ends) {
                for (channel, &bits) in channels.iter().enumerate() {
                    let width = if end == 0 {
                        layout.width
                    } else {
                        layout.others[channel]
                    };
                    assert_eq!(bits, (1 << width) - 1, "mode {index}");
                }
            }
        }
    }

    #[test]
    fn a_short_index_belongs_to_its_part() {
        for index in 0..64 {
            let two = |pixel: u32| TWO_PARTS[index] >> pixel & 1;
            let three = |pixel: u32| THREE_PARTS[index] >> (2 * pixel) & 3;
            assert_eq!((two(0), two(ANCHORS_OF_TWO[index])), (0, 1), "{index}");
            assert_eq!(three(0), 0, "{index}");
            assert_eq!(three(ANCHORS_OF_THREE[0][index]), 1, "{index}");
            assert_eq!(three(ANCHORS_OF_THREE[1][index]), 2, "{index}");
        }
    }

    #[test]
    fn a_bc7_block_is_full() {
        for (mode, [parts, partition, rotation, swap, color, alpha, own, shared, one, two]) in
            BC7_MODES.into_iter().enumerate()
        {
            let ends = 2 * parts * (3 * color + alpha + own) + parts * shared;
            let indices = 16 * one - parts + if two > 0 { 16 * two - 1 } else { 0 };
            let start = mode as u32 + 1 + partition + rotation + swap;
            assert_eq!(start + ends + indices, 128, "mode {mode}");
        }
    }

    #[test]
    fn the_shader_finds_each_table() {
        let source = include_str!("../shaders/decode.wgsl");
        let size = words().len();
        for (name, place) in [
            ("TWO_PARTS", 0),
            ("THREE_PARTS", 64),
            ("ANCHORS", 128),
            ("BC7_MODES", 192),
            ("BC6_MODES", 208),
            ("BC6_RUNS", BC6_RUNS),
            ("JOBS", crate::decoder::JOBS),
        ] {
            assert!(source.contains(&format!("const {name} = {place}u;")));
        }
        assert_eq!(size, 208 + BC6_CODES * (1 + BC6_RUNS));
        assert!(size <= crate::decoder::JOBS);
    }
}

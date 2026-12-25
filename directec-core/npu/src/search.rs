// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

pub const STRIDE: usize = 4;
pub const AROUND: [[u32; 3]; 3] = [[1, 2, 1], [2, 4, 2], [1, 2, 1]];
pub const ALL_AROUND: u32 = 16;
pub const MOST: u32 = 64;

pub struct Pass {
    pub stride: usize,
    pub before: usize,
    pub after: usize,
}

pub const PASSES: [Pass; 3] = [
    Pass {
        stride: 2,
        before: 1,
        after: 0,
    },
    Pass {
        stride: 2,
        before: 0,
        after: 1,
    },
    Pass {
        stride: 1,
        before: 1,
        after: 1,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: usize,
    pub height: usize,
}

impl Size {
    pub fn texels(self) -> usize {
        self.width * self.height
    }

    pub fn blocks(self) -> Self {
        Self {
            width: self.width / STRIDE,
            height: self.height / STRIDE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Search {
    pub size: Size,
    pub reach: usize,
}

impl Search {
    pub fn side(self) -> usize {
        2 * self.reach + 1
    }

    pub fn choices(self) -> usize {
        self.side() * self.side()
    }

    pub fn displacement(self, choice: usize) -> (i32, i32) {
        let of = |place: usize| place as i32 - self.reach as i32;
        (of(choice / self.side()), of(choice % self.side()))
    }
}

fn mean((size, values): (Size, Vec<u32>), pass: &Pass) -> (Size, Vec<u32>) {
    let small = Size {
        width: size.width / pass.stride,
        height: size.height / pass.stride,
    };
    let mut means = Vec::with_capacity(small.texels());
    for row in 0..small.height {
        for column in 0..small.width {
            let mut sum = 0;
            for (weights, v) in AROUND.iter().zip(row * pass.stride..) {
                for (weight, u) in weights.iter().zip(column * pass.stride..) {
                    let is_inside = (pass.before..size.width + pass.before).contains(&u)
                        && (pass.before..size.height + pass.before).contains(&v);
                    if is_inside {
                        sum += weight * values[(v - pass.before) * size.width + u - pass.before];
                    }
                }
            }
            means.push((sum + ALL_AROUND / 2) / ALL_AROUND);
        }
    }
    (small, means)
}

pub fn costs(search: Search, here: &[u8], there: &[u8]) -> Vec<u8> {
    let (size, choices) = (search.size, search.choices());
    let mut costs = vec![0; size.blocks().texels() * choices];
    for choice in 0..choices {
        let (x, y) = search.displacement(choice);
        let gaps = here.iter().enumerate().map(|(place, &here)| {
            let column = (place % size.width) as i32 + x;
            let row = (place / size.width) as i32 + y;
            let is_inside =
                (0..size.width as i32).contains(&column) && (0..size.height as i32).contains(&row);
            let there = match is_inside {
                true => there[row as usize * size.width + column as usize],
                false => 0,
            };
            u32::from(here.abs_diff(there)).min(MOST) * 255 / MOST
        });
        let (_, means) = PASSES.iter().fold((size, gaps.collect()), mean);
        for (block, mean) in costs.chunks_exact_mut(choices).zip(means) {
            block[choice] = mean as u8;
        }
    }
    costs
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::search::{self, Search, Size, STRIDE};

pub const FLOWS: [f32; 3] = [0.2, 0.6, 0.8];

const LARGEST: f32 = 480.0;
const MULTIPLE: usize = 16;
const LEVELS: [(usize, usize); 3] = [(4, 8), (2, 3), (1, 3)];
const FAR: f32 = 3.0;

pub trait Engine {
    fn costs(&mut self, level: usize, here: &[u8], there: &[u8]) -> Result<Vec<u8>, String>;
}

pub struct Reference(pub [Search; 3]);

impl Engine for Reference {
    fn costs(&mut self, level: usize, here: &[u8], there: &[u8]) -> Result<Vec<u8>, String> {
        Ok(search::costs(self.0[level], here, there))
    }
}

pub fn size_for(width: u32, height: u32, flow: f32) -> Size {
    let texels = LARGEST * flow.clamp(0.2, 1.0) / width.max(height).max(1) as f32;
    let fit = |side: u32| {
        let side = (side as f32 * texels).round() as usize;
        side.next_multiple_of(MULTIPLE).max(3 * MULTIPLE)
    };
    Size {
        width: fit(width),
        height: fit(height),
    }
}

pub fn searches(size: Size) -> [Search; 3] {
    LEVELS.map(|(smaller, reach)| Search {
        size: Size {
            width: size.width / smaller,
            height: size.height / smaller,
        },
        reach,
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Motion {
    pub x: f32,
    pub y: f32,
    pub cost: f32,
}

fn half(size: Size, luma: &[u8]) -> Vec<u8> {
    let mut small = Vec::with_capacity(size.texels() / 4);
    for rows in luma.chunks_exact(2 * size.width) {
        let (above, below) = rows.split_at(size.width);
        for (a, b) in above.chunks_exact(2).zip(below.chunks_exact(2)) {
            let sum = [a[0], a[1], b[0], b[1]].map(u32::from).iter().sum::<u32>();
            small.push(((sum + 2) / 4) as u8);
        }
    }
    small
}

fn median(blocks: Size, motions: &[Motion]) -> Vec<Motion> {
    let (last_column, last_row) = (blocks.width - 1, blocks.height - 1);
    let mut kept = Vec::with_capacity(motions.len());
    for row in 0..blocks.height {
        let rows = [row.saturating_sub(1), row, (row + 1).min(last_row)];
        for column in 0..blocks.width {
            let columns = [
                column.saturating_sub(1),
                column,
                (column + 1).min(last_column),
            ];
            let place = |index: usize| rows[index / 3] * blocks.width + columns[index % 3];
            let places: [usize; 9] = std::array::from_fn(place);
            let x = places.map(|place| motions[place].x);
            let y = places.map(|place| motions[place].y);
            let far = |index: usize| -> f32 {
                let (left, top) = (x[index], y[index]);
                let far = |(x, y): (&f32, &f32)| (x - left).abs() + (y - top).abs();
                x.iter().zip(&y).map(far).sum()
            };
            let mut least = (far(4), 4);
            for index in [0, 1, 2, 3, 5, 6, 7, 8] {
                let far = far(index);
                if far < least.0 {
                    least = (far, index);
                }
            }
            kept.push(motions[places[least.1]]);
        }
    }
    kept
}

fn enlarge(blocks: Size, motions: &[Motion]) -> Vec<Motion> {
    let rows = motions.chunks_exact(blocks.width);
    rows.flat_map(|row| [row, row])
        .flat_map(|row| row.iter().flat_map(|motion| [motion; 2]))
        .map(|motion| Motion {
            x: 2.0 * motion.x,
            y: 2.0 * motion.y,
            cost: motion.cost,
        })
        .collect()
}

fn moved(size: Size, there: &[u8], expected: &[Motion]) -> Vec<u8> {
    let blocks = size.blocks();
    let last = (size.width as i32 - 1, size.height as i32 - 1);
    let mut moved = vec![0; there.len()];
    let (blocks_of, rows) = (
        expected.chunks_exact(blocks.width),
        moved.chunks_exact_mut(size.width),
    );
    let rows = rows
        .enumerate()
        .zip(blocks_of.flat_map(|row| [row; STRIDE]));
    for ((row, texels), motions) in rows {
        for (block, (texels, motion)) in texels.chunks_exact_mut(STRIDE).zip(motions).enumerate() {
            let left = (block * STRIDE) as i32 + motion.x as i32;
            let top = (row as i32 + motion.y as i32).clamp(0, last.1) as usize;
            let line = &there[top * size.width..][..size.width];
            let whole = usize::try_from(left)
                .ok()
                .and_then(|left| line.get(left..left + STRIDE));
            match whole {
                Some(whole) => texels.copy_from_slice(whole),
                None => {
                    for (texel, column) in texels.iter_mut().zip(left..) {
                        *texel = line[column.clamp(0, last.0) as usize];
                    }
                }
            }
        }
    }
    moved
}

fn between(before: f32, best: f32, after: f32) -> f32 {
    match best > 0.0 && before.max(after) > best {
        true => 0.5 * (before - after) / (before.max(after) - best),
        false => 0.0,
    }
}

fn best(search: Search, costs: &[u8], expected: &[Motion], is_last: bool) -> Vec<Motion> {
    let (side, reach) = (search.side(), search.reach);
    let penalties: Vec<u16> = (0..search.choices())
        .map(|choice| {
            let (x, y) = search.displacement(choice);
            (FAR * (x as f32).hypot(y as f32)).round() as u16
        })
        .collect();
    let mut sums = vec![0u16; search.choices()];
    let blocks = costs.chunks_exact(search.choices()).zip(expected);
    blocks
        .map(|(costs, expected)| {
            for (sum, (&cost, &penalty)) in sums.iter_mut().zip(costs.iter().zip(&penalties)) {
                *sum = 4 * u16::from(cost) + penalty;
            }
            let least = sums.iter().copied().min().unwrap_or(0);
            let choice = sums.iter().position(|&sum| sum == least).unwrap_or(0);
            let (x, y) = search.displacement(choice);
            let cost = |choice: usize| f32::from(costs[choice]);
            let finer = |place: i32, step: usize| {
                let has_both = is_last && place.unsigned_abs() < reach as u32;
                match has_both {
                    true => between(cost(choice - step), cost(choice), cost(choice + step)),
                    false => 0.0,
                }
            };
            Motion {
                x: expected.x.trunc() + x as f32 + finer(x, side),
                y: expected.y.trunc() + y as f32 + finer(y, 1),
                cost: cost(choice) / 255.0,
            }
        })
        .collect()
}

pub fn follow(
    engine: &mut dyn Engine,
    searches: &[Search; 3],
    here: &[u8],
    there: &[u8],
) -> Result<Vec<Motion>, String> {
    let sizes = searches.map(|search| search.size);
    let middle = [half(sizes[2], here), half(sizes[2], there)];
    let small = [half(sizes[1], &middle[0]), half(sizes[1], &middle[1])];
    let lumas: [[&[u8]; 2]; 3] = [
        [&small[0], &small[1]],
        [&middle[0], &middle[1]],
        [here, there],
    ];
    let mut motions = vec![Motion::default(); sizes[0].blocks().texels()];
    for (level, (&search, [here, there])) in searches.iter().zip(lumas).enumerate() {
        if level > 0 {
            let blocks = sizes[level - 1].blocks();
            motions = enlarge(blocks, &median(blocks, &motions));
        }
        let moved = moved(search.size, there, &motions);
        let costs = engine.costs(level, here, &moved)?;
        motions = best(search, &costs, &motions, level == searches.len() - 1);
    }
    Ok(median(sizes[2].blocks(), &motions))
}

pub fn predict(
    engine: &mut dyn Engine,
    searches: &[Search; 3],
    before: &[u8],
    last: &[u8],
) -> Result<Vec<Motion>, String> {
    let mut motions = follow(engine, searches, last, before)?;
    for motion in &mut motions {
        (motion.x, motion.y) = (-motion.x, -motion.y);
    }
    Ok(motions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(size: Size, (left, top): (f64, f64)) -> Vec<u8> {
        let value = |x: f64, y: f64| {
            let wave = (x * 0.13 + (y * 0.07).sin() * 3.0).sin()
                + (y * 0.11 + (x * 0.05).cos() * 4.0).sin()
                + 0.5 * (x * 0.043 + y * 0.031).sin()
                + 0.5 * ((x * 0.41).sin() * (y * 0.37).cos());
            ((wave + 3.0) * 42.0) as u8
        };
        let rows = 0..size.height;
        rows.flat_map(|y| (0..size.width).map(move |x| value(x as f64 - left, y as f64 - top)))
            .collect()
    }

    #[test]
    fn images_get_a_size_that_can_be_halved() {
        let size = |width, height| Size { width, height };
        assert_eq!(size_for(1280, 720, 0.6), size(288, 176));
        assert_eq!(size_for(1920, 1080, 0.6), size(288, 176));
        assert_eq!(size_for(1280, 720, 0.2), size(96, 64));
        assert_eq!(size_for(1280, 720, 0.8), size(384, 224));
        assert_eq!(size_for(720, 1280, 0.6), size(176, 288));
        assert_eq!(size_for(0, 0, 9.0), size(48, 48));
        for search in searches(size_for(2560, 1080, 1.0)) {
            assert_eq!((search.size.width % 4, search.size.height % 4), (0, 0));
        }
    }

    #[test]
    fn a_picture_that_moves_is_followed() {
        let size = size_for(1280, 720, 0.6);
        let searches = searches(size);
        let still = picture(size, (0.0, 0.0));
        for (x, y) in [(0.0, 0.0), (3.5, -2.25), (-26.0, 9.0), (27.0, 15.5)] {
            let new = picture(size, (x, y));
            let found = follow(&mut Reference(searches), &searches, &still, &new).unwrap();
            let blocks = size.blocks();
            let (mut good, mut all) = (0, 0);
            for row in 10..blocks.height - 10 {
                for column in 10..blocks.width - 10 {
                    let one = found[row * blocks.width + column];
                    all += 1;
                    good += usize::from((one.x - x as f32).hypot(one.y - y as f32) < 1.0);
                }
            }
            assert!(good * 100 >= all * 85, "{x} {y}: {good} of {all}");
        }
    }

    #[test]
    fn nothing_moves_in_a_plain_picture() {
        let size = size_for(640, 360, 0.6);
        let searches = searches(size);
        let plain = vec![90; size.texels()];
        let found = follow(&mut Reference(searches), &searches, &plain, &plain).unwrap();
        assert_eq!(found.len(), size.blocks().texels());
        assert!(found.iter().all(|one| *one == Motion::default()));
    }
}

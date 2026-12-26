// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::resources::{Resources, Shared, Target};
use crate::{Followed, Result};
use ash::vk;
use directec_npu::{Motion, Size};

const STRIDE: f32 = directec_npu::search::STRIDE as f32;
const LUMA: vk::Format = vk::Format::R8_UNORM;

pub struct Guide {
    pub size: Size,
    pixels: (f32, f32),
    pub luma: Target,
    image: vk::Image,
    pub pipeline: vk::Pipeline,
    lumas: Vec<Shared>,
    motions: Vec<Shared>,
    motion: vk::Image,
    pub view: vk::ImageView,
    pub is_light: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Luma {
    bytes: *const u8,
    count: usize,
}

unsafe impl Send for Luma {}

impl Luma {
    pub unsafe fn read(&self) -> Vec<u8> {
        unsafe { std::slice::from_raw_parts(self.bytes, self.count) }.to_vec()
    }
}

fn extent(size: Size) -> vk::Extent2D {
    vk::Extent2D {
        width: size.width as u32,
        height: size.height as u32,
    }
}

impl Guide {
    pub fn new(
        all: &mut Resources,
        followed: Followed,
        turns: usize,
        game: vk::Extent2D,
        code: &[u32],
    ) -> Result<Self> {
        let size = followed.size;
        let pass = all.render_pass(LUMA, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)?;
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT
            | vk::ImageUsageFlags::SAMPLED
            | vk::ImageUsageFlags::TRANSFER_SRC;
        let image = all.bare_image(LUMA, extent(size), usage)?;
        let view = all.view(image, LUMA)?;
        let luma = all.target(pass, view, extent(size))?;
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
        let motion = all.bare_image(crate::MOTION, extent(size.blocks()), usage)?;
        let (from, to) = (
            vk::BufferUsageFlags::TRANSFER_SRC,
            vk::BufferUsageFlags::TRANSFER_DST,
        );
        let bytes = size.blocks().texels() * size_of::<[u16; 4]>();
        Ok(Self {
            size,
            pixels: (
                game.width as f32 / size.width as f32,
                game.height as f32 / size.height as f32,
            ),
            luma,
            image,
            pipeline: all.pipeline(pass, code)?,
            lumas: (0..turns)
                .map(|_| all.shared(size.texels(), to))
                .collect::<Result<_>>()?,
            motions: (0..turns)
                .map(|_| all.shared(bytes, from))
                .collect::<Result<_>>()?,
            motion,
            view: all.view(motion, crate::MOTION)?,
            is_light: followed.is_light,
        })
    }

    pub fn reach(&self, level: vk::Extent2D, blocks: f32) -> f32 {
        blocks * level.width as f32 / self.size.blocks().width as f32
    }

    pub fn luma(&self, turn: usize) -> Luma {
        Luma {
            bytes: self.lumas[turn].bytes,
            count: self.size.texels(),
        }
    }

    pub unsafe fn give(&self, all: &Resources, commands: vk::CommandBuffer, turn: usize) {
        let buffer = self.lumas[turn].buffer;
        unsafe { all.hand_over(commands, self.image, extent(self.size), buffer) }
    }

    pub unsafe fn take(
        &self,
        all: &Resources,
        commands: vk::CommandBuffer,
        turn: usize,
        motions: &[Motion],
    ) {
        let blocks = self.size.blocks();
        assert_eq!(motions.len(), blocks.texels());
        let shared = &self.motions[turn];
        for (place, motion) in half_way(blocks, motions).into_iter().enumerate() {
            let (x, y) = (motion.x * self.pixels.0, motion.y * self.pixels.1);
            let texel = [x, y, motion.cost, 0.0].map(short);
            unsafe { shared.bytes.cast::<[u16; 4]>().add(place).write(texel) };
        }
        unsafe { all.receive(commands, self.motion, extent(blocks), shared.buffer) }
    }
}

fn half_way(blocks: Size, motions: &[Motion]) -> Vec<Motion> {
    let (width, height) = (blocks.width as f32, blocks.height as f32);
    let mut found = motions.to_vec();
    let mut taken = vec![false; motions.len()];
    for (place, motion) in motions.iter().enumerate() {
        let (column, row) = (place % blocks.width, place / blocks.width);
        let x = (column as f32 + 0.5 * motion.x / STRIDE).round();
        let y = (row as f32 + 0.5 * motion.y / STRIDE).round();
        if !(0.0..width).contains(&x) || !(0.0..height).contains(&y) {
            continue;
        }
        let there = y as usize * blocks.width + x as usize;
        let other = found[there];
        let far = |one: &Motion| one.x.hypot(one.y);
        let is_surer = (motion.cost, far(&other)) < (other.cost, far(motion));
        if !taken[there] || is_surer {
            found[there] = *motion;
            taken[there] = true;
        }
    }
    found
}

fn short(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = (bits >> 16) as u16 & 0x8000;
    let exponent = (bits >> 23 & 0xff) as i32 - 127 + 15;
    match exponent {
        ..=0 => sign,
        31.. => sign | 0x7bff,
        _ => sign | (exponent as u16) << 10 | (bits >> 13) as u16 & 0x3ff,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_those_of_graphics_chips() {
        let known = [0.0, 1.0, -2.0, 0.5, 65504.0, 1e9, 1e-9, -37.25];
        let expected = [0, 0x3c00, 0xc000, 0x3800, 0x7bff, 0x7bff, 0, 0xd0a8];
        assert_eq!(known.map(short), expected);
    }

    #[test]
    fn motions_are_those_of_the_image_to_draw() {
        let blocks = Size {
            width: 20,
            height: 10,
        };
        let motions: Vec<_> = (0..blocks.texels())
            .map(|place| Motion {
                x: if place % 20 < 10 { 16.0 } else { 0.0 },
                ..Default::default()
            })
            .collect();
        let found = half_way(blocks, &motions);
        assert_eq!([2, 11, 13].map(|place| found[place].x), [16.0, 16.0, 0.0]);
    }
}

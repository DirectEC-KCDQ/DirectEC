// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod enlarge;
mod resources;

use ash::vk;
pub use enlarge::{Enlarger, Enlarging};
use resources::{Resources, Target};

mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

type Result<T> = std::result::Result<T, vk::Result>;

pub const SMALLEST: u32 = 64;
const LEVELS: usize = 6;
const FINEST: usize = 1;
const LUMA: vk::Format = vk::Format::R8G8B8A8_UNORM;
const MOTION: vk::Format = vk::Format::R16G16B16A16_SFLOAT;

pub const INPUT: vk::ImageUsageFlags = vk::ImageUsageFlags::SAMPLED;
pub const OUTPUT: vk::ImageUsageFlags = vk::ImageUsageFlags::COLOR_ATTACHMENT;

pub struct Setup<'a> {
    pub format: vk::Format,
    pub size: vk::Extent2D,
    pub inputs: &'a [vk::Image],
    pub outputs: &'a [vk::Image],
    pub idle: vk::ImageLayout,
}

struct Side {
    copy: Target,
    lumas: Vec<Target>,
    reduce: Vec<vk::DescriptorSet>,
    search: Vec<vk::DescriptorSet>,
    scene: vk::DescriptorSet,
    blend: vk::DescriptorSet,
}

struct Pipelines {
    copy: vk::Pipeline,
    luma: vk::Pipeline,
    reduce: vk::Pipeline,
    motion: vk::Pipeline,
    scene: vk::Pipeline,
    blend: vk::Pipeline,
}

pub struct Generator {
    resources: Resources,
    size: vk::Extent2D,
    idle: vk::ImageLayout,
    inputs: Vec<(vk::Image, vk::DescriptorSet)>,
    outputs: Vec<Target>,
    sides: [Side; 2],
    motions: Vec<Target>,
    scene: Target,
    pipelines: Pipelines,
    last: usize,
    has_last: bool,
}

fn levels(size: vk::Extent2D) -> Vec<vk::Extent2D> {
    (1..=LEVELS as u32)
        .map(|level| vk::Extent2D {
            width: size.width.div_ceil(1 << level),
            height: size.height.div_ceil(1 << level),
        })
        .enumerate()
        .take_while(|&(index, size)| index <= FINEST || size.width.min(size.height) >= 8)
        .map(|(_, size)| size)
        .collect()
}

impl Generator {
    pub unsafe fn new(
        device: &ash::Device,
        memory: vk::PhysicalDeviceMemoryProperties,
        setup: &Setup<'_>,
    ) -> Result<Self> {
        let Setup { format, size, .. } = *setup;
        if size.width.min(size.height) < SMALLEST {
            return Err(vk::Result::ERROR_FEATURE_NOT_PRESENT);
        }
        let read = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let sizes = levels(size);
        let count = sizes.len();
        let sets = setup.inputs.len() + 2 * (count + (count - FINEST) + 2);
        let mut all = unsafe { Resources::new(device, memory, sets as u32, CONSTANTS)? };

        let color_pass = all.render_pass(format, read)?;
        let luma_pass = all.render_pass(LUMA, read)?;
        let motion_pass = all.render_pass(MOTION, read)?;
        let output_pass = all.render_pass(format, setup.idle)?;
        let pipelines = Pipelines {
            copy: all.pipeline(color_pass, shaders::COPY)?,
            luma: all.pipeline(luma_pass, shaders::LUMA)?,
            reduce: all.pipeline(luma_pass, shaders::REDUCE)?,
            motion: all.pipeline(motion_pass, shaders::MOTION)?,
            scene: all.pipeline(motion_pass, shaders::SCENE)?,
            blend: all.pipeline(output_pass, shaders::BLEND)?,
        };

        let mut motion_views = Vec::new();
        let mut motions = Vec::new();
        for &size in sizes[FINEST..].iter().rev() {
            let view = all.image(MOTION, size)?;
            motion_views.push(view);
            motions.push(all.target(motion_pass, view, size)?);
        }
        let single = vk::Extent2D {
            width: 1,
            height: 1,
        };
        let scene_view = all.image(MOTION, single)?;
        let scene = all.target(motion_pass, scene_view, single)?;
        let mut views: [Vec<vk::ImageView>; 2] = Default::default();
        let mut targets: [Vec<Target>; 2] = Default::default();
        for (views, targets) in views.iter_mut().zip(&mut targets) {
            let view = all.image(format, size)?;
            views.push(view);
            targets.push(all.target(color_pass, view, size)?);
            for &size in &sizes {
                let view = all.image(LUMA, size)?;
                views.push(view);
                targets.push(all.target(luma_pass, view, size)?);
            }
        }
        let mut side = |now: usize| -> Result<Side> {
            let (new, old) = (&views[now], &views[1 - now]);
            let reduce = (new[..count].iter())
                .map(|&view| all.set([view; 4]))
                .collect::<Result<_>>()?;
            let search = (0..motion_views.len())
                .map(|step| {
                    let level = count - step;
                    let seed = motion_views[step.saturating_sub(1)];
                    all.set([old[level], new[level], seed, seed])
                })
                .collect::<Result<_>>()?;
            let finest = motion_views[motion_views.len() - 1];
            Ok(Side {
                copy: targets[now][0],
                lumas: targets[now][1..].to_vec(),
                reduce,
                search,
                scene: all.set([old[1 + FINEST], new[1 + FINEST], finest, finest])?,
                blend: all.set([old[0], new[0], finest, scene_view])?,
            })
        };
        let sides = [side(0)?, side(1)?];

        let inputs = (setup.inputs.iter())
            .map(|&image| {
                let view = all.view(image, format)?;
                Ok((image, all.set([view; 4])?))
            })
            .collect::<Result<_>>()?;
        let outputs = (setup.outputs.iter())
            .map(|&image| {
                let view = all.view(image, format)?;
                all.target(output_pass, view, size)
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            resources: all,
            size,
            idle: setup.idle,
            inputs,
            outputs,
            sides,
            motions,
            scene,
            pipelines,
            last: 0,
            has_last: false,
        })
    }

    pub fn is_ready(&self) -> bool {
        self.has_last
    }

    pub unsafe fn record(
        &mut self,
        commands: vk::CommandBuffer,
        input: usize,
        wanted: &[(usize, f32)],
    ) {
        let now = 1 - self.last;
        let side = &self.sides[now];
        let (image, set) = self.inputs[input];
        unsafe {
            self.resources.lend(commands, image, self.idle);
            self.draw(commands, side.copy, self.pipelines.copy, set, 0.0, false);
            self.resources.take_back(commands, image, self.idle);
            for (index, (&target, &set)) in side.lumas.iter().zip(&side.reduce).enumerate() {
                let pipeline = match index {
                    0 => self.pipelines.luma,
                    _ => self.pipelines.reduce,
                };
                self.draw(commands, target, pipeline, set, 0.0, false);
            }
            for &(output, time) in wanted.iter().filter(|_| self.has_last) {
                for (step, (&target, &set)) in self.motions.iter().zip(&side.search).enumerate() {
                    self.draw(commands, target, self.pipelines.motion, set, time, step > 0);
                }
                let pipeline = self.pipelines.scene;
                self.draw(commands, self.scene, pipeline, side.scene, time, true);
                let target = self.outputs[output];
                self.draw(
                    commands,
                    target,
                    self.pipelines.blend,
                    side.blend,
                    time,
                    true,
                );
            }
        }
        self.last = now;
        self.has_last = true;
    }

    unsafe fn draw(
        &self,
        commands: vk::CommandBuffer,
        target: Target,
        pipeline: vk::Pipeline,
        set: vk::DescriptorSet,
        time: f32,
        is_seeded: bool,
    ) {
        let constants: [f32; CONSTANTS as usize / 4] = [
            1.0 / target.size.width as f32,
            1.0 / target.size.height as f32,
            1.0 / self.size.width as f32,
            1.0 / self.size.height as f32,
            time,
            f32::from(u8::from(is_seeded)),
        ];
        unsafe { (self.resources).draw(commands, target, pipeline, set, &constants) }
    }
}

const CONSTANTS: u32 = 24;

#[cfg(test)]
mod tests {
    use super::*;

    fn size(width: u32, height: u32) -> vk::Extent2D {
        vk::Extent2D { width, height }
    }

    #[test]
    fn the_search_starts_from_a_few_pixels() {
        let found = levels(size(1920, 1080));
        assert_eq!(found[0], size(960, 540));
        assert_eq!(found[5], size(30, 17));
        assert_eq!(
            levels(size(64, 64)),
            [size(32, 32), size(16, 16), size(8, 8)]
        );
        assert_eq!(levels(size(4000, 64)).len(), 3);
    }
}

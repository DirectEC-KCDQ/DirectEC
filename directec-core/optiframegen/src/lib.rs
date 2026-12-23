// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Opti'FrameGen: draws images between those of a game.
//!
//! An image is generated for the very moment the screen will show it, whatever the
//! rhythm of the game. Only images are read, so any game works, and only fragment shaders
//! of Vulkan 1.0 are used, so any driver does.
//!
//! The motion is searched from the coarsest version of the images to finer ones, then
//! both images are followed along it. See `shaders/`.

mod resources;

use ash::vk;
use resources::{Resources, Target, WHOLE};

mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

type Result<T> = std::result::Result<T, vk::Result>;

/// Below this, in pixels, there is nothing to search.
pub const SMALLEST: u32 = 64;
/// The first level has half the size of the image.
const LEVELS: usize = 6;
/// The level where the search ends.
const FINEST: usize = 1;
const LUMA: vk::Format = vk::Format::R8G8B8A8_UNORM;
const MOTION: vk::Format = vk::Format::R16G16B16A16_SFLOAT;

/// What images of this format must allow, those of the game and those to draw.
pub const INPUT: vk::ImageUsageFlags = vk::ImageUsageFlags::SAMPLED;
pub const OUTPUT: vk::ImageUsageFlags = vk::ImageUsageFlags::COLOR_ATTACHMENT;

/// The images to work with.
pub struct Setup<'a> {
    pub format: vk::Format,
    pub size: vk::Extent2D,
    /// Those of the game, with [`INPUT`].
    pub inputs: &'a [vk::Image],
    /// Those to draw, with [`OUTPUT`].
    pub outputs: &'a [vk::Image],
    /// The layout in which inputs are given, and inputs and outputs given back.
    pub idle: vk::ImageLayout,
}

/// What one of the two last images of the game became, and what it takes to compare it
/// with the other one.
struct Side {
    copy: Target,
    lumas: Vec<Target>,
    /// Reads the copy, then each luma but the last.
    reduce: Vec<vk::DescriptorSet>,
    /// Coarsest first, when this image is the new one.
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
    /// Coarsest first.
    motions: Vec<Target>,
    scene: Target,
    pipelines: Pipelines,
    /// Which side has the last image.
    last: usize,
    has_last: bool,
}

/// Sizes of the levels.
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
    /// # Safety
    /// The images must be those of `device`, as [`Setup`] says, with a single layer, and
    /// outlive the result. So must the device.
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
        // SAFETY: according to the caller.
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
        // The copy, then the lumas, of each side.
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
                    // The first of `views` is the copy.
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

    /// Whether there is an image to start from.
    pub fn is_ready(&self) -> bool {
        self.has_last
    }

    /// Reads the new image `input` of the game, and draws those of `wanted` between the
    /// previous one and it. Each is an output, and its time from 0, the previous image, to
    /// 1, the new one.
    ///
    /// # Safety
    /// `commands` must be recording for a queue with graphics, and be submitted in the
    /// order of the calls. Nobody else may use the images meanwhile.
    pub unsafe fn record(
        &mut self,
        commands: vk::CommandBuffer,
        input: usize,
        wanted: &[(usize, f32)],
    ) {
        let now = 1 - self.last;
        let side = &self.sides[now];
        let (image, set) = self.inputs[input];
        let read = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        // SAFETY: according to the caller.
        unsafe {
            self.turn(commands, image, self.idle, read);
            self.draw(commands, side.copy, self.pipelines.copy, set, 0.0, false);
            self.turn(commands, image, read, self.idle);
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

    /// # Safety
    /// That of [`Self::record`].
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
        // SAFETY: according to the caller.
        unsafe { (self.resources).draw(commands, target, pipeline, set, &constants) }
    }

    /// Changes the layout of an image of the game, around the moment it is read.
    ///
    /// # Safety
    /// That of [`Self::record`].
    unsafe fn turn(
        &self,
        commands: vk::CommandBuffer,
        image: vk::Image,
        from: vk::ImageLayout,
        to: vk::ImageLayout,
    ) {
        let read = vk::AccessFlags::SHADER_READ;
        let is_given = from == self.idle;
        let barrier = vk::ImageMemoryBarrier::default()
            .image(image)
            .old_layout(from)
            .new_layout(to)
            .src_access_mask(match is_given {
                true => vk::AccessFlags::MEMORY_WRITE,
                false => vk::AccessFlags::empty(),
            })
            .dst_access_mask(if is_given {
                read
            } else {
                vk::AccessFlags::empty()
            })
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .subresource_range(WHOLE);
        let everything = vk::PipelineStageFlags::ALL_COMMANDS;
        let shader = vk::PipelineStageFlags::FRAGMENT_SHADER;
        let (before, after) = match is_given {
            true => (everything, shader),
            false => (shader, everything),
        };
        // SAFETY: according to the caller.
        unsafe {
            self.resources.device.cmd_pipeline_barrier(
                commands,
                before,
                after,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier],
            );
        }
    }
}

/// Size of `Pass` in `shaders/common.wgsl`.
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
        // Small images have fewer levels, but always one to search and one to seed it.
        assert_eq!(
            levels(size(64, 64)),
            [size(32, 32), size(16, 16), size(8, 8)]
        );
        assert_eq!(levels(size(4000, 64)).len(), 3);
    }
}

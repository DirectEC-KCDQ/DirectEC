// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod guide;
mod resources;

use ash::vk;
pub use directec_npu::{Motion, Size};
use guide::Guide;
pub use guide::Luma;
use resources::{Resources, Target};

mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

type Result<T> = std::result::Result<T, vk::Result>;

pub const SMALLEST: u32 = 64;
const LEVELS: usize = 6;
const FINEST: usize = 0;
const BLOCKS: usize = 1;
const STRIDE: u32 = 4;
const AROUND: f32 = 2.0;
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
    pub followed: &'a [Followed],
    pub turns: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct Followed {
    pub size: Size,
    pub is_light: bool,
}

#[derive(Default)]
pub struct Turn<'a> {
    pub index: usize,
    pub follow: Option<usize>,
    pub motions: Option<&'a [Motion]>,
}

struct Side {
    copy: Target,
    lumas: Vec<Target>,
    reduce: Vec<vk::DescriptorSet>,
    search: Vec<vk::DescriptorSet>,
    scene: vk::DescriptorSet,
    blend: vk::DescriptorSet,
    guided: Vec<Guided>,
}

struct Guided {
    luma: vk::DescriptorSet,
    passes: Vec<(usize, vk::DescriptorSet, f32)>,
    scene: vk::DescriptorSet,
}

struct Pipelines {
    copy: vk::Pipeline,
    luma: vk::Pipeline,
    reduce: vk::Pipeline,
    search: vk::Pipeline,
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
    motions: Vec<(Target, bool)>,
    scene: Target,
    pipelines: Pipelines,
    last: usize,
    has_last: bool,
    guides: Vec<Guide>,
}

fn levels(size: vk::Extent2D) -> Vec<vk::Extent2D> {
    (1..=LEVELS as u32)
        .map(|level| vk::Extent2D {
            width: size.width.div_ceil(1 << level),
            height: size.height.div_ceil(1 << level),
        })
        .enumerate()
        .take_while(|&(index, size)| index == FINEST || size.width.min(size.height) >= 8)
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
        let steps: Vec<(usize, bool)> = ((BLOCKS..count).rev().map(|level| (level, true)))
            .chain((FINEST..=BLOCKS).rev().map(|level| (level, false)))
            .collect();
        let sets = setup.inputs.len() + 2 * (count + steps.len() + 2 + 4 * setup.followed.len());
        let mut all = unsafe { Resources::new(device, memory, sets as u32, CONSTANTS)? };

        let color_pass = all.render_pass(format, read)?;
        let luma_pass = all.render_pass(LUMA, read)?;
        let motion_pass = all.render_pass(MOTION, read)?;
        let output_pass = all.render_pass(format, setup.idle)?;
        let pipelines = Pipelines {
            copy: all.pipeline(color_pass, shaders::COPY)?,
            luma: all.pipeline(luma_pass, shaders::LUMA)?,
            reduce: all.pipeline(luma_pass, shaders::REDUCE)?,
            search: all.pipeline(motion_pass, shaders::SEARCH)?,
            motion: all.pipeline(motion_pass, shaders::MOTION)?,
            scene: all.pipeline(motion_pass, shaders::SCENE)?,
            blend: all.pipeline(output_pass, shaders::BLEND)?,
        };

        let mut motion_views = Vec::new();
        let mut motions = Vec::new();
        for &(level, has_blocks) in &steps {
            let stride = if has_blocks { STRIDE } else { 1 };
            let size = vk::Extent2D {
                width: sizes[level].width.div_ceil(stride),
                height: sizes[level].height.div_ceil(stride),
            };
            let view = all.image(MOTION, size)?;
            motion_views.push(view);
            motions.push((all.target(motion_pass, view, size)?, has_blocks));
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
        let guides = (setup.followed.iter())
            .map(|&followed| Guide::new(&mut all, followed, setup.turns, size, shaders::REDUCE))
            .collect::<Result<Vec<_>>>()?;
        let mut side = |now: usize| -> Result<Side> {
            let (new, old) = (&views[now], &views[1 - now]);
            let reduce = (new[..count].iter())
                .map(|&view| all.set([view; 4]))
                .collect::<Result<_>>()?;
            let search = (steps.iter().enumerate())
                .map(|(step, (level, _))| {
                    let level = 1 + level;
                    let seed = match step {
                        0 => new[level],
                        _ => motion_views[step - 1],
                    };
                    all.set([old[level], new[level], seed, seed])
                })
                .collect::<Result<_>>()?;
            let finest = motion_views[motion_views.len() - 1];
            let blocks = motion_views[count - BLOCKS - 1];
            let guided = (guides.iter())
                .map(|guide| -> Result<Guided> {
                    let mut seed = guide.view;
                    let mut pass = |all: &mut Resources, level: usize, reach: f32| {
                        let step = steps.len() - 1 - (level - FINEST);
                        let set = all.set([old[1 + level], new[1 + level], seed, seed])?;
                        seed = motion_views[step];
                        Ok((step, set, reach))
                    };
                    let passes = match guide.is_light {
                        true => vec![pass(&mut all, FINEST, guide.reach(sizes[FINEST], 1.0))?],
                        false => vec![
                            pass(&mut all, BLOCKS, guide.reach(sizes[BLOCKS], 1.5))?,
                            pass(&mut all, FINEST, AROUND)?,
                        ],
                    };
                    Ok(Guided {
                        luma: all.set([new[1 + BLOCKS]; 4])?,
                        passes,
                        scene: all.set([old[1 + FINEST], new[1 + FINEST], finest, finest])?,
                    })
                })
                .collect::<Result<_>>()?;
            Ok(Side {
                guided,
                copy: targets[now][0],
                lumas: targets[now][1..].to_vec(),
                reduce,
                search,
                scene: all.set([old[1 + BLOCKS], new[1 + BLOCKS], blocks, blocks])?,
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
            guides,
        })
    }

    pub fn luma(&self, follow: usize, turn: usize) -> Luma {
        self.guides[follow].luma(turn)
    }

    pub fn is_ready(&self) -> bool {
        self.has_last
    }

    pub unsafe fn record(
        &mut self,
        commands: vk::CommandBuffer,
        input: usize,
        wanted: &[(usize, f32)],
        turn: &Turn<'_>,
    ) {
        let now = 1 - self.last;
        let side = &self.sides[now];
        let (image, set) = self.inputs[input];
        unsafe {
            self.resources.lend(commands, image, self.idle);
            self.draw(commands, side.copy, self.pipelines.copy, set, 0.0, 0.0);
            self.resources.take_back(commands, image, self.idle);
            for (index, (&target, &set)) in side.lumas.iter().zip(&side.reduce).enumerate() {
                let pipeline = match index {
                    0 => self.pipelines.luma,
                    _ => self.pipelines.reduce,
                };
                self.draw(commands, target, pipeline, set, 0.0, 0.0);
            }
            let guide = (turn.follow).map(|follow| (&self.guides[follow], &side.guided[follow]));
            if let Some((guide, guided)) = guide {
                let (target, pipeline) = (guide.luma, guide.pipeline);
                self.draw(commands, target, pipeline, guided.luma, 0.0, 0.0);
                guide.give(&self.resources, commands, turn.index);
            }
            let is_wanted = self.has_last && !wanted.is_empty();
            match guide.zip(turn.motions).filter(|_| is_wanted) {
                Some(((guide, guided), motions)) => {
                    guide.take(&self.resources, commands, turn.index, motions);
                    for &(step, set, reach) in &guided.passes {
                        let (target, _) = self.motions[step];
                        self.draw(commands, target, self.pipelines.motion, set, 0.5, reach);
                    }
                    let pipeline = self.pipelines.scene;
                    self.draw(commands, self.scene, pipeline, guided.scene, 0.5, 0.0);
                }
                None if is_wanted => {
                    for (step, (&motion, &set)) in self.motions.iter().zip(&side.search).enumerate()
                    {
                        let (target, has_blocks) = motion;
                        let pipeline = match has_blocks {
                            true => self.pipelines.search,
                            false => self.pipelines.motion,
                        };
                        let seeded = if step > 0 { AROUND } else { 0.0 };
                        self.draw(commands, target, pipeline, set, 0.5, seeded);
                    }
                    let pipeline = self.pipelines.scene;
                    self.draw(commands, self.scene, pipeline, side.scene, 0.5, 0.0);
                }
                None => {}
            }
            for &(output, time) in wanted.iter().filter(|_| is_wanted) {
                let target = self.outputs[output];
                self.draw(
                    commands,
                    target,
                    self.pipelines.blend,
                    side.blend,
                    time,
                    0.0,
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
        seeded: f32,
    ) {
        let constants: [f32; CONSTANTS as usize / 4] = [
            1.0 / target.size.width as f32,
            1.0 / target.size.height as f32,
            1.0 / self.size.width as f32,
            1.0 / self.size.height as f32,
            time,
            seeded,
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

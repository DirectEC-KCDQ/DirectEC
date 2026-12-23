// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Images drawn small by a game, enlarged to the size of the screen.

use crate::resources::{Resources, Target};
use crate::{shaders, Result, CONSTANTS, INPUT, OUTPUT};
use ash::vk;

/// The images to work with.
pub struct Enlarging<'a> {
    pub format: vk::Format,
    /// Images to read, with [`INPUT`].
    pub inputs: &'a [vk::Image],
    pub size: vk::Extent2D,
    /// How many more images to read the enlarger has to create, see [`Enlarger::own`].
    pub own: usize,
    /// Images to draw, with [`OUTPUT`].
    pub outputs: &'a [vk::Image],
    pub output_size: vk::Extent2D,
    /// The layout in which inputs are given, and inputs and outputs given back.
    pub idle: vk::ImageLayout,
}

pub struct Enlarger {
    resources: Resources,
    size: vk::Extent2D,
    idle: vk::ImageLayout,
    inputs: Vec<(vk::Image, vk::DescriptorSet)>,
    outputs: Vec<Target>,
    own: Vec<vk::Image>,
    pipeline: vk::Pipeline,
}

impl Enlarger {
    /// # Safety
    /// The images must be those of `device`, as [`Enlarging`] says, with a single layer,
    /// and outlive the result. So must the device.
    pub unsafe fn new(
        device: &ash::Device,
        memory: vk::PhysicalDeviceMemoryProperties,
        setup: &Enlarging<'_>,
    ) -> Result<Self> {
        let sets = setup.inputs.len() + setup.own;
        // SAFETY: according to the caller.
        let mut all = unsafe { Resources::new(device, memory, sets as u32, CONSTANTS)? };
        let pass = all.render_pass(setup.format, setup.idle)?;
        let pipeline = all.pipeline(pass, shaders::ENLARGE)?;
        let own = (0..setup.own)
            .map(|_| all.bare_image(setup.format, setup.size, INPUT | OUTPUT))
            .collect::<Result<Vec<_>>>()?;
        let inputs = (setup.inputs.iter().chain(&own))
            .map(|&image| {
                let view = all.view(image, setup.format)?;
                Ok((image, all.set([view; 4])?))
            })
            .collect::<Result<_>>()?;
        let outputs = (setup.outputs.iter())
            .map(|&image| {
                let view = all.view(image, setup.format)?;
                all.target(pass, view, setup.output_size)
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            resources: all,
            size: setup.size,
            idle: setup.idle,
            inputs,
            outputs,
            own,
            pipeline,
        })
    }

    /// Images to draw in before they are enlarged. They follow the others among the
    /// inputs.
    pub fn own(&self) -> &[vk::Image] {
        &self.own
    }

    /// Draws `output` from `input`, more or less sharp from 0 to 1.
    ///
    /// # Safety
    /// `commands` must be recording for a queue with graphics. Nobody else may use the
    /// images meanwhile.
    pub unsafe fn record(
        &self,
        commands: vk::CommandBuffer,
        input: usize,
        output: usize,
        sharpness: f32,
    ) {
        let (image, set) = self.inputs[input];
        let target = self.outputs[output];
        let constants: [f32; CONSTANTS as usize / 4] = [
            1.0 / target.size.width as f32,
            1.0 / target.size.height as f32,
            1.0 / self.size.width as f32,
            1.0 / self.size.height as f32,
            sharpness,
            0.0,
        ];
        // SAFETY: according to the caller.
        unsafe {
            self.resources.lend(commands, image, self.idle);
            (self.resources).draw(commands, target, self.pipeline, set, &constants);
            self.resources.take_back(commands, image, self.idle);
        }
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Displays generated images between those of the game.

use crate::entry::Device;
use crate::link::{images_per_frame, Link, Submission};
use crate::swapchain::{Shared, Slot};
use ash::vk;
use directec_frame_pacer::PresentPlan;
use directec_optiframegen::{Generator, Setup, INPUT, OUTPUT, SMALLEST};
use std::os::fd::{AsRawFd, IntoRawFd, OwnedFd};
use std::sync::Arc;

/// Submissions the graphics processor may still have to do.
const TURNS: usize = 3;
/// A graphics processor that needs longer is lost.
const PATIENCE: u64 = 2_000_000_000;

/// What a submission uses until it is over.
#[derive(Default)]
struct Turn {
    commands: vk::CommandBuffer,
    over: vk::Fence,
    /// Signalled when the display stopped reading each of the images to draw.
    released: Vec<vk::Semaphore>,
}

pub struct Filling {
    device: Arc<Device>,
    generator: Option<Generator>,
    slots: Vec<Slot>,
    shared: Arc<Shared>,
    size: (i32, i32),
    /// The commands, with the family of the queues they are for.
    pool: Option<(vk::CommandPool, u32)>,
    turns: Vec<Turn>,
    next: usize,
}

/// The fence of an image of the game, and when to display it.
type Shown = (Option<OwnedFd>, PresentPlan);

impl Filling {
    /// Whether images can be generated between those of `create`.
    pub fn suits(device: &Device, create: &vk::ImageCreateInfo<'_>) -> bool {
        let with = |usage| device.can_share(&vk::ImageCreateInfo { usage, ..*create });
        create.array_layers == 1
            && create.extent.width.min(create.extent.height) >= SMALLEST
            && with(create.usage | INPUT)
            && with(OUTPUT)
    }

    /// # Safety
    /// `create` must describe `images`, those of the game, created with [`INPUT`]. They
    /// must outlive the result.
    pub unsafe fn new(
        device: Arc<Device>,
        link: &Link,
        create: &vk::ImageCreateInfo<'_>,
        size: (i32, i32),
        images: &[vk::Image],
    ) -> Result<Self, vk::Result> {
        // Those of a frame are drawn while those of the two before are displayed.
        let count = 3 * (images_per_frame() as usize - 1);
        let mut filling = Self {
            device,
            generator: None,
            slots: Vec::with_capacity(count),
            shared: Shared::new(count),
            size,
            pool: None,
            turns: Vec::new(),
            next: 0,
        };
        let output = vk::ImageCreateInfo::default()
            .format(create.format)
            .extent(create.extent)
            .array_layers(1)
            .usage(OUTPUT);
        for index in 0..count {
            // Dropping `filling` destroys what was created before a failure.
            filling.slots.push(Slot::default());
            let owner = (&filling.shared, index);
            // SAFETY: a valid structure.
            unsafe { filling.slots[index].fill(&filling.device, link, output, size, owner) }?;
        }
        let outputs: Vec<_> = filling.slots.iter().map(|slot| slot.image).collect();
        let setup = Setup {
            format: create.format,
            size: vk::Extent2D {
                width: create.extent.width,
                height: create.extent.height,
            },
            inputs: images,
            outputs: &outputs,
            idle: vk::ImageLayout::PRESENT_SRC_KHR,
        };
        let memory = filling.device.memory_properties();
        // SAFETY: `drop` ends the generator before the images and the device.
        filling.generator = Some(unsafe { Generator::new(&filling.device.raw, memory, &setup) }?);
        Ok(filling)
    }

    /// # Safety
    /// `family` must be one of the device.
    unsafe fn prepare(&mut self, family: u32) -> Result<(), vk::Result> {
        let raw = &self.device.raw;
        let create = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(family);
        // SAFETY: valid structures; `drop` destroys what was created before a failure.
        unsafe {
            let pool = raw.create_command_pool(&create, None)?;
            self.pool = Some((pool, family));
            let allocate = vk::CommandBufferAllocateInfo::default()
                .command_pool(pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(TURNS as u32);
            for commands in raw.allocate_command_buffers(&allocate)? {
                self.turns.push(Turn {
                    commands,
                    ..Default::default()
                });
            }
            for turn in &mut self.turns {
                let signalled =
                    vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
                turn.over = raw.create_fence(&signalled, None)?;
                for _ in 1..images_per_frame() {
                    turn.released
                        .push(raw.create_semaphore(&Default::default(), None)?);
                }
            }
        }
        Ok(())
    }

    /// Reads image `index` of the game once `waits` are signalled, and displays those to
    /// see before it. Returns what it takes to display it, or `None` if this queue
    /// cannot do it and nothing was done.
    ///
    /// # Safety
    /// That of [`crate::swapchain::Swapchain::present`], and `family` must be that of
    /// `queue`, which draws.
    pub unsafe fn present(
        &mut self,
        link: &Link,
        (queue, family): (vk::Queue, u32),
        slot: &Slot,
        index: u32,
        waits: &[vk::Semaphore],
        done: vk::Fence,
    ) -> Option<Result<Shown, vk::Result>> {
        if self.pool.is_none() {
            // SAFETY: according to the caller.
            if let Err(error) = unsafe { self.prepare(family) } {
                return Some(Err(error));
            }
        }
        if self.pool.is_none_or(|(_, own)| own != family) || self.turns.is_empty() {
            return None;
        }
        // SAFETY: according to the caller.
        Some(unsafe { self.draw_and_show(link, queue, slot, index, waits, done) })
    }

    /// # Safety
    /// That of [`Self::present`], with a queue of the right family.
    unsafe fn draw_and_show(
        &mut self,
        link: &Link,
        queue: vk::Queue,
        slot: &Slot,
        index: u32,
        waits: &[vk::Semaphore],
        done: vk::Fence,
    ) -> Result<Shown, vk::Result> {
        let raw = &self.device.raw;
        let turn = &self.turns[self.next];
        // SAFETY: the fence is that of the last submission of this turn.
        unsafe { raw.wait_for_fences(&[turn.over], true, PATIENCE)? };
        let generator = (self.generator.as_mut()).ok_or(vk::Result::ERROR_UNKNOWN)?;

        let mut plans = link.plan_filled();
        let last = plans.pop().ok_or(vk::Result::ERROR_UNKNOWN)?.plan;
        let mut chosen = Vec::new();
        let mut waits = waits.to_vec();
        let mut stages = vec![vk::PipelineStageFlags::ALL_COMMANDS; waits.len()];
        if generator.is_ready() {
            for (between, &released) in plans.iter().zip(&turn.released) {
                // The display still holds them all: the image of the game is enough.
                let Some((output, fence)) = self.shared.images().acquire() else {
                    break;
                };
                if let Some(fence) = fence {
                    if let Err(error) = import(&self.device, released, fence) {
                        self.shared.images().give_up(output);
                        return Err(error);
                    }
                    waits.push(released);
                    stages.push(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT);
                }
                chosen.push((output, between));
            }
        }
        let wanted: Vec<_> = (chosen.iter())
            .map(|&(output, between)| (output, between.time))
            .collect();
        let mut signals = vec![slot.finished];
        signals.extend(
            chosen
                .iter()
                .map(|&(output, _)| self.slots[output].finished),
        );
        let commands = [turn.commands];
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(&waits)
            .wait_dst_stage_mask(&stages)
            .command_buffers(&commands)
            .signal_semaphores(&signals);
        // SAFETY: according to the caller. The commands of this turn are over.
        let rendered = unsafe {
            raw.begin_command_buffer(turn.commands, &begin)?;
            generator.record(turn.commands, index as usize, &wanted);
            raw.end_command_buffer(turn.commands)?;
            raw.reset_fences(&[turn.over])?;
            raw.queue_submit(queue, &[submit], turn.over)?;
            if done != vk::Fence::null() {
                raw.queue_submit(queue, &[], done)?;
            }
            slot.rendered(&self.device)?
        };
        self.next = (self.next + 1) % self.turns.len();
        for (output, between) in chosen {
            let made = &self.slots[output];
            // SAFETY: submitted above.
            let rendered = unsafe { made.rendered(&self.device)? };
            let Some(buffer) = &made.shared else { continue };
            self.shared.images().present(output);
            let submission = Submission {
                buffer,
                size: self.size,
                rendered,
                present_id: 0,
                is_paced: true,
            };
            link.present_at(submission, between.plan)
                .map_err(|_| vk::Result::ERROR_SURFACE_LOST_KHR)?;
        }
        Ok((rendered, last))
    }
}

/// Makes `semaphore` follow `fence`, for one wait.
fn import(device: &Device, semaphore: vk::Semaphore, fence: OwnedFd) -> Result<(), vk::Result> {
    let import = vk::ImportSemaphoreFdInfoKHR::default()
        .semaphore(semaphore)
        .flags(vk::SemaphoreImportFlags::TEMPORARY)
        .handle_type(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD)
        .fd(fence.as_raw_fd());
    // SAFETY: the semaphore is ours, and its last wait is over.
    unsafe { device.semaphores.import_semaphore_fd(&import) }?;
    // On success, the driver closes the descriptor.
    let _ = fence.into_raw_fd();
    Ok(())
}

impl Drop for Filling {
    fn drop(&mut self) {
        let raw = &self.device.raw;
        let fences: Vec<_> = (self.turns.iter().map(|turn| turn.over))
            .filter(|&fence| fence != vk::Fence::null())
            .collect();
        // SAFETY: once the submissions are over, nothing uses these objects; null handles
        // are ignored.
        unsafe {
            if !fences.is_empty() {
                let _ = raw.wait_for_fences(&fences, true, PATIENCE);
            }
            self.generator = None;
            for turn in &self.turns {
                raw.destroy_fence(turn.over, None);
                for &semaphore in &turn.released {
                    raw.destroy_semaphore(semaphore, None);
                }
            }
            if let Some((pool, _)) = self.pool {
                raw.destroy_command_pool(pool, None);
            }
            for slot in &self.slots {
                slot.destroy(&self.device);
            }
        }
    }
}

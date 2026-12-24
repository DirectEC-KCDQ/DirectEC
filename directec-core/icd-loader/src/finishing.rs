// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::entry::Device;
use crate::link::{Choice, Link, Submission};
use crate::swapchain::{Shared, Slot, FREE_IMAGES};
use ash::vk;
use directec_frame_pacer::PresentPlan;
use directec_optiframegen::{Enlarger, Enlarging, Generator, Setup, INPUT, OUTPUT, SMALLEST};
use std::os::fd::{AsRawFd, IntoRawFd, OwnedFd};
use std::sync::Arc;
use std::time::Duration;

const TURNS: usize = 3;
const PATIENCE: u64 = 2_000_000_000;
const COPIES: usize = 3;
const LARGEST_RATIO: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Enlargement {
    panel: (u32, u32),
    sharpness: f32,
}

impl Enlargement {
    fn from(choice: Choice, panel: Option<&str>) -> Option<Self> {
        let (width, height) = panel?.split_once('x')?;
        Some(Self {
            panel: (width.parse().ok()?, height.parse().ok()?),
            sharpness: (choice.sharpness? as f32 / 100.0).clamp(0.0, 1.0),
        })
    }

    fn size(&self, size: vk::Extent2D, monitor: Option<(i32, i32)>) -> vk::Extent2D {
        let float = |(width, height)| (f64::from(width), f64::from(height));
        let panel = float(self.panel);
        let image = float((size.width, size.height));
        let monitor = match monitor {
            Some((width, height)) if width > 0 && height > 0 => {
                (f64::from(width), f64::from(height))
            }
            _ => image,
        };
        let fit = |of: (f64, f64)| (panel.0 / of.0).min(panel.1 / of.1);
        let covers = (image.0 / image.1 / (monitor.0 / monitor.1) - 1.0).abs() < 0.02;
        let ratio = if covers { fit(image) } else { fit(monitor) };
        let ratio = ratio.clamp(1.0, LARGEST_RATIO);
        vk::Extent2D {
            width: (image.0 * ratio).round() as u32,
            height: (image.1 * ratio).round() as u32,
        }
    }
}

#[derive(Default)]
struct Turn {
    commands: vk::CommandBuffer,
    over: vk::Fence,
    released: Vec<vk::Semaphore>,
}

pub struct Finishing {
    device: Arc<Device>,
    generator: Option<Generator>,
    enlarger: Option<Enlarger>,
    sharpness: f32,
    choice: Choice,
    inputs: usize,
    slots: Vec<Slot>,
    shared: Arc<Shared>,
    size: (i32, i32),
    pool: Option<(vk::CommandPool, u32)>,
    turns: Vec<Turn>,
    next: usize,
}

pub struct Shown {
    pub rendered: Option<OwnedFd>,
    pub plan: Option<PresentPlan>,
    pub instead: Option<Larger>,
}

pub struct Larger {
    index: usize,
    rendered: Option<OwnedFd>,
}

struct Drawn {
    output: usize,
    time: Option<f32>,
    plan: Option<PresentPlan>,
}

impl Finishing {
    pub fn suits(device: &Device, create: &vk::ImageCreateInfo<'_>) -> bool {
        let with = |usage| device.can_share(&vk::ImageCreateInfo { usage, ..*create });
        create.array_layers == 1
            && create.extent.width.min(create.extent.height) >= SMALLEST
            && with(create.usage | INPUT)
            && with(OUTPUT)
    }

    pub unsafe fn new(
        device: Arc<Device>,
        (link, colours, choice): (&Link, vk::ColorSpaceKHR, Choice),
        create: &vk::ImageCreateInfo<'_>,
        images: &[vk::Image],
    ) -> Result<Self, vk::Result> {
        let generated = choice.images as usize - usize::from(!choice.is_flowing);
        let panel = std::env::var("DIRECTEC_PANEL").ok();
        let enlargement = Enlargement::from(choice, panel.as_deref());
        let size = vk::Extent2D {
            width: create.extent.width,
            height: create.extent.height,
        };
        let shown = enlargement.map_or(size, |wanted| wanted.size(size, link.monitor()));
        let count = match (generated, enlargement) {
            (0, Some(_)) => FREE_IMAGES as usize,
            _ if choice.is_flowing => generated + COPIES + usize::from(enlargement.is_some()),
            _ => COPIES * (generated + usize::from(enlargement.is_some())),
        };
        let mut new = Self {
            device,
            generator: None,
            enlarger: None,
            sharpness: enlargement.map_or(0.0, |wanted| wanted.sharpness),
            choice,
            inputs: images.len(),
            slots: Vec::with_capacity(count),
            shared: Shared::new(count),
            size: (shown.width as i32, shown.height as i32),
            pool: None,
            turns: Vec::new(),
            next: 0,
        };
        let output = vk::ImageCreateInfo::default()
            .format(create.format)
            .extent(shown.into())
            .array_layers(1)
            .usage(OUTPUT);
        for index in 0..count {
            new.slots.push(Slot::default());
            let owner = (&new.shared, index);
            unsafe {
                new.slots[index].fill(&new.device, Some((link, colours)), output, new.size, owner)
            }?;
        }
        let outputs: Vec<_> = new.slots.iter().map(|slot| slot.image).collect();
        let memory = new.device.memory_properties();
        let idle = vk::ImageLayout::PRESENT_SRC_KHR;
        unsafe {
            if enlargement.is_some() {
                let setup = Enlarging {
                    format: create.format,
                    inputs: images,
                    size,
                    own: generated,
                    outputs: &outputs,
                    output_size: shown,
                    idle,
                };
                new.enlarger = Some(Enlarger::new(&new.device.raw, memory, &setup)?);
            }
            if generated > 0 {
                let setup = Setup {
                    format: create.format,
                    size,
                    inputs: images,
                    outputs: new.enlarger.as_ref().map_or(&outputs, Enlarger::own),
                    idle,
                };
                new.generator = Some(Generator::new(&new.device.raw, memory, &setup)?);
            }
        }
        Ok(new)
    }

    unsafe fn prepare(&mut self, family: u32) -> Result<(), vk::Result> {
        let raw = &self.device.raw;
        let create = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(family);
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
                for _ in 0..self.choice.images {
                    turn.released
                        .push(raw.create_semaphore(&Default::default(), None)?);
                }
            }
        }
        Ok(())
    }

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
            if let Err(error) = unsafe { self.prepare(family) } {
                return Some(Err(error));
            }
        }
        if self.pool.is_none_or(|(_, own)| own != family) || self.turns.is_empty() {
            return None;
        }
        Some(unsafe { self.draw_and_show(link, queue, slot, index, waits, done) })
    }

    fn choose(&self, link: &Link) -> (Vec<(Drawn, Option<OwnedFd>)>, Option<PresentPlan>) {
        let mut instead = (self.enlarger.as_ref())
            .and_then(|_| self.shared.wait_free(Duration::from_nanos(PATIENCE)));
        let generator = self.generator.as_ref();
        let mut plans = generator.map_or_else(Vec::new, |_| link.plan_filled(self.choice));
        let last = plans.pop();
        let is_ready = generator.is_some_and(Generator::is_ready);
        let time = last
            .map(|last| last.time)
            .filter(|&time| is_ready && time < 1.0);
        if time.is_some() && instead.is_none() {
            instead = self.shared.images().acquire();
        }
        let plan = None;
        let mut chosen: Vec<_> = (instead.into_iter())
            .map(|(output, fence)| (Drawn { output, time, plan }, fence))
            .collect();
        for between in plans.into_iter().filter(|_| is_ready) {
            let Some((output, fence)) = self.shared.images().acquire() else {
                break;
            };
            let (time, plan) = (Some(between.time), Some(between.plan));
            chosen.push((Drawn { output, time, plan }, fence));
        }
        (chosen, last.map(|last| last.plan))
    }

    unsafe fn draw_and_show(
        &mut self,
        link: &Link,
        queue: vk::Queue,
        slot: &Slot,
        index: u32,
        waits: &[vk::Semaphore],
        done: vk::Fence,
    ) -> Result<Shown, vk::Result> {
        unsafe {
            (self.device.raw).wait_for_fences(&[self.turns[self.next].over], true, PATIENCE)?;
        }
        let (chosen, plan) = self.choose(link);
        let turn = &self.turns[self.next];
        let raw = &self.device.raw;
        let mut waits = waits.to_vec();
        let mut stages = vec![vk::PipelineStageFlags::ALL_COMMANDS; waits.len()];
        let mut signals = vec![slot.finished];
        let mut drawn = Vec::with_capacity(chosen.len());
        for ((one, fence), &released) in chosen.into_iter().zip(&turn.released) {
            if let Some(fence) = fence {
                if let Err(error) = import(&self.device, released, fence) {
                    self.shared.images().give_up(one.output);
                    return Err(error);
                }
                waits.push(released);
                stages.push(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT);
            }
            signals.push(self.slots[one.output].finished);
            drawn.push(one);
        }
        let wanted: Vec<_> = (drawn.iter())
            .filter_map(|one| Some((one.output, one.time?)))
            .enumerate()
            .map(|(own, (output, time))| match self.enlarger {
                Some(_) => (own, time),
                None => (output, time),
            })
            .collect();
        let commands = [turn.commands];
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(&waits)
            .wait_dst_stage_mask(&stages)
            .command_buffers(&commands)
            .signal_semaphores(&signals);
        let rendered = unsafe {
            raw.begin_command_buffer(turn.commands, &begin)?;
            if let Some(generator) = &mut self.generator {
                generator.record(turn.commands, index as usize, &wanted);
            }
            if let Some(enlarger) = &self.enlarger {
                let mut own = self.inputs..;
                for one in &drawn {
                    let input = match one.time {
                        Some(_) => own.next().unwrap_or_default(),
                        None => index as usize,
                    };
                    enlarger.record(turn.commands, input, one.output, self.sharpness);
                }
            }
            raw.end_command_buffer(turn.commands)?;
            raw.reset_fences(&[turn.over])?;
            raw.queue_submit(queue, &[submit], turn.over)?;
            if done != vk::Fence::null() {
                raw.queue_submit(queue, &[], done)?;
            }
            slot.rendered(&self.device)?
        };
        self.next = (self.next + 1) % self.turns.len();
        let mut instead = None;
        for one in drawn {
            let rendered = unsafe { self.slots[one.output].rendered(&self.device)? };
            let larger = Larger {
                index: one.output,
                rendered,
            };
            match one.plan {
                Some(plan) => {
                    let submission = self.submission(larger, 0)?;
                    link.present_at(submission, plan)
                        .map_err(|_| vk::Result::ERROR_SURFACE_LOST_KHR)?;
                }
                None => instead = Some(larger),
            }
        }
        Ok(Shown {
            rendered,
            plan,
            instead,
        })
    }

    pub fn submission(&self, image: Larger, present_id: u64) -> Result<Submission<'_>, vk::Result> {
        let slot = &self.slots[image.index];
        self.shared.images().present(image.index);
        Ok(Submission {
            buffer: (slot.shared.as_ref()).ok_or(vk::Result::ERROR_OUT_OF_DATE_KHR)?,
            size: self.size,
            rendered: image.rendered,
            present_id,
        })
    }
}

fn import(device: &Device, semaphore: vk::Semaphore, fence: OwnedFd) -> Result<(), vk::Result> {
    let import = vk::ImportSemaphoreFdInfoKHR::default()
        .semaphore(semaphore)
        .flags(vk::SemaphoreImportFlags::TEMPORARY)
        .handle_type(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD)
        .fd(fence.as_raw_fd());
    unsafe { device.semaphores.import_semaphore_fd(&import) }?;
    let _ = fence.into_raw_fd();
    Ok(())
}

impl Drop for Finishing {
    fn drop(&mut self) {
        let raw = &self.device.raw;
        let fences: Vec<_> = (self.turns.iter().map(|turn| turn.over))
            .filter(|&fence| fence != vk::Fence::null())
            .collect();
        unsafe {
            if !fences.is_empty() {
                let _ = raw.wait_for_fences(&fences, true, PATIENCE);
            }
            self.generator = None;
            self.enlarger = None;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn size(width: u32, height: u32) -> vk::Extent2D {
        vk::Extent2D { width, height }
    }

    #[test]
    fn images_get_the_size_they_have_on_the_screen() {
        let wanted = Enlargement {
            panel: (2688, 1216),
            sharpness: 0.3,
        };
        let monitor = Some((1800, 814));
        assert_eq!(wanted.size(size(1800, 814), monitor), size(2688, 1216));
        assert_eq!(
            wanted.size(size(1280, 720), Some((1920, 1080))),
            size(2162, 1216)
        );
        assert_eq!(wanted.size(size(400, 600), monitor), size(597, 896));
        assert_eq!(
            wanted.size(size(3840, 2160), Some((3840, 2160))),
            size(3840, 2160)
        );
        assert_eq!(
            wanted.size(size(320, 240), Some((640, 480))),
            size(960, 720)
        );
    }

    #[test]
    fn images_are_only_enlarged_if_everything_is_known() {
        let choice = |missing: &'static str| {
            Choice::from(move |name| {
                let value = match name {
                    "DIRECTEC_UPSCALER" => "spatial",
                    "DIRECTEC_SHARPNESS" => "30",
                    _ => return None,
                };
                (name != missing).then(|| value.to_owned())
            })
        };
        let panel = Some("2688x1216");
        let wanted = Enlargement::from(choice("nothing"), panel).unwrap();
        assert_eq!(wanted.panel, (2688, 1216));
        assert!((wanted.sharpness - 0.3).abs() < 1e-6);
        assert_eq!(Enlargement::from(choice("DIRECTEC_UPSCALER"), panel), None);
        assert_eq!(Enlargement::from(choice("DIRECTEC_SHARPNESS"), panel), None);
        assert_eq!(Enlargement::from(choice("nothing"), None), None);
    }
}

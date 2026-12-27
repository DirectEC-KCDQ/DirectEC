// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::entry::Device;
use crate::follower::{Follower, Job};
use crate::link::{Choice, Chosen, Link, Submission, When};
use crate::swapchain::{Shared, Slot};
use ash::vk;
use directec_npu::{size_for, FLOWS};
use directec_optiframegen::{Followed, Generator, Setup, INPUT, OUTPUT, SMALLEST};
use std::os::fd::{AsRawFd, IntoRawFd, OwnedFd};
use std::sync::Arc;

const TURNS: usize = 3;
const PATIENCE: u64 = 2_000_000_000;
const COPIES: usize = 5;
#[derive(Default)]
struct Turn {
    commands: vk::CommandBuffer,
    over: vk::Fence,
    released: Vec<vk::Semaphore>,
}

pub struct Finishing {
    device: Arc<Device>,
    generator: Option<Generator>,
    choice: Choice,
    slots: Vec<Slot>,
    shared: Arc<Shared>,
    size: (i32, i32),
    pool: Option<(vk::CommandPool, u32)>,
    turns: Vec<Turn>,
    next: usize,
    followed: Vec<Followed>,
    follower: Option<Follower>,
    count: u64,
}

pub struct Shown {
    pub rendered: Option<OwnedFd>,
    pub when: Option<Chosen>,
}

struct Drawn {
    output: usize,
    time: f32,
    when: When,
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
        format: vk::Format,
        (width, height): (i32, i32),
        images: &[vk::Image],
    ) -> Result<Self, vk::Result> {
        let generated = choice.images as usize - 1;
        let size = vk::Extent2D {
            width: width as u32,
            height: height as u32,
        };
        let count = COPIES * generated;
        let mut new = Self {
            device,
            generator: None,
            choice,
            slots: Vec::with_capacity(count),
            shared: Shared::new(count),
            size: (width, height),
            pool: None,
            turns: Vec::new(),
            next: 0,
            followed: (FLOWS.iter())
                .map(|&flow| Followed {
                    size: size_for(size.width, size.height, flow),
                    is_light: flow == FLOWS[0],
                })
                .collect(),
            follower: None,
            count: 0,
        };
        let output = vk::ImageCreateInfo::default()
            .format(format)
            .extent(size.into())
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
            if generated > 0 {
                let setup = Setup {
                    format,
                    size,
                    inputs: images,
                    outputs: &outputs,
                    idle,
                    followed: &new.followed,
                    turns: TURNS,
                };
                new.generator = Some(Generator::new(&new.device.raw, memory, &setup)?);
                new.follower = Follower::new(new.device.raw.clone());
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
                for _ in 1..self.choice.images {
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

    fn choose(&self, link: &Link) -> (Vec<(Drawn, Option<OwnedFd>)>, Option<Chosen>) {
        let Some(generator) = &self.generator else {
            return (Vec::new(), None);
        };
        let (mut moments, made) = link.moments(self.choice);
        let last = moments.pop();
        let mut chosen = Vec::with_capacity(moments.len());
        for between in moments.into_iter().filter(|_| generator.is_ready()) {
            let Some((output, fence)) = self.shared.images().acquire() else {
                break;
            };
            let (time, when) = (between.time, between.when);
            chosen.push((Drawn { output, time, when }, fence));
        }
        let last = last.map(|last| Chosen {
            when: last.when,
            made,
        });
        (chosen, last)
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
        if let Some(follower) = &self.follower {
            follower.leave(self.next);
        }
        let (chosen, when) = self.choose(link);
        let turn = &self.turns[self.next];
        let flow = link.choice().flow;
        let small = self.followed[flow].size;
        let motions = (self.follower.as_ref())
            .and_then(|follower| follower.take(self.count.wrapping_sub(1), small));
        let with = directec_optiframegen::Turn {
            index: self.next,
            follow: self.follower.is_some().then_some(flow),
            motions: motions.as_deref(),
        };
        let raw = &self.device.raw;
        let stages = vec![vk::PipelineStageFlags::ALL_COMMANDS; waits.len()];
        let mut given_back = Vec::with_capacity(chosen.len());
        let mut signals = vec![slot.finished];
        let mut drawn = Vec::with_capacity(chosen.len());
        for ((one, fence), &released) in chosen.into_iter().zip(&turn.released) {
            if let Some(fence) = fence {
                if let Err(error) = import(&self.device, released, fence) {
                    self.shared.images().give_up(one.output);
                    return Err(error);
                }
                given_back.push(released);
            }
            signals.push(self.slots[one.output].finished);
            drawn.push(one);
        }
        let wanted: Vec<_> = drawn.iter().map(|one| (one.output, one.time)).collect();
        let commands = [turn.commands];
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        let outputs = vec![vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT; given_back.len()];
        let before = vk::SubmitInfo::default()
            .wait_semaphores(&given_back)
            .wait_dst_stage_mask(&outputs);
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(waits)
            .wait_dst_stage_mask(&stages)
            .command_buffers(&commands)
            .signal_semaphores(&signals);
        let rendered = unsafe {
            raw.begin_command_buffer(turn.commands, &begin)?;
            if let Some(generator) = &mut self.generator {
                generator.record(turn.commands, index as usize, &wanted, &with);
            }
            raw.end_command_buffer(turn.commands)?;
            raw.reset_fences(&[turn.over])?;
            let all = [before, submit];
            raw.queue_submit(queue, &all[usize::from(given_back.is_empty())..], turn.over)?;
            if let (Some(follower), Some(generator)) = (&self.follower, &self.generator) {
                follower.follow(Job {
                    turn: self.next,
                    over: turn.over,
                    luma: generator.luma(flow, self.next),
                    size: small,
                    number: self.count,
                });
            }
            self.count += 1;
            if done != vk::Fence::null() {
                raw.queue_submit(queue, &[], done)?;
            }
            slot.rendered(&self.device)?
        };
        self.next = (self.next + 1) % self.turns.len();
        for one in drawn {
            let rendered = unsafe { self.slots[one.output].rendered(&self.device)? };
            let submission = self.submission(one.output, rendered)?;
            link.present_at(submission, one.when)
                .map_err(|_| vk::Result::ERROR_SURFACE_LOST_KHR)?;
        }
        Ok(Shown { rendered, when })
    }

    fn submission(
        &self,
        index: usize,
        rendered: Option<OwnedFd>,
    ) -> Result<Submission<'_>, vk::Result> {
        let slot = &self.slots[index];
        self.shared.images().present(index);
        Ok(Submission {
            buffer: (slot.shared.as_ref()).ok_or(vk::Result::ERROR_OUT_OF_DATE_KHR)?,
            size: self.size,
            rendered: rendered.map(Arc::new),
            present_id: 0,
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
            self.follower = None;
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

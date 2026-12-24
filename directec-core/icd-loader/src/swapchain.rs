// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::calls::{self, Work};
use crate::chain;
use crate::entry::Device;
use crate::finishing::{Finishing, Shown};
use crate::images::Images;
use crate::link::{Choice, ImageRef, Link, Submission};
use crate::platform::Buffer;
use crate::surface::MIN_IMAGES;
use ash::vk;
use directec_frame_pacer::PresentPlan;
use directec_optiframegen::INPUT;
use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use wayland_client::protocol::wl_buffer::WlBuffer;

const LIVENESS: Duration = Duration::from_millis(100);

pub const FREE_IMAGES: u32 = 6;

const HIDDEN_PERIOD: Duration = Duration::from_micros(16_667);

pub struct Shared {
    images: Mutex<Images<OwnedFd>>,
    changed: Condvar,
}

impl Shared {
    pub fn new(count: usize) -> Arc<Self> {
        Arc::new(Self {
            images: Mutex::new(Images::new(count)),
            changed: Condvar::new(),
        })
    }

    pub fn images(&self) -> MutexGuard<'_, Images<OwnedFd>> {
        self.images.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn wait_free(&self, limit: Duration) -> Option<(usize, Option<OwnedFd>)> {
        let mut free = None;
        let images = self.images();
        let _images = (self.changed)
            .wait_timeout_while(images, limit, |images| {
                free = images.acquire();
                free.is_none()
            })
            .unwrap_or_else(PoisonError::into_inner);
        free
    }

    pub fn release(&self, index: usize, fence: Option<OwnedFd>) {
        self.images().release(index, fence);
        self.changed.notify_one();
    }
}

#[derive(Default)]
pub struct Slot {
    pub image: vk::Image,
    memory: vk::DeviceMemory,
    pub finished: vk::Semaphore,
    pub shared: Option<WlBuffer>,
    pixels: Option<Buffer>,
}

impl Slot {
    pub unsafe fn fill(
        &mut self,
        device: &Device,
        link: Option<(&Link, vk::ColorSpaceKHR)>,
        create: vk::ImageCreateInfo<'_>,
        size: (i32, i32),
        (owner, index): (&Arc<Shared>, usize),
    ) -> Result<(), vk::Result> {
        let mut external = vk::ExternalMemoryImageCreateInfo::default()
            .handle_types(vk::ExternalMemoryHandleTypeFlags::ANDROID_HARDWARE_BUFFER_ANDROID);
        let create = create
            .image_type(vk::ImageType::TYPE_2D)
            .mip_levels(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .push_next(&mut external);
        let usage = device.buffer_usage(&create);
        let pixels = Buffer::allocate(size, create.format, usage)
            .ok_or(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY)?;
        let pixels = self.pixels.insert(pixels);

        let mut properties = vk::AndroidHardwareBufferPropertiesANDROID::default();
        unsafe {
            self.image = device.raw.create_image(&create, None)?;
            device
                .buffers
                .get_android_hardware_buffer_properties(pixels.as_ptr(), &mut properties)?;
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(self.image);
            let mut import =
                vk::ImportAndroidHardwareBufferInfoANDROID::default().buffer(pixels.as_ptr());
            let allocate = vk::MemoryAllocateInfo::default()
                .allocation_size(properties.allocation_size)
                .memory_type_index(properties.memory_type_bits.trailing_zeros())
                .push_next(&mut dedicated)
                .push_next(&mut import);
            self.memory = device.raw.allocate_memory(&allocate, None)?;
            device.raw.bind_image_memory(self.image, self.memory, 0)?;
            let mut export = vk::ExportSemaphoreCreateInfo::default()
                .handle_types(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD);
            self.finished = device.raw.create_semaphore(
                &vk::SemaphoreCreateInfo::default().push_next(&mut export),
                None,
            )?;
        }
        let Some((link, colours)) = link else {
            return Ok(());
        };
        let image = ImageRef {
            swapchain: Arc::downgrade(owner),
            index,
        };
        self.shared = Some(
            link.create_buffer(pixels, colours, size, image)
                .map_err(|_| vk::Result::ERROR_SURFACE_LOST_KHR)?,
        );
        Ok(())
    }

    pub unsafe fn rendered(&self, device: &Device) -> Result<Option<OwnedFd>, vk::Result> {
        let export = vk::SemaphoreGetFdInfoKHR::default()
            .semaphore(self.finished)
            .handle_type(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD);
        unsafe {
            let fence = device.semaphores.get_semaphore_fd(&export)?;
            Ok((fence >= 0).then(|| OwnedFd::from_raw_fd(fence)))
        }
    }

    pub unsafe fn destroy(&self, device: &Device) {
        if let Some(buffer) = &self.shared {
            buffer.destroy();
        }
        unsafe {
            device.raw.destroy_semaphore(self.finished, None);
            device.raw.destroy_image(self.image, None);
            device.raw.free_memory(self.memory, None);
        }
    }
}

pub struct Swapchain {
    device: Arc<Device>,
    link: Option<Arc<Link>>,
    shared: Arc<Shared>,
    slots: Vec<Slot>,
    size: (i32, i32),
    mode: AtomicI32,
    is_retired: AtomicBool,
    finishing: Option<Mutex<Finishing>>,
    choice: Mutex<Option<Choice>>,
}

impl Swapchain {
    pub unsafe fn new(
        device: Arc<Device>,
        link: Option<Arc<Link>>,
        info: &vk::SwapchainCreateInfoKHR<'_>,
    ) -> Result<Self, vk::Result> {
        let least = if link.is_some() {
            FREE_IMAGES
        } else {
            MIN_IMAGES
        };
        let count = info.min_image_count.max(least) as usize;
        let size = |length: u32| {
            i32::try_from(length)
                .ok()
                .filter(|&length| length > 0)
                .ok_or(vk::Result::ERROR_INITIALIZATION_FAILED)
        };
        let choice = link.as_ref().map(|link| link.choice());
        let mut swapchain = Self {
            device,
            link,
            shared: Shared::new(count),
            slots: Vec::with_capacity(count),
            size: (
                size(info.image_extent.width)?,
                size(info.image_extent.height)?,
            ),
            mode: AtomicI32::new(info.present_mode.as_raw()),
            is_retired: AtomicBool::new(false),
            finishing: None,
            choice: Mutex::new(choice),
        };
        let formats = Self::formats(info);
        let mut formats = formats.map(|list| vk::ImageFormatListCreateInfo {
            p_next: std::ptr::null(),
            ..list
        });
        let mut create = vk::ImageCreateInfo::default()
            .format(info.image_format)
            .extent(info.image_extent.into())
            .array_layers(info.image_array_layers)
            .usage(info.image_usage);
        create.sharing_mode = info.image_sharing_mode;
        create.queue_family_index_count = info.queue_family_index_count;
        create.p_queue_family_indices = info.p_queue_family_indices;
        let mutable = vk::SwapchainCreateFlagsKHR::MUTABLE_FORMAT;
        if info.flags.contains(mutable) {
            create.flags |=
                vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE;
            if let Some(formats) = &mut formats {
                create = create.push_next(formats);
            }
        }
        let shown = swapchain
            .link
            .clone()
            .zip(choice.filter(Choice::is_any))
            .filter(|_| Finishing::suits(&swapchain.device, &create));
        if shown.is_some() {
            create.usage |= INPUT;
        }
        for index in 0..count {
            swapchain.slots.push(Slot::default());
            let owner = (&swapchain.shared, index);
            unsafe {
                swapchain.slots[index].fill(
                    &swapchain.device,
                    swapchain.link.as_deref().zip(Some(info.image_color_space)),
                    create,
                    swapchain.size,
                    owner,
                )
            }?;
        }
        if let Some((link, choice)) = &shown {
            let device = swapchain.device.clone();
            let output = (&**link, info.image_color_space, *choice);
            swapchain.finishing =
                unsafe { Finishing::new(device, output, &create, &swapchain.images()) }
                    .inspect_err(|error| {
                        eprintln!("directec-vulkan: images shown as they are: {error}")
                    })
                    .ok()
                    .map(Mutex::new);
        }
        Ok(swapchain)
    }

    fn formats(
        info: &vk::SwapchainCreateInfoKHR<'_>,
    ) -> Option<vk::ImageFormatListCreateInfo<'static>> {
        unsafe {
            chain::find(
                info.p_next,
                vk::StructureType::IMAGE_FORMAT_LIST_CREATE_INFO,
            )
            .map(|list| *list.cast::<vk::ImageFormatListCreateInfo>())
        }
    }

    pub fn images(&self) -> Vec<vk::Image> {
        self.slots.iter().map(|slot| slot.image).collect()
    }

    pub fn retire(&self) {
        self.is_retired.store(true, Ordering::Relaxed);
        self.shared.changed.notify_all();
    }

    pub fn set_mode(&self, mode: vk::PresentModeKHR) {
        self.mode.store(mode.as_raw(), Ordering::Relaxed);
    }

    pub fn give_up(&self, index: u32) {
        self.shared.images().give_up(index as usize);
        self.shared.changed.notify_one();
    }

    fn is_outdated(&self) -> bool {
        let Some(link) = &self.link else {
            return false;
        };
        let mut choice = self.choice.lock().unwrap_or_else(PoisonError::into_inner);
        choice.take_if(|choice| *choice != link.choice()).is_some()
    }

    pub fn acquire(
        &self,
        timeout: u64,
        semaphore: vk::Semaphore,
        fence: vk::Fence,
    ) -> Result<u32, vk::Result> {
        let deadline = Instant::now().checked_add(Duration::from_nanos(timeout));
        let deadline = deadline.filter(|_| timeout != u64::MAX);
        if self.is_outdated() {
            return Err(vk::Result::ERROR_OUT_OF_DATE_KHR);
        }
        let mut has_waited = false;
        let mut images = self.shared.images();
        let (index, released) = loop {
            if self.is_retired.load(Ordering::Relaxed) {
                return Err(vk::Result::ERROR_OUT_OF_DATE_KHR);
            }
            if let Some(image) = images.acquire() {
                break image;
            }
            if timeout == 0 {
                return Err(vk::Result::NOT_READY);
            }
            if self.link.as_ref().is_some_and(|link| link.is_lost()) {
                return Err(vk::Result::ERROR_SURFACE_LOST_KHR);
            }
            let left = deadline.map_or(LIVENESS, |deadline| {
                deadline.saturating_duration_since(Instant::now())
            });
            if left.is_zero() {
                return Err(vk::Result::TIMEOUT);
            }
            has_waited = true;
            images = self
                .shared
                .changed
                .wait_timeout(images, left.min(LIVENESS))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        };
        drop(images);
        if let Some(link) = self.link.as_ref().filter(|_| has_waited) {
            link.resume();
        }
        match self.signal(released, semaphore, fence) {
            Ok(()) => Ok(index as u32),
            Err(error) => {
                self.give_up(index as u32);
                Err(error)
            }
        }
    }

    fn signal(
        &self,
        released: Option<OwnedFd>,
        semaphore: vk::Semaphore,
        fence: vk::Fence,
    ) -> Result<(), vk::Result> {
        let copy = |released: &Option<OwnedFd>| {
            released
                .as_ref()
                .map(OwnedFd::try_clone)
                .transpose()
                .map_err(|_| vk::Result::ERROR_OUT_OF_HOST_MEMORY)
        };
        let raw = |fence: &Option<OwnedFd>| fence.as_ref().map_or(-1, AsRawFd::as_raw_fd);
        if semaphore != vk::Semaphore::null() {
            let released = copy(&released)?;
            let import = vk::ImportSemaphoreFdInfoKHR::default()
                .semaphore(semaphore)
                .flags(vk::SemaphoreImportFlags::TEMPORARY)
                .handle_type(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD)
                .fd(raw(&released));
            unsafe { self.device.semaphores.import_semaphore_fd(&import) }?;
            let _ = released.map(IntoRawFd::into_raw_fd);
        }
        if fence != vk::Fence::null() {
            let import = vk::ImportFenceFdInfoKHR::default()
                .fence(fence)
                .flags(vk::FenceImportFlags::TEMPORARY)
                .handle_type(vk::ExternalFenceHandleTypeFlags::SYNC_FD)
                .fd(raw(&released));
            unsafe { self.device.fences.import_fence_fd(&import) }?;
            let _ = released.map(IntoRawFd::into_raw_fd);
        }
        Ok(())
    }

    pub unsafe fn present(
        &self,
        queue: vk::Queue,
        index: u32,
        waits: &[vk::Semaphore],
        done: vk::Fence,
        present_id: u64,
    ) -> Result<(), vk::Result> {
        let slot = self
            .slots
            .get(index as usize)
            .ok_or(vk::Result::ERROR_OUT_OF_DATE_KHR)?;
        if let (Some(finishing), Some(link)) = (&self.finishing, &self.link) {
            let mut finishing = finishing.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(family) = self.device.drawing_family(queue) {
                let shown =
                    unsafe { finishing.present(link, (queue, family), slot, index, waits, done) };
                if let Some(shown) = shown {
                    return self.hand_over_finished(&finishing, slot, index, shown?, present_id);
                }
            }
        }
        let stages = vec![vk::PipelineStageFlags::ALL_COMMANDS; waits.len()];
        let signals = [slot.finished];
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(waits)
            .wait_dst_stage_mask(&stages)
            .signal_semaphores(&signals);
        let rendered = unsafe {
            calls::measure(Work::Submit, || {
                self.device.raw.queue_submit(queue, &[submit], done)
            })?;
            calls::measure(Work::Fence, || slot.rendered(&self.device))?
        };
        if self.link.is_none() {
            return self.take_back(index, rendered);
        }
        self.hand_over(slot, index, rendered, present_id, None)
    }

    fn take_back(&self, index: u32, rendered: Option<OwnedFd>) -> Result<(), vk::Result> {
        if !self.shared.images().present(index as usize) {
            return Err(vk::Result::ERROR_OUT_OF_DATE_KHR);
        }
        self.shared.release(index as usize, rendered);
        if self.is_paced() {
            std::thread::sleep(HIDDEN_PERIOD);
        }
        Ok(())
    }

    fn hand_over_finished(
        &self,
        finishing: &Finishing,
        slot: &Slot,
        index: u32,
        shown: Shown,
        present_id: u64,
    ) -> Result<(), vk::Result> {
        let Some(larger) = shown.instead else {
            return self.hand_over(slot, index, shown.rendered, present_id, shown.plan);
        };
        if !self.shared.images().present(index as usize) {
            return Err(vk::Result::ERROR_OUT_OF_DATE_KHR);
        }
        self.shared.release(index as usize, shown.rendered);
        let submission = finishing.submission(larger, present_id)?;
        self.send(submission, shown.plan)
    }

    fn is_paced(&self) -> bool {
        self.mode.load(Ordering::Relaxed) == vk::PresentModeKHR::FIFO.as_raw()
    }

    fn send(
        &self,
        submission: Submission<'_>,
        plan: Option<PresentPlan>,
    ) -> Result<(), vk::Result> {
        let Some(link) = &self.link else {
            return Ok(());
        };
        match plan {
            Some(plan) => {
                let result = link.present_at(submission, plan);
                link.wait_for_turn();
                result
            }
            None => link.present(submission),
        }
        .map_err(|_| vk::Result::ERROR_SURFACE_LOST_KHR)
    }

    fn hand_over(
        &self,
        slot: &Slot,
        index: u32,
        rendered: Option<OwnedFd>,
        present_id: u64,
        plan: Option<PresentPlan>,
    ) -> Result<(), vk::Result> {
        let Some(shared) = &slot.shared else {
            return Err(vk::Result::ERROR_OUT_OF_DATE_KHR);
        };
        if !self.shared.images().present(index as usize) {
            return Err(vk::Result::ERROR_OUT_OF_DATE_KHR);
        }
        let submission = Submission {
            buffer: shared,
            size: self.size,
            rendered,
            present_id,
        };
        self.send(submission, plan)
    }

    pub fn wait_for_present(&self, present_id: u64, timeout: u64) -> vk::Result {
        let Some(link) = &self.link else {
            return vk::Result::SUCCESS;
        };
        let timeout = Duration::from_nanos(timeout.min(u64::MAX / 4));
        match link.wait_for_present(present_id, timeout) {
            Some(true) => vk::Result::SUCCESS,
            Some(false) => vk::Result::TIMEOUT,
            None => vk::Result::ERROR_SURFACE_LOST_KHR,
        }
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        self.finishing = None;
        for slot in &self.slots {
            unsafe { slot.destroy(&self.device) };
        }
    }
}

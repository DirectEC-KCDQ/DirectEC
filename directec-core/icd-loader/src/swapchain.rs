// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What `VkSwapchainKHR` stands for.

use crate::chain;
use crate::entry::Device;
use crate::images::Images;
use crate::link::{ImageRef, Link, Submission};
use crate::platform::Buffer;
use crate::surface::MIN_IMAGES;
use ash::vk;
use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use wayland_client::protocol::wl_buffer::WlBuffer;

/// How often a blocked game checks that the compositor is still there.
const LIVENESS: Duration = Duration::from_millis(100);

/// The part of a swapchain reached by the events of the compositor.
pub struct Shared {
    images: Mutex<Images<OwnedFd>>,
    changed: Condvar,
}

impl Shared {
    fn images(&self) -> MutexGuard<'_, Images<OwnedFd>> {
        self.images.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn release(&self, index: usize, fence: Option<OwnedFd>) {
        self.images().release(index, fence);
        self.changed.notify_one();
    }
}

/// Null handles stand for what is not created yet.
#[derive(Default)]
struct Slot {
    image: vk::Image,
    memory: vk::DeviceMemory,
    /// Signalled by the driver when the image is rendered, then exported.
    rendered: vk::Semaphore,
    shared: Option<WlBuffer>,
    pixels: Option<Buffer>,
}

pub struct Swapchain {
    device: Arc<Device>,
    link: Arc<Link>,
    shared: Arc<Shared>,
    slots: Vec<Slot>,
    size: (i32, i32),
    mode: AtomicI32,
    /// Replaced by a newer swapchain.
    is_retired: AtomicBool,
}

impl Swapchain {
    /// # Safety
    /// `info` must be valid for `device`.
    pub unsafe fn new(
        device: Arc<Device>,
        link: Arc<Link>,
        info: &vk::SwapchainCreateInfoKHR<'_>,
    ) -> Result<Self, vk::Result> {
        let count = info.min_image_count.max(MIN_IMAGES) as usize;
        let size = |length: u32| {
            i32::try_from(length)
                .ok()
                .filter(|&length| length > 0)
                .ok_or(vk::Result::ERROR_INITIALIZATION_FAILED)
        };
        let mut swapchain = Self {
            device,
            link,
            shared: Arc::new(Shared {
                images: Mutex::new(Images::new(count)),
                changed: Condvar::new(),
            }),
            slots: Vec::with_capacity(count),
            size: (
                size(info.image_extent.width)?,
                size(info.image_extent.height)?,
            ),
            mode: AtomicI32::new(info.present_mode.as_raw()),
            is_retired: AtomicBool::new(false),
        };
        for index in 0..count {
            // Dropping the swapchain destroys what was created before a failure.
            swapchain.slots.push(Slot::default());
            // SAFETY: valid according to the caller.
            unsafe { swapchain.fill(index, info) }?;
        }
        Ok(swapchain)
    }

    /// # Safety
    /// `info` must be valid for the device.
    unsafe fn fill(
        &mut self,
        index: usize,
        info: &vk::SwapchainCreateInfoKHR<'_>,
    ) -> Result<(), vk::Result> {
        let device = &self.device;
        let slot = &mut self.slots[index];
        // SAFETY: the chain is valid according to the caller.
        let formats = unsafe {
            chain::find(
                info.p_next,
                vk::StructureType::IMAGE_FORMAT_LIST_CREATE_INFO,
            )
            .map(|list| *list.cast::<vk::ImageFormatListCreateInfo>())
        };
        let mut external = vk::ExternalMemoryImageCreateInfo::default()
            .handle_types(vk::ExternalMemoryHandleTypeFlags::ANDROID_HARDWARE_BUFFER_ANDROID);
        let mut create = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(info.image_format)
            .extent(vk::Extent3D {
                width: info.image_extent.width,
                height: info.image_extent.height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(info.image_array_layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(info.image_usage)
            .push_next(&mut external);
        create.sharing_mode = info.image_sharing_mode;
        create.queue_family_index_count = info.queue_family_index_count;
        create.p_queue_family_indices = info.p_queue_family_indices;
        let mut formats = formats.map(|list| vk::ImageFormatListCreateInfo {
            p_next: std::ptr::null(),
            ..list
        });
        if info
            .flags
            .contains(vk::SwapchainCreateFlagsKHR::MUTABLE_FORMAT)
        {
            create.flags |=
                vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE;
            if let Some(formats) = &mut formats {
                create = create.push_next(formats);
            }
        }
        let usage = device.buffer_usage(&create);
        let pixels = Buffer::allocate(self.size, info.image_format, usage)
            .ok_or(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY)?;
        let pixels = slot.pixels.insert(pixels);

        let mut properties = vk::AndroidHardwareBufferPropertiesANDROID::default();
        // SAFETY: the structures are valid for the calls. The driver takes its own
        // reference to the buffer, which can only hold this image.
        unsafe {
            slot.image = device.raw.create_image(&create, None)?;
            device
                .buffers
                .get_android_hardware_buffer_properties(pixels.as_ptr(), &mut properties)?;
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(slot.image);
            let mut import =
                vk::ImportAndroidHardwareBufferInfoANDROID::default().buffer(pixels.as_ptr());
            let allocate = vk::MemoryAllocateInfo::default()
                .allocation_size(properties.allocation_size)
                .memory_type_index(properties.memory_type_bits.trailing_zeros())
                .push_next(&mut dedicated)
                .push_next(&mut import);
            slot.memory = device.raw.allocate_memory(&allocate, None)?;
            device.raw.bind_image_memory(slot.image, slot.memory, 0)?;
            let mut export = vk::ExportSemaphoreCreateInfo::default()
                .handle_types(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD);
            slot.rendered = device.raw.create_semaphore(
                &vk::SemaphoreCreateInfo::default().push_next(&mut export),
                None,
            )?;
        }
        let image = ImageRef {
            swapchain: Arc::downgrade(&self.shared),
            index,
        };
        slot.shared = Some(
            self.link
                .create_buffer(pixels, self.size, image)
                .map_err(|_| vk::Result::ERROR_SURFACE_LOST_KHR)?,
        );
        Ok(())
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

    /// Waits for an image. `semaphore` and `fence` will be signalled once the
    /// display stopped reading it; both may be null.
    pub fn acquire(
        &self,
        timeout: u64,
        semaphore: vk::Semaphore,
        fence: vk::Fence,
    ) -> Result<u32, vk::Result> {
        // `None` is a wait without end.
        let deadline = Instant::now().checked_add(Duration::from_nanos(timeout));
        let deadline = deadline.filter(|_| timeout != u64::MAX);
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
            if self.link.is_lost() {
                return Err(vk::Result::ERROR_SURFACE_LOST_KHR);
            }
            let left = deadline.map_or(LIVENESS, |deadline| {
                deadline.saturating_duration_since(Instant::now())
            });
            if left.is_zero() {
                return Err(vk::Result::TIMEOUT);
            }
            images = self
                .shared
                .changed
                .wait_timeout(images, left.min(LIVENESS))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        };
        drop(images);
        match self.signal(released, semaphore, fence) {
            Ok(()) => Ok(index as u32),
            Err(error) => {
                self.give_up(index as u32);
                Err(error)
            }
        }
    }

    /// Makes `semaphore` and `fence` follow `released`, or signals them if there
    /// is nothing to wait for.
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
        // By specification, -1 is a fence signalled already.
        let raw = |fence: &Option<OwnedFd>| fence.as_ref().map_or(-1, AsRawFd::as_raw_fd);
        if semaphore != vk::Semaphore::null() {
            let released = copy(&released)?;
            let import = vk::ImportSemaphoreFdInfoKHR::default()
                .semaphore(semaphore)
                .flags(vk::SemaphoreImportFlags::TEMPORARY)
                .handle_type(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD)
                .fd(raw(&released));
            // SAFETY: the semaphore is valid according to the application.
            unsafe { self.device.semaphores.import_semaphore_fd(&import) }?;
            // On success, the driver closes the descriptor.
            let _ = released.map(IntoRawFd::into_raw_fd);
        }
        if fence != vk::Fence::null() {
            let import = vk::ImportFenceFdInfoKHR::default()
                .fence(fence)
                .flags(vk::FenceImportFlags::TEMPORARY)
                .handle_type(vk::ExternalFenceHandleTypeFlags::SYNC_FD)
                .fd(raw(&released));
            // SAFETY: the fence is valid according to the application.
            unsafe { self.device.fences.import_fence_fd(&import) }?;
            let _ = released.map(IntoRawFd::into_raw_fd);
        }
        Ok(())
    }

    /// Displays an image once `waits` are signalled. `done` is signalled when
    /// they may be reused, unless it is null.
    ///
    /// # Safety
    /// All handles must be valid, and `queue` not used by another thread.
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
        let Some(shared) = &slot.shared else {
            return Err(vk::Result::ERROR_OUT_OF_DATE_KHR);
        };
        let stages = vec![vk::PipelineStageFlags::ALL_COMMANDS; waits.len()];
        let signals = [slot.rendered];
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(waits)
            .wait_dst_stage_mask(&stages)
            .signal_semaphores(&signals);
        let export = vk::SemaphoreGetFdInfoKHR::default()
            .semaphore(slot.rendered)
            .handle_type(vk::ExternalSemaphoreHandleTypeFlags::SYNC_FD);
        // SAFETY: valid according to the caller. Exporting resets the semaphore,
        // ready for the next frame.
        let rendered = unsafe {
            self.device.raw.queue_submit(queue, &[submit], done)?;
            self.device.semaphores.get_semaphore_fd(&export)?
        };
        // SAFETY: the driver gives the descriptor away, -1 meaning none.
        let rendered = (rendered >= 0).then(|| unsafe { OwnedFd::from_raw_fd(rendered) });
        if !self.shared.images().present(index as usize) {
            return Err(vk::Result::ERROR_OUT_OF_DATE_KHR);
        }
        self.link
            .present(Submission {
                buffer: shared,
                size: self.size,
                rendered,
                present_id,
                is_paced: self.mode.load(Ordering::Relaxed) == vk::PresentModeKHR::FIFO.as_raw(),
            })
            .map_err(|_| vk::Result::ERROR_SURFACE_LOST_KHR)
    }

    pub fn wait_for_present(&self, present_id: u64, timeout: u64) -> vk::Result {
        // About a century: enough for the longest game.
        let timeout = Duration::from_nanos(timeout.min(u64::MAX / 4));
        match self.link.wait_for_present(present_id, timeout) {
            Some(true) => vk::Result::SUCCESS,
            Some(false) => vk::Result::TIMEOUT,
            None => vk::Result::ERROR_SURFACE_LOST_KHR,
        }
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        for slot in &self.slots {
            if let Some(buffer) = &slot.shared {
                buffer.destroy();
            }
            // SAFETY: the application must have stopped using the images; null
            // handles are ignored.
            unsafe {
                self.device.raw.destroy_semaphore(slot.rendered, None);
                self.device.raw.destroy_image(slot.image, None);
                self.device.raw.free_memory(slot.memory, None);
            }
        }
    }
}

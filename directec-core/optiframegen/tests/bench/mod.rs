// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! A real driver, and images to give to it.

#![allow(dead_code)]
use ash::vk;
use std::sync::Mutex;

pub const FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
pub const IDLE: vk::ImageLayout = vk::ImageLayout::GENERAL;

pub type Color = [f32; 3];

pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut value = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    value = (value ^ seed).wrapping_mul(0xC2B2_AE3D);
    value ^= value >> 15;
    value = value.wrapping_mul(0x27D4_EB2F);
    (value ^ (value >> 13)) as f32 / u32::MAX as f32
}

/// Smooth random spots, `size` pixels wide.
pub fn spots(x: f32, y: f32, size: f32, seed: u32) -> f32 {
    let (x, y) = (x / size, y / size);
    let (left, top) = (x.floor(), y.floor());
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (smooth(x - left), smooth(y - top));
    let at = |dx, dy| hash(left as i32 + dx, top as i32 + dy, seed);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(at(0, 0), at(1, 0), u), mix(at(0, 1), at(1, 1), u), v)
}

/// Large shapes with finer and finer details, like a landscape.
pub fn landscape(x: f32, y: f32, seed: u32) -> Color {
    let base = 0.45 * spots(x, y, 90.0, seed)
        + 0.3 * spots(x, y, 31.0, seed + 1)
        + 0.17 * spots(x, y, 11.0, seed + 2)
        + 0.08 * spots(x, y, 4.0, seed + 3);
    let tint = spots(x, y, 140.0, seed + 4);
    let level = ((base - 0.5) * 1.9 + 0.5).clamp(0.0, 1.0);
    [
        level,
        level * (0.6 + 0.4 * tint),
        level * (1.0 - 0.5 * tint),
    ]
}

pub struct Gpu {
    _entry: ash::Entry,
    instance: ash::Instance,
    pub device: ash::Device,
    pub memory: vk::PhysicalDeviceMemoryProperties,
    queue: vk::Queue,
    pool: vk::CommandPool,
}

/// Drivers do not all like several devices at once in a process.
pub static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

impl Gpu {
    /// `None` on a machine without Vulkan, unless `DIRECTEC_NEEDS_GPU` is set.
    pub fn new() -> Option<Self> {
        // SAFETY: the library of the system.
        let entry = unsafe { ash::Entry::load() };
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) if std::env::var_os("DIRECTEC_NEEDS_GPU").is_none() => {
                eprintln!("not tested, there is no Vulkan here: {error}");
                return None;
            }
            Err(error) => panic!("{error}"),
        };
        // SAFETY: called as specified, with valid structures.
        unsafe {
            let instance = entry.create_instance(&Default::default(), None).unwrap();
            let devices = instance.enumerate_physical_devices().unwrap();
            let physical = devices[0];
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|family| family.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .unwrap() as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let create = vk::DeviceCreateInfo::default().queue_create_infos(&queues);
            let device = instance.create_device(physical, &create, None).unwrap();
            let pool = vk::CommandPoolCreateInfo::default().queue_family_index(family);
            Some(Self {
                memory: instance.get_physical_device_memory_properties(physical),
                queue: device.get_device_queue(family, 0),
                pool: device.create_command_pool(&pool, None).unwrap(),
                _entry: entry,
                instance,
                device,
            })
        }
    }

    fn allocate(
        &self,
        needs: vk::MemoryRequirements,
        wanted: vk::MemoryPropertyFlags,
    ) -> vk::DeviceMemory {
        let kinds = self.memory.memory_types_as_slice();
        let index = (kinds.iter().enumerate())
            .position(|(index, kind)| {
                needs.memory_type_bits & (1 << index) != 0 && kind.property_flags.contains(wanted)
            })
            .unwrap();
        let info = vk::MemoryAllocateInfo::default()
            .allocation_size(needs.size)
            .memory_type_index(index as u32);
        // SAFETY: valid structures.
        unsafe { self.device.allocate_memory(&info, None).unwrap() }
    }

    pub fn image(
        &self,
        size: vk::Extent2D,
        usage: vk::ImageUsageFlags,
    ) -> (vk::Image, vk::DeviceMemory) {
        let create = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(FORMAT)
            .extent(size.into())
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .usage(usage);
        // SAFETY: valid structures.
        unsafe {
            let image = self.device.create_image(&create, None).unwrap();
            let needs = self.device.get_image_memory_requirements(image);
            let memory = self.allocate(needs, vk::MemoryPropertyFlags::DEVICE_LOCAL);
            self.device.bind_image_memory(image, memory, 0).unwrap();
            (image, memory)
        }
    }

    pub fn destroy(&self, image: vk::Image, memory: vk::DeviceMemory) {
        // SAFETY: nothing uses the image any more.
        unsafe {
            self.device.destroy_image(image, None);
            self.device.free_memory(memory, None);
        }
    }

    pub fn run(&self, record: impl FnOnce(vk::CommandBuffer)) {
        let device = &self.device;
        let allocate = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.pool)
            .command_buffer_count(1);
        // SAFETY: valid structures, and everything is over before returning.
        unsafe {
            let buffers = device.allocate_command_buffers(&allocate).unwrap();
            device
                .begin_command_buffer(buffers[0], &Default::default())
                .unwrap();
            record(buffers[0]);
            device.end_command_buffer(buffers[0]).unwrap();
            let submit = vk::SubmitInfo::default().command_buffers(&buffers);
            device
                .queue_submit(self.queue, &[submit], vk::Fence::null())
                .unwrap();
            device.queue_wait_idle(self.queue).unwrap();
            device.free_command_buffers(self.pool, &buffers);
        }
    }

    pub fn turn(
        &self,
        commands: vk::CommandBuffer,
        image: vk::Image,
        from: vk::ImageLayout,
        to: vk::ImageLayout,
    ) {
        let all = vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE;
        let barrier = vk::ImageMemoryBarrier::default()
            .image(image)
            .old_layout(from)
            .new_layout(to)
            .src_access_mask(all)
            .dst_access_mask(all)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            });
        let stage = vk::PipelineStageFlags::ALL_COMMANDS;
        // SAFETY: valid structures.
        unsafe {
            self.device.cmd_pipeline_barrier(
                commands,
                stage,
                stage,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier],
            );
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // SAFETY: nothing is left.
        unsafe {
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

pub fn bytes(size: vk::Extent2D) -> usize {
    (size.width * size.height * 4) as usize
}

fn region(size: vk::Extent2D) -> vk::BufferImageCopy {
    vk::BufferImageCopy::default()
        .image_subresource(vk::ImageSubresourceLayers {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            mip_level: 0,
            base_array_layer: 0,
            layer_count: 1,
        })
        .image_extent(size.into())
}

/// Memory that both the test and the driver see.
pub struct Exchange<'a> {
    gpu: &'a Gpu,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    mapped: *mut u8,
    length: usize,
}

impl<'a> Exchange<'a> {
    pub fn new(gpu: &'a Gpu, length: usize) -> Self {
        let device = &gpu.device;
        let create = vk::BufferCreateInfo::default()
            .size(length as u64)
            .usage(vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST);
        let visible =
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        // SAFETY: valid structures.
        unsafe {
            let buffer = device.create_buffer(&create, None).unwrap();
            let memory = gpu.allocate(device.get_buffer_memory_requirements(buffer), visible);
            device.bind_buffer_memory(buffer, memory, 0).unwrap();
            let mapped = device
                .map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
                .unwrap()
                .cast();
            Self {
                gpu,
                buffer,
                memory,
                mapped,
                length,
            }
        }
    }

    pub fn upload(&self, image: vk::Image, size: vk::Extent2D, pixels: &[u8]) {
        assert!(pixels.len() == bytes(size) && pixels.len() <= self.length);
        let copy = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
        // SAFETY: the sizes were checked, and `run` waits for the end of the copy.
        unsafe {
            (self.mapped).copy_from_nonoverlapping(pixels.as_ptr(), pixels.len());
            self.gpu.run(|commands| {
                (self.gpu).turn(commands, image, vk::ImageLayout::UNDEFINED, copy);
                let regions = [region(size)];
                (self.gpu.device).cmd_copy_buffer_to_image(
                    commands,
                    self.buffer,
                    image,
                    copy,
                    &regions,
                );
                self.gpu.turn(commands, image, copy, IDLE);
            });
        }
    }

    pub fn download(&self, image: vk::Image, size: vk::Extent2D) -> Vec<u8> {
        assert!(bytes(size) <= self.length);
        // SAFETY: as above.
        unsafe {
            self.gpu.run(|commands| {
                let regions = [region(size)];
                (self.gpu.device).cmd_copy_image_to_buffer(
                    commands,
                    image,
                    IDLE,
                    self.buffer,
                    &regions,
                );
            });
            std::slice::from_raw_parts(self.mapped, bytes(size)).to_vec()
        }
    }
}

impl Drop for Exchange<'_> {
    fn drop(&mut self) {
        // SAFETY: no copy is running.
        unsafe {
            self.gpu.device.destroy_buffer(self.buffer, None);
            self.gpu.device.free_memory(self.memory, None);
        }
    }
}

/// In decibels: 6 more is half the error.
pub fn likeness(one: &[u8], other: &[u8], width: usize, within: impl Fn(f32, f32) -> bool) -> f64 {
    let (mut sum, mut count) = (0.0, 0.0);
    for (index, (a, b)) in one.chunks(4).zip(other.chunks(4)).enumerate() {
        if within((index % width) as f32 + 0.5, (index / width) as f32 + 0.5) {
            for channel in 0..3 {
                sum += (f64::from(a[channel]) - f64::from(b[channel])).powi(2);
                count += 1.0;
            }
        }
    }
    let error: f64 = sum / count;
    (10.0 * (255.0 * 255.0 / error.max(1e-3)).log10()).min(99.0)
}

/// Writes an image where `DIRECTEC_PICTURES` says, to look at it.
pub fn keep_picture(name: &str, pixels: &[u8], size: vk::Extent2D) {
    if let Some(folder) = std::env::var_os("DIRECTEC_PICTURES") {
        let path = std::path::Path::new(&folder).join(format!("{name}.ppm"));
        let mut file = format!("P6 {} {} 255\n", size.width, size.height).into_bytes();
        file.extend(pixels.chunks(4).flat_map(|pixel| &pixel[..3]));
        std::fs::write(path, file).unwrap();
    }
}

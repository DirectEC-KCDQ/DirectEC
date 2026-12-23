// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Textures decoded here and by a real driver, compared pixel by pixel.

use ash::vk::{self, Format};
use directec_bcn::{Decoder, Kind, Origin, Used};
use std::sync::{Mutex, PoisonError};

/// Drivers do not all like several devices at once in a process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const WHOLE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: vk::REMAINING_ARRAY_LAYERS,
};
const TARGET: vk::ImageLayout = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
const READABLE: vk::ImageLayout = vk::ImageLayout::GENERAL;

struct Gpu {
    _entry: ash::Entry,
    instance: ash::Instance,
    device: ash::Device,
    kinds: vk::PhysicalDeviceMemoryProperties,
    /// How far from the exact formula of BC1 to BC5 it may be: cards mix with simpler
    /// shares, such as 5/8 for 3/5, but not a driver without a card.
    rounding: f32,
    queue: vk::Queue,
    pool: vk::CommandPool,
    /// To read the images.
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    sets: vk::DescriptorPool,
}

struct Buffer {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    mapped: *mut u8,
}

impl Gpu {
    /// `None` on a machine that cannot do this test, unless `DIRECTEC_NEEDS_GPU` is set.
    fn new() -> Option<Self> {
        let is_needed = std::env::var_os("DIRECTEC_NEEDS_GPU").is_some();
        // SAFETY: the library of the system.
        let entry = match unsafe { ash::Entry::load() } {
            Ok(entry) => entry,
            Err(error) => {
                assert!(!is_needed, "{error}");
                eprintln!("not tested, there is no Vulkan here: {error}");
                return None;
            }
        };
        // SAFETY: called as specified, with valid structures.
        unsafe {
            let program = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
            let create = vk::InstanceCreateInfo::default().application_info(&program);
            let instance = entry.create_instance(&create, None).unwrap();
            let physical = instance.enumerate_physical_devices().unwrap()[0];
            let has = instance.get_physical_device_features(physical);
            assert_eq!(
                has.texture_compression_bc,
                vk::TRUE,
                "nothing to compare with"
            );
            let family = (instance.get_physical_device_queue_family_properties(physical))
                .iter()
                .position(|family| family.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .unwrap() as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let features = vk::PhysicalDeviceFeatures::default().texture_compression_bc(true);
            let mut addresses = vk::PhysicalDeviceBufferDeviceAddressFeatures::default()
                .buffer_device_address(true);
            let create = vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_features(&features)
                .push_next(&mut addresses);
            let device = instance.create_device(physical, &create, None).unwrap();
            let pool = vk::CommandPoolCreateInfo::default().queue_family_index(family);

            let binding = |index, kind| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(index)
                    .descriptor_type(kind)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::COMPUTE)
            };
            let bindings = [
                binding(0, vk::DescriptorType::SAMPLED_IMAGE),
                binding(1, vk::DescriptorType::STORAGE_BUFFER),
            ];
            let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
            let set_layout = device.create_descriptor_set_layout(&info, None).unwrap();
            let layouts = [set_layout];
            let info = vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts);
            let layout = device.create_pipeline_layout(&info, None).unwrap();
            let code = compile(include_str!("read.wgsl"));
            let info = vk::ShaderModuleCreateInfo::default().code(&code);
            let module = device.create_shader_module(&info, None).unwrap();
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(module)
                .name(c"main");
            let info = vk::ComputePipelineCreateInfo::default()
                .stage(stage)
                .layout(layout);
            let cache = vk::PipelineCache::null();
            let pipeline = device.create_compute_pipelines(cache, &[info], None);
            device.destroy_shader_module(module, None);
            let sizes = [
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::SAMPLED_IMAGE,
                    descriptor_count: 1,
                },
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::STORAGE_BUFFER,
                    descriptor_count: 1,
                },
            ];
            let info = vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&sizes);
            Some(Self {
                kinds: instance.get_physical_device_memory_properties(physical),
                rounding: match instance
                    .get_physical_device_properties(physical)
                    .device_type
                {
                    vk::PhysicalDeviceType::CPU => 2.5 / 255.0,
                    _ => 1.0 / 16.0,
                },
                queue: device.get_device_queue(family, 0),
                pool: device.create_command_pool(&pool, None).unwrap(),
                set_layout,
                layout,
                pipeline: pipeline.unwrap()[0],
                sets: device.create_descriptor_pool(&info, None).unwrap(),
                _entry: entry,
                instance,
                device,
            })
        }
    }

    fn decoder(&self) -> Decoder {
        let address = self.device.fp_v1_2().get_buffer_device_address;
        // SAFETY: the device is alive, with this feature.
        unsafe { Decoder::new(&self.device, self.kinds, address) }.unwrap()
    }

    fn allocate(
        &self,
        needs: vk::MemoryRequirements,
        wanted: vk::MemoryPropertyFlags,
    ) -> vk::DeviceMemory {
        let kinds = self.kinds.memory_types_as_slice();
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

    fn buffer(&self, size: usize) -> Buffer {
        let info = vk::BufferCreateInfo::default()
            .size(size as u64)
            .usage(vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::STORAGE_BUFFER);
        let visible =
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        // SAFETY: valid structures.
        unsafe {
            let buffer = self.device.create_buffer(&info, None).unwrap();
            let memory = self.allocate(self.device.get_buffer_memory_requirements(buffer), visible);
            self.device.bind_buffer_memory(buffer, memory, 0).unwrap();
            let flags = vk::MemoryMapFlags::empty();
            let mapped = self.device.map_memory(memory, 0, vk::WHOLE_SIZE, flags);
            Buffer {
                buffer,
                memory,
                mapped: mapped.unwrap().cast(),
            }
        }
    }

    fn filled(&self, content: &[u8]) -> Buffer {
        let buffer = self.buffer(content.len());
        // SAFETY: the memory is mapped, and as large.
        unsafe { (buffer.mapped).copy_from_nonoverlapping(content.as_ptr(), content.len()) };
        buffer
    }

    fn drop_buffer(&self, buffer: &Buffer) {
        // SAFETY: nothing uses it any more.
        unsafe {
            self.device.destroy_buffer(buffer.buffer, None);
            self.device.free_memory(buffer.memory, None);
        }
    }

    fn image(&self, format: Format, extent: vk::Extent2D, layers: u32) -> Image<'_> {
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(extent.into())
            .mip_levels(1)
            .array_layers(layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .usage(
                vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::TRANSFER_DST
                    | vk::ImageUsageFlags::TRANSFER_SRC,
            );
        // SAFETY: valid structures.
        unsafe {
            let image = self.device.create_image(&info, None).unwrap();
            let needs = self.device.get_image_memory_requirements(image);
            let memory = self.allocate(needs, vk::MemoryPropertyFlags::DEVICE_LOCAL);
            self.device.bind_image_memory(image, memory, 0).unwrap();
            Image {
                gpu: self,
                image,
                memory,
                format,
                extent,
            }
        }
    }

    fn run(&self, record: impl FnOnce(vk::CommandBuffer)) {
        let device = &self.device;
        let allocate = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.pool)
            .command_buffer_count(1);
        // SAFETY: valid structures, and everything is over before returning.
        unsafe {
            let buffers = device.allocate_command_buffers(&allocate).unwrap();
            let begin = vk::CommandBufferBeginInfo::default();
            device.begin_command_buffer(buffers[0], &begin).unwrap();
            record(buffers[0]);
            device.end_command_buffer(buffers[0]).unwrap();
            let submit = vk::SubmitInfo::default().command_buffers(&buffers);
            (device.queue_submit(self.queue, &[submit], vk::Fence::null())).unwrap();
            device.queue_wait_idle(self.queue).unwrap();
            device.free_command_buffers(self.pool, &buffers);
        }
    }

    fn turn(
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
            .subresource_range(WHOLE);
        let stage = vk::PipelineStageFlags::ALL_COMMANDS;
        let flags = vk::DependencyFlags::empty();
        // SAFETY: valid structures.
        unsafe {
            (self.device).cmd_pipeline_barrier(commands, stage, stage, flags, &[], &[], &[barrier]);
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // SAFETY: nothing is left.
        unsafe {
            self.device.destroy_descriptor_pool(self.sets, None);
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            (self.device).destroy_descriptor_set_layout(self.set_layout, None);
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

struct Image<'a> {
    gpu: &'a Gpu,
    image: vk::Image,
    memory: vk::DeviceMemory,
    format: Format,
    extent: vk::Extent2D,
}

impl Image<'_> {
    /// Fills it by the copy of `record`, which finds it ready for this.
    fn fill(&self, record: impl FnOnce(vk::CommandBuffer)) {
        self.gpu.run(|commands| {
            let from = vk::ImageLayout::UNDEFINED;
            self.gpu.turn(commands, self.image, from, TARGET);
            record(commands);
            self.gpu.turn(commands, self.image, TARGET, READABLE);
        });
    }

    fn pixels(&self, layer: u32) -> Vec<[f32; 4]> {
        let gpu = self.gpu;
        let count = (self.extent.width * self.extent.height) as usize;
        let output = gpu.buffer(count * 16);
        let info = vk::ImageViewCreateInfo::default()
            .image(self.image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(self.format)
            .subresource_range(vk::ImageSubresourceRange {
                base_array_layer: layer,
                layer_count: 1,
                ..WHOLE
            });
        // SAFETY: valid structures, and `run` waits for the end.
        unsafe {
            let view = gpu.device.create_image_view(&info, None).unwrap();
            let layouts = [gpu.set_layout];
            let info = vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(gpu.sets)
                .set_layouts(&layouts);
            let sets = gpu.device.allocate_descriptor_sets(&info).unwrap();
            let images = [vk::DescriptorImageInfo::default()
                .image_view(view)
                .image_layout(READABLE)];
            let buffers = [vk::DescriptorBufferInfo::default()
                .buffer(output.buffer)
                .range(vk::WHOLE_SIZE)];
            let write = |binding| {
                vk::WriteDescriptorSet::default()
                    .dst_set(sets[0])
                    .dst_binding(binding)
            };
            let writes = [
                write(0)
                    .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                    .image_info(&images),
                write(1)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(&buffers),
            ];
            gpu.device.update_descriptor_sets(&writes, &[]);
            gpu.run(|commands| {
                let point = vk::PipelineBindPoint::COMPUTE;
                gpu.device.cmd_bind_pipeline(commands, point, gpu.pipeline);
                (gpu.device).cmd_bind_descriptor_sets(commands, point, gpu.layout, 0, &sets, &[]);
                let [across, down] =
                    [self.extent.width, self.extent.height].map(|size| size.div_ceil(8));
                gpu.device.cmd_dispatch(commands, across, down, 1);
            });
            let pixels = std::slice::from_raw_parts(output.mapped.cast(), count).to_vec();
            let flags = vk::DescriptorPoolResetFlags::empty();
            gpu.device.reset_descriptor_pool(gpu.sets, flags).unwrap();
            gpu.device.destroy_image_view(view, None);
            gpu.drop_buffer(&output);
            pixels
        }
    }
}

impl Drop for Image<'_> {
    fn drop(&mut self) {
        // SAFETY: nothing uses it any more.
        unsafe {
            self.gpu.device.destroy_image(self.image, None);
            self.gpu.device.free_memory(self.memory, None);
        }
    }
}

fn compile(source: &str) -> Vec<u32> {
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    let module = naga::front::wgsl::parse_str(source).unwrap();
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap();
    let options = naga::back::spv::Options::default();
    naga::back::spv::write_vec(&module, &info, &options, None).unwrap()
}

/// Always the same bytes, without any order.
fn noise(count: usize) -> Vec<u8> {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 32) as u8
    };
    (0..count).map(|_| next()).collect()
}

/// Blocks of every mode of the format, in equal numbers.
fn blocks(kind: Kind, count: usize) -> Vec<u8> {
    let size = kind.block() as usize;
    let mut bytes = noise(count * size);
    for (index, block) in bytes.chunks_mut(size).enumerate() {
        match kind {
            Kind::Bc7 => {
                let mode = index % 9;
                // The last one does not exist.
                block[0] = if mode == 8 {
                    0
                } else {
                    (block[0] & (0xffu16 << (mode + 1)) as u8) | 1 << mode
                };
            }
            Kind::Bc6 | Kind::Bc6Signed => {
                let mode = (index % 34) as u8;
                block[0] = match mode {
                    0..=1 => (block[0] & !3) | mode,
                    _ => (block[0] & !31) | 2 | (mode & 1) | ((mode - 2) >> 1 & 7) << 2,
                };
            }
            Kind::Bc4Signed | Kind::Bc5Signed => {
                for half in block.chunks_mut(8) {
                    // Drivers do not agree on the order of -127 and -128.
                    half[..2]
                        .iter_mut()
                        .for_each(|end| *end = (*end).max(1) ^ 0x80);
                }
            }
            // Both orders of the ends matter, and their equality.
            _ if index % 16 == 0 => block.copy_within(size - 8..size - 6, size - 6),
            _ => {}
        }
    }
    bytes
}

fn layers(count: u32) -> vk::ImageSubresourceLayers {
    vk::ImageSubresourceLayers {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        mip_level: 0,
        base_array_layer: 0,
        layer_count: count,
    }
}

/// The largest difference in each channel, and where.
fn difference(ours: &[[f32; 4]], theirs: &[[f32; 4]]) -> [(f32, usize); 4] {
    let mut worst = [(0.0, 0); 4];
    for (index, (one, other)) in ours.iter().zip(theirs).enumerate() {
        for channel in 0..4 {
            // The largest blocks of BC6 are infinite.
            if one[channel] == other[channel] {
                continue;
            }
            let far = (one[channel] - other[channel]).abs();
            if far > worst[channel].0 || far.is_nan() {
                worst[channel] = (far, index);
            }
        }
    }
    worst
}

/// The same copy, to an image the driver decodes and to one that we fill.
fn both(
    gpu: &Gpu,
    format: Format,
    extent: vk::Extent2D,
    count: u32,
    content: &[u8],
    regions: &[vk::BufferImageCopy],
) -> [Vec<Vec<[f32; 4]>>; 2] {
    let decoder = gpu.decoder();
    let source = gpu.filled(content);
    let theirs = gpu.image(format, extent, count);
    // SAFETY: valid copies.
    theirs.fill(|commands| unsafe {
        let image = theirs.image;
        (gpu.device).cmd_copy_buffer_to_image(commands, source.buffer, image, TARGET, regions);
    });
    let ours = gpu.image(Kind::decoded(format), extent, count);
    let mut used = Used::default();
    let kind = Kind::of(format).unwrap();
    // SAFETY: as above.
    ours.fill(|commands| unsafe {
        let origin = Origin::Buffer(source.buffer, regions);
        let image = (ours.image, TARGET);
        (decoder.copy(commands, kind, origin, image, &mut used)).unwrap();
    });
    let pixels =
        [&ours, &theirs].map(|image| (0..count).map(|layer| image.pixels(layer)).collect());
    // SAFETY: `fill` waits for the end.
    unsafe {
        decoder.release(used);
        decoder.destroy();
    }
    gpu.drop_buffer(&source);
    pixels
}

#[test]
fn every_format_is_as_the_driver_reads_it() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(gpu) = Gpu::new() else {
        return;
    };
    let extent = vk::Extent2D {
        width: 1024,
        height: 512,
    };
    let count = (extent.width * extent.height / 16) as usize;
    let mut wrong = Vec::new();
    for format in Kind::FORMATS {
        let kind = Kind::of(format).unwrap();
        let content = blocks(kind, count);
        let region = vk::BufferImageCopy::default()
            .image_subresource(layers(1))
            .image_extent(extent.into());
        let [ours, theirs] = both(&gpu, format, extent, 1, &content, &[region]);
        let worst = difference(&ours[0], &theirs[0]);
        // BC6 and BC7 are exact by definition.
        let limit = match kind {
            Kind::Bc6 | Kind::Bc6Signed => 0.0,
            Kind::Bc7 if Kind::decoded(format) == Format::R8G8B8A8_UNORM => 0.0,
            // From -1 to 1, and not from 0.
            Kind::Bc4Signed | Kind::Bc5Signed => 2.0 * gpu.rounding,
            _ => gpu.rounding,
        };
        println!("{format:?}: {worst:?}");
        if worst.iter().any(|&(far, _)| far.is_nan() || far > limit) {
            let (_, index) = worst
                .into_iter()
                .fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a });
            let (x, y) = (index as u32 % extent.width, index as u32 / extent.width);
            let block = (y / 4 * extent.width / 4 + x / 4) as usize;
            let size = kind.block() as usize;
            let bytes = &content[block * size..(block + 1) * size];
            wrong.push(format!(
                "{format:?} pixel {},{} of {bytes:02x?}: {:?} and not {:?}",
                x % 4,
                y % 4,
                ours[0][index],
                theirs[0][index]
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Exact in every format, so that any misplaced block is seen.
const EXACT: Format = Format::BC7_UNORM_BLOCK;

#[test]
fn blocks_go_where_the_game_wants() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(gpu) = Gpu::new() else {
        return;
    };
    let extent = vk::Extent2D {
        width: 90,
        height: 58,
    };
    let region = |offset, [x, y]: [i32; 2], [width, height]: [u32; 2]| {
        vk::BufferImageCopy::default()
            .buffer_offset(offset)
            .image_offset(vk::Offset3D { x, y, z: 0 })
            .image_extent(vk::Extent3D {
                width,
                height,
                depth: 1,
            })
    };
    let regions = [
        // All the layers at first, with room between the lines and between the layers.
        region(16, [0, 0], [90, 58])
            .image_subresource(layers(3))
            .buffer_row_length(128)
            .buffer_image_height(80),
        // Layers that follow each other, over a part of them.
        region(4096, [8, 4], [40, 20]).image_subresource(vk::ImageSubresourceLayers {
            base_array_layer: 1,
            ..layers(2)
        }),
        // The last blocks are cut.
        region(48, [88, 56], [2, 2]).image_subresource(layers(1)),
        region(160, [64, 0], [26, 8])
            .image_subresource(vk::ImageSubresourceLayers {
                base_array_layer: 2,
                ..layers(1)
            })
            .buffer_row_length(64),
    ];
    let content = blocks(Kind::Bc7, 32 * 20 * 3 + 64);
    // One after the other, as they cover each other.
    for count in 1..=regions.len() {
        let regions = &regions[count - 1..count];
        let first = regions[0].image_subresource;
        let [ours, theirs] = both(&gpu, EXACT, extent, 3, &content, regions);
        let written = |layer: usize, index: usize| {
            let (x, y) = (index as i32 % 90, index as i32 / 90);
            let (from, size) = (regions[0].image_offset, regions[0].image_extent);
            (first.base_array_layer..first.base_array_layer + first.layer_count)
                .contains(&(layer as u32))
                && (from.x..from.x + size.width as i32).contains(&x)
                && (from.y..from.y + size.height as i32).contains(&y)
        };
        for (layer, (ours, theirs)) in ours.iter().zip(&theirs).enumerate() {
            for (index, pair) in ours.iter().zip(theirs).enumerate() {
                // The rest of a new image is anything.
                assert!(
                    !written(layer, index) || pair.0 == pair.1,
                    "copy {count}, layer {layer}, pixel {index}: {pair:?}"
                );
            }
        }
    }
}

#[test]
fn a_game_may_compress_its_own_textures() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(gpu) = Gpu::new() else {
        return;
    };
    let (small, extent) = (
        vk::Extent2D {
            width: 24,
            height: 16,
        },
        vk::Extent2D {
            width: 96,
            height: 64,
        },
    );
    let content = blocks(Kind::Bc7, 24 * 16 * 2);
    let source = gpu.filled(&content);
    let from = gpu.image(Format::R32G32B32A32_UINT, small, 2);
    let region = vk::BufferImageCopy::default()
        .image_subresource(layers(2))
        .image_extent(small.into());
    // SAFETY: a valid copy.
    from.fill(|commands| unsafe {
        let image = from.image;
        (gpu.device).cmd_copy_buffer_to_image(commands, source.buffer, image, TARGET, &[region]);
    });
    let offset = |x, y| vk::Offset3D { x, y, z: 0 };
    let copies = [
        vk::ImageCopy::default()
            .src_subresource(layers(2))
            .dst_subresource(layers(2))
            .extent(small.into()),
        vk::ImageCopy::default()
            .src_subresource(vk::ImageSubresourceLayers {
                base_array_layer: 1,
                ..layers(1)
            })
            .src_offset(offset(3, 5))
            .dst_subresource(layers(1))
            .dst_offset(offset(16, 8))
            .extent(vk::Extent3D {
                width: 7,
                height: 4,
                depth: 1,
            }),
    ];
    let theirs = gpu.image(EXACT, extent, 2);
    let ours = gpu.image(Kind::decoded(EXACT), extent, 2);
    let decoder = gpu.decoder();
    let mut used = Used::default();
    for copy in &copies {
        let regions = std::slice::from_ref(copy);
        gpu.run(|commands| {
            for image in [&theirs, &ours] {
                let before = if std::ptr::eq(copy, &copies[0]) {
                    vk::ImageLayout::UNDEFINED
                } else {
                    READABLE
                };
                gpu.turn(commands, image.image, before, TARGET);
            }
            // SAFETY: valid copies.
            unsafe {
                (gpu.device).cmd_copy_image(
                    commands,
                    from.image,
                    READABLE,
                    theirs.image,
                    TARGET,
                    regions,
                );
                let origin = Origin::Image(from.image, READABLE, regions);
                let image = (ours.image, TARGET);
                (decoder.copy(commands, Kind::Bc7, origin, image, &mut used)).unwrap();
            }
            for image in [&theirs, &ours] {
                gpu.turn(commands, image.image, TARGET, READABLE);
            }
        });
    }
    for layer in 0..2 {
        assert!(ours.pixels(layer) == theirs.pixels(layer), "layer {layer}");
    }
    // SAFETY: `run` waits for the end.
    unsafe {
        decoder.release(used);
        decoder.destroy();
    }
    gpu.drop_buffer(&source);
}

#[test]
fn large_textures_share_little_memory() {
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(gpu) = Gpu::new() else {
        return;
    };
    let decoder = gpu.decoder();
    // 5 MB each once decoded, blocks included: more than fits at once.
    let extent = vk::Extent2D {
        width: 1024,
        height: 1024,
    };
    let count = 12;
    let content = blocks(Kind::Bc7, 256 * 256 + 256 * count);
    let source = gpu.filled(&content);
    let images: Vec<_> = (0..count)
        .map(|_| gpu.image(Kind::decoded(EXACT), extent, 1))
        .collect();
    let region = |index: usize| {
        vk::BufferImageCopy::default()
            .buffer_offset(index as u64 * 4096)
            .image_subresource(layers(1))
            .image_extent(extent.into())
    };
    let mut used = Used::default();
    // Twice, as command buffers are used again.
    for _ in 0..2 {
        gpu.run(|commands| {
            for (index, image) in images.iter().enumerate() {
                let undefined = vk::ImageLayout::UNDEFINED;
                gpu.turn(commands, image.image, undefined, TARGET);
                let regions = [region(index)];
                let origin = Origin::Buffer(source.buffer, &regions);
                let to = (image.image, TARGET);
                // SAFETY: a valid copy.
                unsafe {
                    (decoder.copy(commands, Kind::Bc7, origin, to, &mut used)).unwrap();
                }
                gpu.turn(commands, image.image, TARGET, READABLE);
            }
        });
        assert_eq!(used.memory(), 32 << 20);
        // SAFETY: `run` waits for the end.
        unsafe { decoder.release(std::mem::take(&mut used)) };
    }
    let theirs = gpu.image(EXACT, extent, 1);
    for (index, image) in images.iter().enumerate() {
        // SAFETY: a valid copy.
        theirs.fill(|commands| unsafe {
            (gpu.device).cmd_copy_buffer_to_image(
                commands,
                source.buffer,
                theirs.image,
                TARGET,
                &[region(index)],
            );
        });
        assert!(image.pixels(0) == theirs.pixels(0), "image {index}");
    }
    // SAFETY: as above.
    unsafe { decoder.destroy() };
    gpu.drop_buffer(&source);
}

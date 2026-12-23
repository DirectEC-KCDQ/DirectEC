// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! A game that uses compressed textures, with a real driver alone, then through the loader
//! that decodes them: it must see the same pixels.
#![cfg(target_os = "linux")]

use ash::vk::{self, Format};
use directec_vulkan::{install, vkGetInstanceProcAddr, Driver};

const READER: &str = "
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> output: array<vec4<f32>>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) at: vec3<u32>) {
    var first = 0u;
    for (var level = 0u; level < textureNumLevels(image); level++) {
        let size = textureDimensions(image, level);
        if all(at.xy < size) {
            output[first + at.y * size.x + at.x] = textureLoad(image, at.xy, level);
        }
        first += size.x * size.y;
    }
}
";
const SIZE: u32 = 60;
const LEVELS: u32 = 6;
/// 60, 30, 15, 7, 3 and 1 pixels wide.
const PIXELS: usize = 3600 + 900 + 225 + 49 + 9 + 1;
const COPIED: vk::ImageLayout = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
const ALL: vk::ImageLayout = vk::ImageLayout::GENERAL;

fn compile(source: &str) -> Vec<u32> {
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    let module = naga::front::wgsl::parse_str(source).unwrap();
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap();
    let options = naga::back::spv::Options::default();
    naga::back::spv::write_vec(&module, &info, &options, None).unwrap()
}

fn blocks(size: usize) -> Vec<u8> {
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut bytes = Vec::with_capacity(size);
    while bytes.len() < size {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        bytes.extend(state.to_le_bytes());
    }
    bytes
}

struct Seen {
    features: vk::Bool32,
    sampled: bool,
    drawn: bool,
    has_other_ways: bool,
    pixels: Vec<[f32; 4]>,
}

/// Everything a game does with a texture: `view` is the format it reads it in.
///
/// # Safety
/// The entry must be that of a working loader.
unsafe fn play(entry: &ash::Entry, view: Format) -> Seen {
    // SAFETY: called as specified, with valid structures.
    unsafe {
        let program = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let create = vk::InstanceCreateInfo::default().application_info(&program);
        let instance = entry.create_instance(&create, None).unwrap();
        let physical = instance.enumerate_physical_devices().unwrap()[0];
        let mut has = vk::PhysicalDeviceFeatures2::default();
        instance.get_physical_device_features2(physical, &mut has);
        let plain = instance.get_physical_device_features(physical);
        assert_eq!(
            plain.texture_compression_bc,
            has.features.texture_compression_bc
        );
        let format = Format::BC7_UNORM_BLOCK;
        let uses = instance.get_physical_device_format_properties(physical, format);
        let can = |usage| {
            let (kind, tiling) = (vk::ImageType::TYPE_2D, vk::ImageTiling::OPTIMAL);
            let flags = vk::ImageCreateFlags::empty();
            (instance.get_physical_device_image_format_properties(
                physical, format, kind, tiling, usage, flags,
            ))
            .is_ok()
        };
        let (sampled, drawn) = (
            can(vk::ImageUsageFlags::SAMPLED)
                && (uses.optimal_tiling_features)
                    .contains(vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR),
            can(vk::ImageUsageFlags::COLOR_ATTACHMENT),
        );
        // DXVK 3 describes textures without any view if it can.
        let extensions = instance.enumerate_device_extension_properties(physical);
        let has_other_ways = extensions.unwrap().iter().any(|found| {
            let name = found.extension_name_as_c_str().unwrap();
            [c"VK_EXT_descriptor_heap", c"VK_EXT_host_image_copy"].contains(&name)
        });
        let families = instance.get_physical_device_queue_family_properties(physical);
        assert!(!families.is_empty());

        let queues = [vk::DeviceQueueCreateInfo::default().queue_priorities(&[1.0])];
        let mut thirteen = vk::PhysicalDeviceVulkan13Features::default()
            .synchronization2(true)
            .maintenance4(true);
        let mut twelve = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
        let mut features = vk::PhysicalDeviceFeatures2::default()
            .features(vk::PhysicalDeviceFeatures::default().texture_compression_bc(true));
        let create = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .push_next(&mut thirteen)
            .push_next(&mut twelve)
            .push_next(&mut features);
        let device = instance.create_device(physical, &create, None).unwrap();
        let queue = device.get_device_queue(0, 0);
        let kinds = instance.get_physical_device_memory_properties(physical);
        let allocate = |needs: vk::MemoryRequirements, wanted| {
            let kinds = kinds.memory_types_as_slice().iter().enumerate();
            let index = kinds
                .filter(|(index, _)| needs.memory_type_bits & (1 << index) != 0)
                .find(|(_, kind)| kind.property_flags.contains(wanted))
                .unwrap()
                .0;
            let info = vk::MemoryAllocateInfo::default()
                .allocation_size(needs.size)
                .memory_type_index(index as u32);
            device.allocate_memory(&info, None).unwrap()
        };

        // Two textures: the second one receives a copy of the first.
        let formats = [Format::BC7_UNORM_BLOCK, Format::BC7_SRGB_BLOCK];
        let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
        let info = vk::ImageCreateInfo::default()
            .flags(vk::ImageCreateFlags::MUTABLE_FORMAT)
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D {
                width: SIZE,
                height: SIZE,
                depth: 1,
            })
            .mip_levels(LEVELS)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .usage(
                vk::ImageUsageFlags::SAMPLED
                    | vk::ImageUsageFlags::TRANSFER_SRC
                    | vk::ImageUsageFlags::TRANSFER_DST,
            )
            .push_next(&mut list);
        let mut expected = vk::MemoryRequirements2::default();
        let needs = vk::DeviceImageMemoryRequirements::default().create_info(&info);
        device.get_device_image_memory_requirements(&needs, &mut expected);
        let images = [(); 2].map(|()| {
            let image = device.create_image(&info, None).unwrap();
            let needs = device.get_image_memory_requirements(image);
            assert_eq!(needs.size, expected.memory_requirements.size);
            let memory = allocate(needs, vk::MemoryPropertyFlags::DEVICE_LOCAL);
            device.bind_image_memory(image, memory, 0).unwrap();
            (image, memory)
        });
        let range = vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: 0,
            level_count: LEVELS,
            base_array_layer: 0,
            layer_count: 1,
        };
        let visible =
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let buffer = |size: usize| {
            let usage = vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::STORAGE_BUFFER;
            let info = vk::BufferCreateInfo::default()
                .size(size as u64)
                .usage(usage);
            let buffer = device.create_buffer(&info, None).unwrap();
            let memory = allocate(device.get_buffer_memory_requirements(buffer), visible);
            device.bind_buffer_memory(buffer, memory, 0).unwrap();
            let flags = vk::MemoryMapFlags::empty();
            let mapped = device.map_memory(memory, 0, vk::WHOLE_SIZE, flags).unwrap();
            (buffer, memory, mapped)
        };
        let content = blocks(16 * (15 * 15 + 8 * 8 + 4 * 4 + 2 * 2 + 1 + 1));
        let (source, source_memory, mapped) = buffer(content.len());
        (mapped.cast::<u8>()).copy_from_nonoverlapping(content.as_ptr(), content.len());
        let (output, output_memory, pixels) = buffer(PIXELS * 16);

        let info = vk::ImageViewCreateInfo::default()
            .image(images[1].0)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(view)
            .subresource_range(range);
        let view = device.create_image_view(&info, None).unwrap();
        let sampled_image = vk::DescriptorType::SAMPLED_IMAGE;
        let storage = vk::DescriptorType::STORAGE_BUFFER;
        let binding = |index, kind| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(index)
                .descriptor_type(kind)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        };
        let bindings = [binding(0, sampled_image), binding(1, storage)];
        let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
        let set_layouts = [device.create_descriptor_set_layout(&info, None).unwrap()];
        let info = vk::PipelineLayoutCreateInfo::default().set_layouts(&set_layouts);
        let layout = device.create_pipeline_layout(&info, None).unwrap();
        let code = compile(READER);
        let info = vk::ShaderModuleCreateInfo::default().code(&code);
        let module = device.create_shader_module(&info, None).unwrap();
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(module)
            .name(c"main");
        let info = [vk::ComputePipelineCreateInfo::default()
            .stage(stage)
            .layout(layout)];
        let cache = vk::PipelineCache::null();
        let pipeline = device.create_compute_pipelines(cache, &info, None).unwrap()[0];
        let sizes = [sampled_image, storage].map(|ty| vk::DescriptorPoolSize {
            ty,
            descriptor_count: 1,
        });
        let info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(1)
            .pool_sizes(&sizes);
        let sets_pool = device.create_descriptor_pool(&info, None).unwrap();
        let info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(sets_pool)
            .set_layouts(&set_layouts);
        let sets = device.allocate_descriptor_sets(&info).unwrap();
        let image_info = [vk::DescriptorImageInfo::default()
            .image_view(view)
            .image_layout(ALL)];
        let buffer_info = [vk::DescriptorBufferInfo::default()
            .buffer(output)
            .range(vk::WHOLE_SIZE)];
        let write = |index, kind| {
            vk::WriteDescriptorSet::default()
                .dst_set(sets[0])
                .dst_binding(index)
                .descriptor_type(kind)
        };
        let writes = [
            write(0, sampled_image).image_info(&image_info),
            write(1, storage).buffer_info(&buffer_info),
        ];
        device.update_descriptor_sets(&writes, &[]);

        let pool = vk::CommandPoolCreateInfo::default();
        let pool = device.create_command_pool(&pool, None).unwrap();
        let info = vk::CommandBufferAllocateInfo::default()
            .command_pool(pool)
            .command_buffer_count(1);
        let commands = device.allocate_command_buffers(&info).unwrap();
        let turn = |image, from, to| {
            let all = vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE;
            let barrier = vk::ImageMemoryBarrier::default()
                .image(image)
                .old_layout(from)
                .new_layout(to)
                .src_access_mask(all)
                .dst_access_mask(all)
                .subresource_range(range);
            let stage = vk::PipelineStageFlags::ALL_COMMANDS;
            let flags = vk::DependencyFlags::empty();
            device.cmd_pipeline_barrier(commands[0], stage, stage, flags, &[], &[], &[barrier]);
        };
        // A game uses its command buffers again and again, and both forms of the copies.
        for round in 0..3 {
            let flags = vk::CommandPoolResetFlags::empty();
            device.reset_command_pool(pool, flags).unwrap();
            let info = vk::CommandBufferBeginInfo::default();
            device.begin_command_buffer(commands[0], &info).unwrap();
            let point = vk::PipelineBindPoint::COMPUTE;
            // Before the copies, which must not change what the game has bound.
            device.cmd_bind_pipeline(commands[0], point, pipeline);
            device.cmd_bind_descriptor_sets(commands[0], point, layout, 0, &sets, &[]);
            let [(first, _), (second, _)] = images;
            turn(first, vk::ImageLayout::UNDEFINED, COPIED);
            turn(second, vk::ImageLayout::UNDEFINED, COPIED);
            let mut offset = 0;
            let level = |level| vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: level,
                base_array_layer: 0,
                layer_count: 1,
            };
            let extent = |level: u32| vk::Extent3D {
                width: SIZE >> level,
                height: SIZE >> level,
                depth: 1,
            };
            let places: Vec<_> = (0..LEVELS)
                .map(|level| {
                    let place = offset;
                    offset += 16 * u64::from((SIZE >> level).div_ceil(4)).pow(2);
                    place
                })
                .collect();
            assert_eq!(offset as usize, content.len());
            if round % 2 == 0 {
                let regions: Vec<_> = (0..LEVELS)
                    .map(|index| {
                        vk::BufferImageCopy2::default()
                            .buffer_offset(places[index as usize])
                            .image_subresource(level(index))
                            .image_extent(extent(index))
                    })
                    .collect();
                let copy = vk::CopyBufferToImageInfo2::default()
                    .src_buffer(source)
                    .dst_image(first)
                    .dst_image_layout(COPIED)
                    .regions(&regions);
                device.cmd_copy_buffer_to_image2(commands[0], &copy);
            } else {
                let regions: Vec<_> = (0..LEVELS)
                    .map(|index| {
                        vk::BufferImageCopy::default()
                            .buffer_offset(places[index as usize])
                            .image_subresource(level(index))
                            .image_extent(extent(index))
                    })
                    .collect();
                (device).cmd_copy_buffer_to_image(commands[0], source, first, COPIED, &regions);
            }
            turn(first, COPIED, ALL);
            let regions: Vec<_> = (0..LEVELS)
                .map(|index| {
                    vk::ImageCopy::default()
                        .src_subresource(level(index))
                        .dst_subresource(level(index))
                        .extent(extent(index))
                })
                .collect();
            device.cmd_copy_image(commands[0], first, ALL, second, COPIED, &regions);
            turn(second, COPIED, ALL);
            let groups = SIZE.div_ceil(8);
            device.cmd_dispatch(commands[0], groups, groups, 1);
            device.end_command_buffer(commands[0]).unwrap();
            let submit = vk::SubmitInfo::default().command_buffers(&commands);
            pixels.write_bytes(0, PIXELS * 16);
            (device.queue_submit(queue, &[submit], vk::Fence::null())).unwrap();
            device.queue_wait_idle(queue).unwrap();
        }
        let pixels = std::slice::from_raw_parts(pixels.cast(), PIXELS).to_vec();

        device.destroy_command_pool(pool, None);
        device.destroy_descriptor_pool(sets_pool, None);
        device.destroy_pipeline(pipeline, None);
        device.destroy_shader_module(module, None);
        device.destroy_pipeline_layout(layout, None);
        device.destroy_descriptor_set_layout(set_layouts[0], None);
        device.destroy_image_view(view, None);
        for (image, memory) in images {
            device.destroy_image(image, None);
            device.free_memory(memory, None);
        }
        for (buffer, memory) in [(source, source_memory), (output, output_memory)] {
            device.destroy_buffer(buffer, None);
            device.free_memory(memory, None);
        }
        device.destroy_device(None);
        instance.destroy_instance(None);
        Seen {
            features: has.features.texture_compression_bc,
            sampled,
            drawn,
            has_other_ways,
            pixels,
        }
    }
}

#[test]
fn a_game_sees_the_same_textures() {
    // SAFETY: the library of the system.
    let system = match unsafe { ash::Entry::load() } {
        Ok(entry) => entry,
        Err(error) => {
            let is_needed = std::env::var_os("DIRECTEC_NEEDS_GPU").is_some();
            assert!(!is_needed, "{error}");
            eprintln!("not tested, there is no Vulkan here: {error}");
            return;
        }
    };
    install(Driver {
        get_instance_proc_addr: system.static_fn().get_instance_proc_addr,
        create_instance: system.fp_v1_0().create_instance,
        enumerate_instance_extension_properties: (system.fp_v1_0())
            .enumerate_instance_extension_properties,
    });
    // SAFETY: the functions of the loader.
    let ours = unsafe {
        ash::Entry::from_static_fn(ash::StaticFn {
            get_instance_proc_addr: vkGetInstanceProcAddr,
        })
    };
    std::env::set_var("DIRECTEC_BCN", "full");
    for (view, limit) in [
        (Format::BC7_UNORM_BLOCK, 0.0),
        // Drivers round the curve of these colors in their own way.
        (Format::BC7_SRGB_BLOCK, 0.002),
    ] {
        // SAFETY: both loaders work.
        let [theirs, ours] = unsafe { [play(&system, view), play(&ours, view)] };
        assert_eq!((theirs.features, ours.features), (vk::TRUE, vk::TRUE));
        assert!(!ours.has_other_ways);
        assert!(theirs.sampled && ours.sampled && !theirs.drawn && !ours.drawn);
        assert!(theirs.pixels.iter().any(|pixel| *pixel != theirs.pixels[0]));
        for (index, (ours, theirs)) in ours.pixels.iter().zip(&theirs.pixels).enumerate() {
            let far = (0..4).map(|channel| (ours[channel] - theirs[channel]).abs());
            let far = far.fold(0.0, f32::max);
            assert!(
                far <= limit,
                "{view:?}, pixel {index}: {ours:?}, not {theirs:?}"
            );
        }
    }
}

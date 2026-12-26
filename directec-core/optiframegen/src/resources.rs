// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use ash::vk;
use std::ffi::c_void;

pub struct Resources {
    pub device: ash::Device,
    memory_types: vk::PhysicalDeviceMemoryProperties,
    images: Vec<vk::Image>,
    memory: Vec<vk::DeviceMemory>,
    buffers: Vec<vk::Buffer>,
    views: Vec<vk::ImageView>,
    framebuffers: Vec<vk::Framebuffer>,
    render_passes: Vec<vk::RenderPass>,
    pipelines: Vec<vk::Pipeline>,
    layout: vk::PipelineLayout,
    set_layout: vk::DescriptorSetLayout,
    sampler: vk::Sampler,
    pool: vk::DescriptorPool,
}

pub struct Shared {
    pub buffer: vk::Buffer,
    pub bytes: *mut u8,
}

unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

#[derive(Clone, Copy)]
pub struct Target {
    pub framebuffer: vk::Framebuffer,
    pub pass: vk::RenderPass,
    pub size: vk::Extent2D,
}

pub const IMAGES_PER_SET: u32 = 4;

type Result<T> = std::result::Result<T, vk::Result>;

impl Resources {
    pub unsafe fn new(
        device: &ash::Device,
        memory_types: vk::PhysicalDeviceMemoryProperties,
        sets: u32,
        constants: u32,
    ) -> Result<Self> {
        let mut new = Self {
            device: device.clone(),
            memory_types,
            images: Vec::new(),
            memory: Vec::new(),
            buffers: Vec::new(),
            views: Vec::new(),
            framebuffers: Vec::new(),
            render_passes: Vec::new(),
            pipelines: Vec::new(),
            layout: vk::PipelineLayout::null(),
            set_layout: vk::DescriptorSetLayout::null(),
            sampler: vk::Sampler::null(),
            pool: vk::DescriptorPool::null(),
        };
        let clamp = vk::SamplerAddressMode::CLAMP_TO_EDGE;
        let sampler = vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::LINEAR)
            .min_filter(vk::Filter::LINEAR)
            .address_mode_u(clamp)
            .address_mode_v(clamp)
            .address_mode_w(clamp);
        let binding = |index, kind| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(index)
                .descriptor_type(kind)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT)
        };
        unsafe {
            new.sampler = device.create_sampler(&sampler, None)?;
            let samplers = [new.sampler];
            let mut bindings =
                vec![binding(0, vk::DescriptorType::SAMPLER).immutable_samplers(&samplers)];
            bindings.extend(
                (1..=IMAGES_PER_SET).map(|index| binding(index, vk::DescriptorType::SAMPLED_IMAGE)),
            );
            let layout = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
            new.set_layout = device.create_descriptor_set_layout(&layout, None)?;
            let layouts = [new.set_layout];
            let ranges = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::FRAGMENT)
                .size(constants)];
            let layout = vk::PipelineLayoutCreateInfo::default()
                .set_layouts(&layouts)
                .push_constant_ranges(&ranges);
            new.layout = device.create_pipeline_layout(&layout, None)?;
            let size = |ty, count| vk::DescriptorPoolSize {
                ty,
                descriptor_count: count,
            };
            let sizes = [
                size(vk::DescriptorType::SAMPLER, sets),
                size(vk::DescriptorType::SAMPLED_IMAGE, sets * IMAGES_PER_SET),
            ];
            let pool = vk::DescriptorPoolCreateInfo::default()
                .max_sets(sets)
                .pool_sizes(&sizes);
            new.pool = device.create_descriptor_pool(&pool, None)?;
        }
        Ok(new)
    }

    pub fn image(&mut self, format: vk::Format, size: vk::Extent2D) -> Result<vk::ImageView> {
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
        let image = self.bare_image(format, size, usage)?;
        self.view(image, format)
    }

    pub fn bare_image(
        &mut self,
        format: vk::Format,
        size: vk::Extent2D,
        usage: vk::ImageUsageFlags,
    ) -> Result<vk::Image> {
        let create = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(size.into())
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .usage(usage);
        unsafe {
            let image = self.device.create_image(&create, None)?;
            self.images.push(image);
            let needs = self.device.get_image_memory_requirements(image);
            let memory = self.allocate(needs, &[vk::MemoryPropertyFlags::DEVICE_LOCAL])?;
            self.device.bind_image_memory(image, memory, 0)?;
            Ok(image)
        }
    }

    fn allocate(
        &mut self,
        needs: vk::MemoryRequirements,
        wanted: &[vk::MemoryPropertyFlags],
    ) -> Result<vk::DeviceMemory> {
        let kinds = self.memory_types.memory_types_as_slice();
        let find = |&wanted: &vk::MemoryPropertyFlags| {
            (kinds.iter().enumerate()).position(|(index, kind)| {
                needs.memory_type_bits & (1 << index) != 0 && kind.property_flags.contains(wanted)
            })
        };
        let index = (wanted.iter().find_map(find)).ok_or(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY)?;
        let allocate = vk::MemoryAllocateInfo::default()
            .allocation_size(needs.size)
            .memory_type_index(index as u32);
        let memory = unsafe { self.device.allocate_memory(&allocate, None) }?;
        self.memory.push(memory);
        Ok(memory)
    }

    pub fn shared(&mut self, bytes: usize, usage: vk::BufferUsageFlags) -> Result<Shared> {
        let create = vk::BufferCreateInfo::default()
            .size(bytes as u64)
            .usage(usage);
        let seen = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        unsafe {
            let buffer = self.device.create_buffer(&create, None)?;
            self.buffers.push(buffer);
            let needs = self.device.get_buffer_memory_requirements(buffer);
            let quick = seen | vk::MemoryPropertyFlags::HOST_CACHED;
            let memory = self.allocate(needs, &[quick, seen])?;
            self.device.bind_buffer_memory(buffer, memory, 0)?;
            let flags = vk::MemoryMapFlags::empty();
            let bytes = (self.device).map_memory(memory, 0, vk::WHOLE_SIZE, flags)?;
            std::ptr::write_bytes(bytes.cast::<u8>(), 0, needs.size as usize);
            Ok(Shared {
                buffer,
                bytes: bytes.cast(),
            })
        }
    }

    pub fn view(&mut self, image: vk::Image, format: vk::Format) -> Result<vk::ImageView> {
        let create = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .subresource_range(WHOLE);
        let view = unsafe { self.device.create_image_view(&create, None) }?;
        self.views.push(view);
        Ok(view)
    }

    pub fn render_pass(
        &mut self,
        format: vk::Format,
        after: vk::ImageLayout,
    ) -> Result<vk::RenderPass> {
        let attachments = [vk::AttachmentDescription::default()
            .format(format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::DONT_CARE)
            .store_op(vk::AttachmentStoreOp::STORE)
            .final_layout(after)];
        let colors = [vk::AttachmentReference {
            attachment: 0,
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        }];
        let subpasses = [vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(&colors)];
        let output = vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT;
        let shader = vk::PipelineStageFlags::FRAGMENT_SHADER;
        let copy = vk::PipelineStageFlags::TRANSFER;
        let written = vk::AccessFlags::COLOR_ATTACHMENT_WRITE;
        let read = vk::AccessFlags::SHADER_READ;
        let dependencies = [
            vk::SubpassDependency::default()
                .src_subpass(vk::SUBPASS_EXTERNAL)
                .src_stage_mask(output | shader | copy)
                .dst_stage_mask(output)
                .src_access_mask(written)
                .dst_access_mask(written),
            vk::SubpassDependency::default()
                .dst_subpass(vk::SUBPASS_EXTERNAL)
                .src_stage_mask(output)
                .dst_stage_mask(shader)
                .src_access_mask(written)
                .dst_access_mask(read),
        ];
        let create = vk::RenderPassCreateInfo::default()
            .attachments(&attachments)
            .subpasses(&subpasses)
            .dependencies(&dependencies);
        let pass = unsafe { self.device.create_render_pass(&create, None) }?;
        self.render_passes.push(pass);
        Ok(pass)
    }

    pub fn target(
        &mut self,
        pass: vk::RenderPass,
        view: vk::ImageView,
        size: vk::Extent2D,
    ) -> Result<Target> {
        let views = [view];
        let create = vk::FramebufferCreateInfo::default()
            .render_pass(pass)
            .attachments(&views)
            .width(size.width)
            .height(size.height)
            .layers(1);
        let framebuffer = unsafe { self.device.create_framebuffer(&create, None) }?;
        self.framebuffers.push(framebuffer);
        Ok(Target {
            framebuffer,
            pass,
            size,
        })
    }

    pub fn set(&mut self, views: [vk::ImageView; 4]) -> Result<vk::DescriptorSet> {
        let layouts = [self.set_layout];
        let allocate = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(self.pool)
            .set_layouts(&layouts);
        let images = views.map(|view| {
            [vk::DescriptorImageInfo::default()
                .image_view(view)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)]
        });
        unsafe {
            let set = self.device.allocate_descriptor_sets(&allocate)?[0];
            let writes: Vec<_> = (images.iter().zip(1..))
                .map(|(image, binding)| {
                    vk::WriteDescriptorSet::default()
                        .dst_set(set)
                        .dst_binding(binding)
                        .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                        .image_info(image)
                })
                .collect();
            self.device.update_descriptor_sets(&writes, &[]);
            Ok(set)
        }
    }

    pub fn pipeline(&mut self, pass: vk::RenderPass, code: &[u32]) -> Result<vk::Pipeline> {
        let create = vk::ShaderModuleCreateInfo::default().code(code);
        let module = unsafe { self.device.create_shader_module(&create, None) }?;
        let stage = |stage, name| {
            vk::PipelineShaderStageCreateInfo::default()
                .stage(stage)
                .module(module)
                .name(name)
        };
        let stages = [
            stage(vk::ShaderStageFlags::VERTEX, c"corner"),
            stage(vk::ShaderStageFlags::FRAGMENT, c"main"),
        ];
        let vertices = vk::PipelineVertexInputStateCreateInfo::default();
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default().line_width(1.0);
        let samples = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let blends = [vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blends);
        let changing = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&changing);
        let create = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertices)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&samples)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(self.layout)
            .render_pass(pass);
        let made = unsafe {
            let made =
                (self.device).create_graphics_pipelines(vk::PipelineCache::null(), &[create], None);
            self.device.destroy_shader_module(module, None);
            made
        };
        let pipeline = made.map_err(|(_, error)| error)?[0];
        self.pipelines.push(pipeline);
        Ok(pipeline)
    }

    pub unsafe fn lend(
        &self,
        commands: vk::CommandBuffer,
        image: vk::Image,
        idle: vk::ImageLayout,
    ) {
        let barrier = vk::ImageMemoryBarrier::default()
            .old_layout(idle)
            .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .src_access_mask(vk::AccessFlags::MEMORY_WRITE)
            .dst_access_mask(vk::AccessFlags::SHADER_READ);
        let (before, after) = (
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::PipelineStageFlags::FRAGMENT_SHADER,
        );
        unsafe { self.turn(commands, image, barrier, before, after) }
    }

    pub unsafe fn take_back(
        &self,
        commands: vk::CommandBuffer,
        image: vk::Image,
        idle: vk::ImageLayout,
    ) {
        let barrier = vk::ImageMemoryBarrier::default()
            .old_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .new_layout(idle);
        let (before, after) = (
            vk::PipelineStageFlags::FRAGMENT_SHADER,
            vk::PipelineStageFlags::ALL_COMMANDS,
        );
        unsafe { self.turn(commands, image, barrier, before, after) }
    }

    pub unsafe fn hand_over(
        &self,
        commands: vk::CommandBuffer,
        image: vk::Image,
        size: vk::Extent2D,
        buffer: vk::Buffer,
    ) {
        let read = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let (from, transfer) = (
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            vk::PipelineStageFlags::TRANSFER,
        );
        let barrier = vk::ImageMemoryBarrier::default()
            .old_layout(read)
            .new_layout(from)
            .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
            .dst_access_mask(vk::AccessFlags::TRANSFER_READ);
        let output = vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT;
        let seen = [vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .dst_access_mask(vk::AccessFlags::HOST_READ)];
        let (host, none) = (vk::PipelineStageFlags::HOST, vk::DependencyFlags::empty());
        unsafe {
            self.turn(commands, image, barrier, output, transfer);
            (self.device).cmd_copy_image_to_buffer(commands, image, from, buffer, &[whole(size)]);
            (self.device).cmd_pipeline_barrier(commands, transfer, host, none, &seen, &[], &[]);
        }
    }

    pub unsafe fn receive(
        &self,
        commands: vk::CommandBuffer,
        image: vk::Image,
        size: vk::Extent2D,
        buffer: vk::Buffer,
    ) {
        let (to, transfer) = (
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::PipelineStageFlags::TRANSFER,
        );
        let shader = vk::PipelineStageFlags::FRAGMENT_SHADER;
        let written = vk::AccessFlags::TRANSFER_WRITE;
        let before = vk::ImageMemoryBarrier::default()
            .new_layout(to)
            .dst_access_mask(written);
        let after = vk::ImageMemoryBarrier::default()
            .old_layout(to)
            .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .src_access_mask(written)
            .dst_access_mask(vk::AccessFlags::SHADER_READ);
        unsafe {
            self.turn(commands, image, before, shader, transfer);
            (self.device).cmd_copy_buffer_to_image(commands, buffer, image, to, &[whole(size)]);
            self.turn(commands, image, after, transfer, shader);
        }
    }

    unsafe fn turn(
        &self,
        commands: vk::CommandBuffer,
        image: vk::Image,
        barrier: vk::ImageMemoryBarrier<'_>,
        before: vk::PipelineStageFlags,
        after: vk::PipelineStageFlags,
    ) {
        let barrier = barrier
            .image(image)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .subresource_range(WHOLE);
        let none = vk::DependencyFlags::empty();
        unsafe {
            (self.device).cmd_pipeline_barrier(commands, before, after, none, &[], &[], &[barrier]);
        }
    }

    pub unsafe fn draw(
        &self,
        commands: vk::CommandBuffer,
        target: Target,
        pipeline: vk::Pipeline,
        set: vk::DescriptorSet,
        constants: &[f32],
    ) {
        let area = vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: target.size,
        };
        let begin = vk::RenderPassBeginInfo::default()
            .render_pass(target.pass)
            .framebuffer(target.framebuffer)
            .render_area(area);
        let viewport = vk::Viewport {
            width: target.size.width as f32,
            height: target.size.height as f32,
            max_depth: 1.0,
            ..Default::default()
        };
        let device = &self.device;
        unsafe {
            let bytes: &[u8] = std::slice::from_raw_parts(
                constants.as_ptr().cast::<c_void>().cast(),
                size_of_val(constants),
            );
            device.cmd_begin_render_pass(commands, &begin, vk::SubpassContents::INLINE);
            let graphics = vk::PipelineBindPoint::GRAPHICS;
            device.cmd_bind_pipeline(commands, graphics, pipeline);
            device.cmd_set_viewport(commands, 0, &[viewport]);
            device.cmd_set_scissor(commands, 0, &[area]);
            device.cmd_bind_descriptor_sets(commands, graphics, self.layout, 0, &[set], &[]);
            let fragment = vk::ShaderStageFlags::FRAGMENT;
            device.cmd_push_constants(commands, self.layout, fragment, 0, bytes);
            device.cmd_draw(commands, 3, 1, 0, 0);
            device.cmd_end_render_pass(commands);
        }
    }
}

fn whole(size: vk::Extent2D) -> vk::BufferImageCopy {
    vk::BufferImageCopy::default()
        .image_subresource(vk::ImageSubresourceLayers {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            layer_count: 1,
            ..Default::default()
        })
        .image_extent(size.into())
}

const WHOLE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};

impl Drop for Resources {
    fn drop(&mut self) {
        let device = &self.device;
        unsafe {
            for &pipeline in &self.pipelines {
                device.destroy_pipeline(pipeline, None);
            }
            for &framebuffer in &self.framebuffers {
                device.destroy_framebuffer(framebuffer, None);
            }
            for &pass in &self.render_passes {
                device.destroy_render_pass(pass, None);
            }
            for &view in &self.views {
                device.destroy_image_view(view, None);
            }
            for &image in &self.images {
                device.destroy_image(image, None);
            }
            for &buffer in &self.buffers {
                device.destroy_buffer(buffer, None);
            }
            for &memory in &self.memory {
                device.free_memory(memory, None);
            }
            device.destroy_descriptor_pool(self.pool, None);
            device.destroy_pipeline_layout(self.layout, None);
            device.destroy_descriptor_set_layout(self.set_layout, None);
            device.destroy_sampler(self.sampler, None);
        }
    }
}

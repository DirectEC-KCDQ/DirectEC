// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Copies that decode on their way.

use crate::{shaders, tables, Kind};
use ash::vk;
use std::sync::{Mutex, PoisonError};

/// Where the jobs begin, in words: the shader has the same number.
pub(crate) const JOBS: usize = 1024;
const JOB: usize = 8;
/// As many as the groups that every driver accepts in a direction.
const MOST_JOBS: u32 = 65535;
/// Pixels in a group of the shader, in blocks.
const GROUP: u32 = 8;
/// Room of a command buffer for blocks and pixels on their way. It is used again and again.
const CHUNK: vk::DeviceSize = 32 << 20;
/// What is kept for the next command buffers.
const KEPT: usize = 4;
/// Enough for every offset of a copy.
const ALIGNMENT: vk::DeviceSize = 64;

/// Where the blocks come from, and where they go.
#[derive(Clone, Copy)]
pub enum Origin<'a> {
    Buffer(vk::Buffer, &'a [vk::BufferImageCopy]),
    /// An image whose pixels are as large as a block.
    Image(vk::Image, vk::ImageLayout, &'a [vk::ImageCopy]),
}

struct Memory {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    address: vk::DeviceAddress,
    size: vk::DeviceSize,
}

/// What a command buffer borrows until it is over.
#[derive(Default)]
pub struct Used {
    chunks: Vec<Memory>,
    /// Of the last chunk.
    filled: vk::DeviceSize,
    jobs: Vec<u32>,
}

impl Used {
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty() && self.jobs.is_empty()
    }

    /// In bytes, on the card.
    pub fn memory(&self) -> vk::DeviceSize {
        self.chunks.iter().map(|chunk| chunk.size).sum()
    }
}

struct Free {
    chunks: Vec<Memory>,
    jobs: Vec<u32>,
    /// The first that was never used.
    next_job: u32,
}

pub struct Decoder {
    device: ash::Device,
    kinds: vk::PhysicalDeviceMemoryProperties,
    address: vk::PFN_vkGetBufferDeviceAddress,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    tables: Memory,
    words: *mut u32,
    free: Mutex<Free>,
}

// SAFETY: the words of a job are only written by who borrows it.
unsafe impl Send for Decoder {}
// SAFETY: as above, and the rest is behind a lock.
unsafe impl Sync for Decoder {}

/// How the blocks of a region reach the chunk.
enum Fill {
    Lines(Vec<vk::BufferCopy>),
    Pixels(vk::BufferImageCopy),
}

/// A region, and its places in the current chunk.
struct Piece {
    subresource: vk::ImageSubresourceLayers,
    offset: vk::Offset3D,
    extent: vk::Extent3D,
    fill: Fill,
    /// In blocks, all the layers being one above the other.
    size: [u32; 2],
    layers: u32,
    stride: u32,
    /// Where the blocks begin, and their size.
    blocks: vk::DeviceSize,
    length: vk::DeviceSize,
    /// Where the pixels begin, and their size.
    texels: vk::DeviceSize,
    area: vk::DeviceSize,
}

impl Piece {
    fn from_buffer(kind: Kind, region: &vk::BufferImageCopy) -> Self {
        let extent = region.image_extent;
        let layers = region.image_subresource.layer_count * extent.depth;
        let [width, height] = [extent.width, extent.height].map(|size| size.div_ceil(4));
        let or = |given: u32, own| if given == 0 { own } else { given.div_ceil(4) };
        let stride = or(region.buffer_row_length, width);
        let lines = or(region.buffer_image_height, height);
        // Everything up to the last block.
        let up_to = |lines: u32| {
            (u64::from(stride) * u64::from(lines - 1) + u64::from(width)) * kind.block()
        };
        let layer = |index: u32, size| {
            let line = u64::from(index) * u64::from(stride) * kind.block();
            vk::BufferCopy::default()
                .src_offset(region.buffer_offset + u64::from(lines) * line)
                .dst_offset(u64::from(height) * line)
                .size(size)
        };
        let copies = if lines == height {
            vec![layer(0, up_to(height * layers))]
        } else {
            (0..layers)
                .map(|index| layer(index, up_to(height)))
                .collect()
        };
        Self {
            subresource: region.image_subresource,
            offset: region.image_offset,
            extent,
            fill: Fill::Lines(copies),
            size: [width, height * layers],
            layers,
            stride,
            blocks: 0,
            length: up_to(height * layers),
            texels: 0,
            area: area(kind, width, height * layers),
        }
    }

    fn from_image(kind: Kind, region: &vk::ImageCopy) -> Self {
        let vk::Extent3D {
            width,
            height,
            depth,
        } = region.extent;
        let from = vk::BufferImageCopy::default()
            .image_subresource(region.src_subresource)
            .image_offset(region.src_offset)
            .image_extent(region.extent);
        let layers = region.dst_subresource.layer_count.max(1) * depth;
        Self {
            subresource: region.dst_subresource,
            offset: region.dst_offset,
            extent: vk::Extent3D {
                width: 4 * width,
                height: 4 * height,
                depth,
            },
            fill: Fill::Pixels(from),
            size: [width, height * layers],
            layers,
            stride: width,
            blocks: 0,
            length: u64::from(width) * u64::from(height * layers) * kind.block(),
            texels: 0,
            area: area(kind, width, height * layers),
        }
    }

    fn is_empty(&self) -> bool {
        self.size.contains(&0)
    }

    fn room(&self) -> vk::DeviceSize {
        self.length.next_multiple_of(ALIGNMENT) + self.area.next_multiple_of(ALIGNMENT)
    }

    /// Gives it a place in the chunk.
    fn put(&mut self, offset: vk::DeviceSize) {
        self.blocks = offset;
        self.texels = offset + self.length.next_multiple_of(ALIGNMENT);
    }
}

/// Size of the pixels of so many blocks.
fn area(kind: Kind, width: u32, height: u32) -> vk::DeviceSize {
    u64::from(width) * u64::from(height) * 16 * kind.texel()
}

impl Decoder {
    /// # Safety
    /// The device must be alive, with buffer addresses enabled, and `address` must be its
    /// function.
    pub unsafe fn new(
        device: &ash::Device,
        kinds: vk::PhysicalDeviceMemoryProperties,
        address: vk::PFN_vkGetBufferDeviceAddress,
    ) -> Result<Self, vk::Result> {
        let mut decoder = Self {
            device: device.clone(),
            kinds,
            address,
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            tables: Memory {
                buffer: vk::Buffer::null(),
                memory: vk::DeviceMemory::null(),
                address: 0,
                size: 0,
            },
            words: std::ptr::null_mut(),
            free: Mutex::new(Free {
                chunks: Vec::new(),
                jobs: Vec::new(),
                next_job: 0,
            }),
        };
        // SAFETY: according to the caller; what was made is destroyed after a failure.
        unsafe {
            let result = decoder.prepare();
            if result.is_err() {
                decoder.destroy();
            }
            result.map(|()| decoder)
        }
    }

    /// # Safety
    /// As [`Self::new`].
    unsafe fn prepare(&mut self) -> Result<(), vk::Result> {
        let content = tables::words();
        let size = (JOBS + JOB * MOST_JOBS as usize) * 4;
        let visible =
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        // SAFETY: valid structures, and the tables fit before the jobs.
        unsafe {
            self.tables = self.allocate(size as u64, visible)?;
            let flags = vk::MemoryMapFlags::empty();
            let mapped = (self.device).map_memory(self.tables.memory, 0, vk::WHOLE_SIZE, flags)?;
            self.words = mapped.cast();
            (self.words).copy_from_nonoverlapping(content.as_ptr(), content.len());

            let layout = vk::PipelineLayoutCreateInfo::default();
            self.layout = self.device.create_pipeline_layout(&layout, None)?;
            let code = vk::ShaderModuleCreateInfo::default().code(shaders::DECODE);
            let module = self.device.create_shader_module(&code, None)?;
            let address = self.tables.address.to_le_bytes();
            let half = |index| vk::SpecializationMapEntry {
                constant_id: index,
                offset: index * 4,
                size: 4,
            };
            let entries = [half(0), half(1)];
            let constants = vk::SpecializationInfo::default()
                .map_entries(&entries)
                .data(&address);
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(module)
                .name(c"main")
                .specialization_info(&constants);
            let info = vk::ComputePipelineCreateInfo::default()
                .flags(vk::PipelineCreateFlags::DISPATCH_BASE)
                .stage(stage)
                .layout(self.layout);
            let cache = vk::PipelineCache::null();
            let pipelines = self.device.create_compute_pipelines(cache, &[info], None);
            self.device.destroy_shader_module(module, None);
            self.pipeline = pipelines.map_err(|(_, error)| error)?[0];
        }
        Ok(())
    }

    /// # Safety
    /// The device must be alive, and nothing of this may be in use.
    pub unsafe fn destroy(&self) {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: according to the caller; what does not exist is null.
        unsafe {
            for chunk in free.chunks.drain(..) {
                self.give_back(&chunk);
            }
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.give_back(&self.tables);
        }
    }

    /// # Safety
    /// Nothing may use this memory any more.
    unsafe fn give_back(&self, memory: &Memory) {
        // SAFETY: according to the caller.
        unsafe {
            self.device.destroy_buffer(memory.buffer, None);
            self.device.free_memory(memory.memory, None);
        }
    }

    /// # Safety
    /// The device must be alive.
    unsafe fn allocate(
        &self,
        size: vk::DeviceSize,
        wanted: vk::MemoryPropertyFlags,
    ) -> Result<Memory, vk::Result> {
        let usage = vk::BufferUsageFlags::TRANSFER_SRC
            | vk::BufferUsageFlags::TRANSFER_DST
            | vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;
        let info = vk::BufferCreateInfo::default().size(size).usage(usage);
        // SAFETY: valid structures, and nothing is left after a failure.
        unsafe {
            let buffer = self.device.create_buffer(&info, None)?;
            let needs = self.device.get_buffer_memory_requirements(buffer);
            let kinds = self.kinds.memory_types_as_slice();
            let place = kinds.iter().enumerate().position(|(index, kind)| {
                needs.memory_type_bits & (1 << index) != 0 && kind.property_flags.contains(wanted)
            });
            let mut flags = vk::MemoryAllocateFlagsInfo::default()
                .flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
            let memory = place
                .ok_or(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY)
                .and_then(|index| {
                    let info = vk::MemoryAllocateInfo::default()
                        .allocation_size(needs.size)
                        .memory_type_index(index as u32)
                        .push_next(&mut flags);
                    self.device.allocate_memory(&info, None)
                });
            let bound = memory.and_then(|memory| {
                (self.device.bind_buffer_memory(buffer, memory, 0))
                    .inspect_err(|_| self.device.free_memory(memory, None))
                    .map(|()| memory)
            });
            let memory = bound.inspect_err(|_| self.device.destroy_buffer(buffer, None))?;
            let info = vk::BufferDeviceAddressInfo::default().buffer(buffer);
            Ok(Memory {
                buffer,
                memory,
                address: (self.address)(self.device.handle(), &info),
                size,
            })
        }
    }

    /// Lends a chunk of at least this size.
    ///
    /// # Safety
    /// The device must be alive.
    unsafe fn borrow_chunk(&self, size: vk::DeviceSize) -> Result<Memory, vk::Result> {
        {
            let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
            let found = free.chunks.iter().position(|chunk| chunk.size >= size);
            if let Some(index) = found {
                return Ok(free.chunks.swap_remove(index));
            }
        }
        // SAFETY: according to the caller.
        unsafe { self.allocate(size.max(CHUNK), vk::MemoryPropertyFlags::DEVICE_LOCAL) }
    }

    fn borrow_job(&self) -> Result<u32, vk::Result> {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(job) = free.jobs.pop() {
            return Ok(job);
        }
        if free.next_job == MOST_JOBS {
            return Err(vk::Result::ERROR_OUT_OF_POOL_MEMORY);
        }
        free.next_job += 1;
        Ok(free.next_job - 1)
    }

    /// Takes back what a command buffer borrowed.
    ///
    /// # Safety
    /// The command buffer must be over, and recorded again before it is submitted.
    pub unsafe fn release(&self, used: Used) {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        free.jobs.extend(used.jobs);
        for chunk in used.chunks {
            // The larger ones only serve huge textures.
            if chunk.size == CHUNK && free.chunks.len() < KEPT {
                free.chunks.push(chunk);
            } else {
                // SAFETY: according to the caller.
                unsafe { self.give_back(&chunk) };
            }
        }
    }

    /// Does the work of a copy to an image of the format [`Kind::decoded`]. The compute
    /// pipeline must be bound again afterwards.
    ///
    /// # Safety
    /// As the copy to a compressed image that this replaces, on a queue that computes.
    /// `used` must belong to the command buffer.
    pub unsafe fn copy(
        &self,
        commands: vk::CommandBuffer,
        kind: Kind,
        origin: Origin<'_>,
        image: (vk::Image, vk::ImageLayout),
        used: &mut Used,
    ) -> Result<(), vk::Result> {
        let wanted: Vec<Piece> = match origin {
            Origin::Buffer(_, regions) => {
                let regions = regions.iter().filter(|region| {
                    let extent = region.image_extent;
                    extent.width * extent.height * extent.depth > 0
                });
                regions.map(|one| Piece::from_buffer(kind, one)).collect()
            }
            Origin::Image(_, _, regions) => {
                (regions.iter().map(|one| Piece::from_image(kind, one))).collect()
            }
        };
        let mut pieces = Vec::with_capacity(wanted.len());
        for mut piece in wanted.into_iter().filter(|piece| !piece.is_empty()) {
            let room = piece.room();
            // SAFETY: according to the caller.
            unsafe {
                if !fits(used, room) {
                    self.flush(commands, kind, origin, image, &mut pieces, used)?;
                    if used.chunks.last().is_none_or(|chunk| chunk.size < room) {
                        used.chunks.push(self.borrow_chunk(room)?);
                    } else {
                        self.start_again(commands);
                    }
                    used.filled = 0;
                }
            }
            piece.put(used.filled);
            used.filled += room;
            pieces.push(piece);
        }
        // SAFETY: according to the caller.
        unsafe { self.flush(commands, kind, origin, image, &mut pieces, used) }
    }

    /// Waits before writing again over what was read.
    ///
    /// # Safety
    /// The command buffer must be recording.
    unsafe fn start_again(&self, commands: vk::CommandBuffer) {
        let stages = vk::PipelineStageFlags::TRANSFER | vk::PipelineStageFlags::COMPUTE_SHADER;
        let writes = vk::AccessFlags::TRANSFER_WRITE | vk::AccessFlags::SHADER_WRITE;
        // SAFETY: according to the caller.
        unsafe { self.wait(commands, (stages, writes), (stages, writes)) };
    }

    /// # Safety
    /// The command buffer must be recording.
    unsafe fn wait(
        &self,
        commands: vk::CommandBuffer,
        before: (vk::PipelineStageFlags, vk::AccessFlags),
        after: (vk::PipelineStageFlags, vk::AccessFlags),
    ) {
        let barrier = vk::MemoryBarrier::default()
            .src_access_mask(before.1)
            .dst_access_mask(after.1);
        let flags = vk::DependencyFlags::empty();
        // SAFETY: according to the caller.
        unsafe {
            (self.device).cmd_pipeline_barrier(
                commands,
                before.0,
                after.0,
                flags,
                &[barrier],
                &[],
                &[],
            );
        }
    }

    /// # Safety
    /// As [`Self::copy`]; the pieces must be in the last chunk.
    unsafe fn flush(
        &self,
        commands: vk::CommandBuffer,
        kind: Kind,
        origin: Origin<'_>,
        (image, layout): (vk::Image, vk::ImageLayout),
        pieces: &mut Vec<Piece>,
        used: &mut Used,
    ) -> Result<(), vk::Result> {
        use vk::{AccessFlags as Access, PipelineStageFlags as Stage};
        let Some(chunk) = used.chunks.last().filter(|_| !pieces.is_empty()) else {
            return Ok(());
        };
        let first = used.jobs.len();
        for _ in 0..pieces.len() {
            used.jobs.push(self.borrow_job()?);
        }
        // SAFETY: according to the caller; every piece has its place in the chunk, and its
        // own job.
        unsafe {
            for piece in &*pieces {
                match (&piece.fill, origin) {
                    (Fill::Lines(copies), Origin::Buffer(buffer, _)) => {
                        let moved =
                            |copy: &vk::BufferCopy| copy.dst_offset(copy.dst_offset + piece.blocks);
                        let copies: Vec<_> = copies.iter().map(moved).collect();
                        (self.device).cmd_copy_buffer(commands, buffer, chunk.buffer, &copies);
                    }
                    (Fill::Pixels(region), Origin::Image(from, layout, _)) => {
                        let regions = [region.buffer_offset(piece.blocks)];
                        let to = chunk.buffer;
                        (self.device)
                            .cmd_copy_image_to_buffer(commands, from, layout, to, &regions);
                    }
                    _ => unreachable!("the pieces were made from this origin"),
                }
            }
            self.wait(
                commands,
                (Stage::TRANSFER, Access::TRANSFER_WRITE),
                (Stage::COMPUTE_SHADER, Access::SHADER_READ),
            );
            let point = vk::PipelineBindPoint::COMPUTE;
            (self.device).cmd_bind_pipeline(commands, point, self.pipeline);
            for (piece, &job) in pieces.iter().zip(&used.jobs[first..]) {
                let half = |address: u64| [address as u32, (address >> 32) as u32];
                let blocks = half(chunk.address + piece.blocks);
                let texels = half(chunk.address + piece.texels);
                let [width, height] = piece.size;
                let kind = kind as u32;
                let words = [
                    blocks[0],
                    blocks[1],
                    texels[0],
                    texels[1],
                    width,
                    height,
                    kind,
                    piece.stride,
                ];
                (self.words.add(JOBS + JOB * job as usize))
                    .copy_from_nonoverlapping(words.as_ptr(), JOB);
                let [across, down] = [width, height].map(|size| size.div_ceil(GROUP));
                (self.device).cmd_dispatch_base(commands, 0, 0, job, across, down, 1);
            }
            self.wait(
                commands,
                (Stage::COMPUTE_SHADER, Access::SHADER_WRITE),
                (Stage::TRANSFER, Access::TRANSFER_READ),
            );
            let regions: Vec<_> = pieces.drain(..).map(|piece| pixels_of(&piece)).collect();
            (self.device).cmd_copy_buffer_to_image(commands, chunk.buffer, image, layout, &regions);
        }
        Ok(())
    }
}

fn fits(used: &Used, room: vk::DeviceSize) -> bool {
    (used.chunks.last()).is_some_and(|chunk| used.filled + room <= chunk.size)
}

/// The copy of the pixels of a piece to its image.
fn pixels_of(piece: &Piece) -> vk::BufferImageCopy {
    vk::BufferImageCopy::default()
        .buffer_offset(piece.texels)
        .buffer_row_length(4 * piece.size[0])
        .buffer_image_height(4 * piece.size[1] / piece.layers)
        .image_subresource(piece.subresource)
        .image_offset(piece.offset)
        .image_extent(piece.extent)
}

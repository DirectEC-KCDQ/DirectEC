// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![allow(dead_code)]

use ash::vk::{self, Handle};
use directec_compositor::scene::{Layer, SurfaceId};
use directec_compositor::server::{Frame, Image, Monitor, Presenter, Server};
use directec_vulkan::{install, vkGetDeviceProcAddr, vkGetInstanceProcAddr, Driver};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, IntoRawFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::ptr;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_compositor, wl_registry, wl_surface};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

pub fn fence(content: &str) -> OwnedFd {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(content.as_bytes()).unwrap();
    file.into()
}

pub fn read(fence: OwnedFd) -> String {
    let mut content = [0; 32];
    let length = File::from(fence).read_at(&mut content, 0).unwrap();
    String::from_utf8(content[..length].to_vec()).unwrap()
}

#[derive(Default)]
pub struct Calls {
    pub instance_extensions: Vec<String>,
    pub device_extensions: Vec<String>,
    pub device_chain: Vec<vk::StructureType>,
    pub objects: Vec<u64>,
    pub next: u64,
    pub submissions: Vec<(u32, u64)>,
    pub semaphores: Vec<String>,
    pub fences: Vec<String>,
    pub draws: usize,
    pub memory: HashMap<u64, Vec<u64>>,
    pub buffers: HashMap<u64, u64>,
    pub lumas: usize,
    pub motions: usize,
}

pub static CALLS: Mutex<Option<Calls>> = Mutex::new(None);

pub fn calls<T>(read: impl FnOnce(&mut Calls) -> T) -> T {
    let mut calls = CALLS.lock().unwrap_or_else(|error| error.into_inner());
    read(calls.get_or_insert_with(Calls::default))
}

pub fn create() -> u64 {
    calls(|calls| {
        calls.next += 1;
        calls.objects.push(calls.next);
        calls.next
    })
}

pub fn destroy(object: u64) {
    calls(|calls| calls.objects.retain(|&other| other != object));
}

pub unsafe fn names(names: *const *const c_char, count: u32) -> Vec<String> {
    (0..count as usize)
        .map(|index| {
            let name = unsafe { CStr::from_ptr(*names.add(index)) };
            name.to_str().unwrap().to_owned()
        })
        .collect()
}

pub unsafe fn list_extensions(
    names: &[&CStr],
    count: *mut u32,
    output: *mut vk::ExtensionProperties,
) -> vk::Result {
    unsafe {
        if !output.is_null() {
            for (index, name) in names.iter().enumerate() {
                let properties = vk::ExtensionProperties::default();
                *output.add(index) = properties.extension_name(name).unwrap();
            }
        }
        *count = names.len() as u32;
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn enumerate_instance_extensions(
    _: *const c_char,
    count: *mut u32,
    output: *mut vk::ExtensionProperties,
) -> vk::Result {
    unsafe { list_extensions(&[c"VK_EXT_debug_utils"], count, output) }
}

unsafe extern "system" fn enumerate_device_extensions(
    _: vk::PhysicalDevice,
    _: *const c_char,
    count: *mut u32,
    output: *mut vk::ExtensionProperties,
) -> vk::Result {
    let names = [
        c"VK_ANDROID_external_memory_android_hardware_buffer",
        c"VK_ANDROID_native_buffer",
        c"VK_EXT_queue_family_foreign",
        c"VK_KHR_external_fence_fd",
        c"VK_KHR_external_semaphore_fd",
    ];
    unsafe { list_extensions(&names, count, output) }
}

unsafe extern "system" fn create_instance(
    info: *const vk::InstanceCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Instance,
) -> vk::Result {
    unsafe {
        let info = &*info;
        let names = names(
            info.pp_enabled_extension_names,
            info.enabled_extension_count,
        );
        calls(|calls| calls.instance_extensions = names);
        *output = vk::Instance::from_raw(create());
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_instance(
    instance: vk::Instance,
    _: *const vk::AllocationCallbacks<'_>,
) {
    destroy(instance.as_raw());
}

unsafe extern "system" fn enumerate_physical_devices(
    _: vk::Instance,
    count: *mut u32,
    output: *mut vk::PhysicalDevice,
) -> vk::Result {
    unsafe {
        *count = 1;
        if !output.is_null() {
            *output = vk::PhysicalDevice::from_raw(0x9000);
        }
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn get_features2(
    _: vk::PhysicalDevice,
    _: *mut vk::PhysicalDeviceFeatures2<'_>,
) {
}

unsafe extern "system" fn get_image_format_properties2(
    _: vk::PhysicalDevice,
    info: *const vk::PhysicalDeviceImageFormatInfo2<'_>,
    _: *mut vk::ImageFormatProperties2<'_>,
) -> vk::Result {
    if unsafe { (*info).format } == vk::Format::A2B10G10R10_UNORM_PACK32 {
        return vk::Result::ERROR_FORMAT_NOT_SUPPORTED;
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn create_device(
    _: vk::PhysicalDevice,
    info: *const vk::DeviceCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Device,
) -> vk::Result {
    unsafe {
        let info = &*info;
        let names = names(
            info.pp_enabled_extension_names,
            info.enabled_extension_count,
        );
        let chain = kinds(info.p_next);
        calls(|calls| {
            calls.device_extensions = names;
            calls.device_chain = chain;
        });
        *output = vk::Device::from_raw(create());
    }
    vk::Result::SUCCESS
}

pub unsafe fn kinds(mut head: *const c_void) -> Vec<vk::StructureType> {
    let mut kinds = Vec::new();
    while let Some(link) = unsafe { head.cast::<vk::BaseInStructure>().as_ref() } {
        kinds.push(link.s_type);
        head = link.p_next.cast();
    }
    kinds
}

unsafe extern "system" fn destroy_device(
    device: vk::Device,
    _: *const vk::AllocationCallbacks<'_>,
) {
    destroy(device.as_raw());
}

unsafe extern "system" fn create_image(
    _: vk::Device,
    info: *const vk::ImageCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Image,
) -> vk::Result {
    unsafe {
        let chain = kinds((*info).p_next);
        if !chain.is_empty() {
            let external = vk::StructureType::EXTERNAL_MEMORY_IMAGE_CREATE_INFO;
            assert_eq!(chain, [external]);
        }
        *output = vk::Image::from_raw(create());
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_image(
    _: vk::Device,
    image: vk::Image,
    _: *const vk::AllocationCallbacks<'_>,
) {
    destroy(image.as_raw());
}

unsafe extern "system" fn get_buffer_properties(
    _: vk::Device,
    _: *const vk::AHardwareBuffer,
    output: *mut vk::AndroidHardwareBufferPropertiesANDROID<'_>,
) -> vk::Result {
    unsafe {
        (*output).allocation_size = 4096;
        (*output).memory_type_bits = 0b100;
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn allocate_memory(
    _: vk::Device,
    info: *const vk::MemoryAllocateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::DeviceMemory,
) -> vk::Result {
    unsafe {
        let info = &*info;
        let size = info.allocation_size as usize;
        assert!(
            info.memory_type_index == 2 && (size == 4096 || size > 0 && size.is_multiple_of(8))
        );
        let chain = kinds(info.p_next);
        if !chain.is_empty() {
            let import = vk::StructureType::IMPORT_ANDROID_HARDWARE_BUFFER_INFO_ANDROID;
            assert!(chain.contains(&vk::StructureType::MEMORY_DEDICATED_ALLOCATE_INFO));
            assert!(chain.contains(&import));
        }
        let memory = create();
        let shared = vec![0u64; size.div_ceil(8)];
        calls(|calls| calls.memory.insert(memory, shared));
        *output = vk::DeviceMemory::from_raw(memory);
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn map_memory(
    _: vk::Device,
    memory: vk::DeviceMemory,
    _: vk::DeviceSize,
    _: vk::DeviceSize,
    _: vk::MemoryMapFlags,
    output: *mut *mut c_void,
) -> vk::Result {
    let address = calls(|calls| calls.memory.get_mut(&memory.as_raw()).unwrap().as_mut_ptr());
    unsafe { *output = address.cast() };
    vk::Result::SUCCESS
}

unsafe extern "system" fn create_buffer(
    _: vk::Device,
    info: *const vk::BufferCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Buffer,
) -> vk::Result {
    let buffer = create();
    unsafe {
        calls(|calls| calls.buffers.insert(buffer, (*info).size));
        *output = vk::Buffer::from_raw(buffer);
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn get_buffer_requirements(
    _: vk::Device,
    buffer: vk::Buffer,
    output: *mut vk::MemoryRequirements,
) {
    let size = calls(|calls| calls.buffers[&buffer.as_raw()]);
    unsafe {
        *output = vk::MemoryRequirements {
            size: size.next_multiple_of(8),
            alignment: 8,
            memory_type_bits: 0b100,
        };
    }
}

unsafe extern "system" fn bind_buffer_memory(
    _: vk::Device,
    _: vk::Buffer,
    _: vk::DeviceMemory,
    _: vk::DeviceSize,
) -> vk::Result {
    vk::Result::SUCCESS
}

unsafe extern "system" fn copy_to_buffer(
    _: vk::CommandBuffer,
    _: vk::Image,
    _: vk::ImageLayout,
    _: vk::Buffer,
    _: u32,
    _: *const vk::BufferImageCopy,
) {
    calls(|calls| calls.lumas += 1);
}

unsafe extern "system" fn copy_from_buffer(
    _: vk::CommandBuffer,
    _: vk::Buffer,
    _: vk::Image,
    _: vk::ImageLayout,
    _: u32,
    _: *const vk::BufferImageCopy,
) {
    calls(|calls| calls.motions += 1);
}

unsafe extern "system" fn free_memory(
    _: vk::Device,
    memory: vk::DeviceMemory,
    _: *const vk::AllocationCallbacks<'_>,
) {
    destroy(memory.as_raw());
    calls(|calls| calls.memory.remove(&memory.as_raw()));
}

unsafe extern "system" fn bind_image_memory(
    _: vk::Device,
    _: vk::Image,
    _: vk::DeviceMemory,
    _: vk::DeviceSize,
) -> vk::Result {
    vk::Result::SUCCESS
}

unsafe extern "system" fn create_semaphore(
    _: vk::Device,
    _: *const vk::SemaphoreCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Semaphore,
) -> vk::Result {
    unsafe { *output = vk::Semaphore::from_raw(create()) };
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_semaphore(
    _: vk::Device,
    semaphore: vk::Semaphore,
    _: *const vk::AllocationCallbacks<'_>,
) {
    destroy(semaphore.as_raw());
}

const GAME: u64 = 79;

unsafe fn slice<'a, T>(first: *const T, count: u32) -> &'a [T] {
    match count {
        0 => &[],
        _ => unsafe { std::slice::from_raw_parts(first, count as usize) },
    }
}

unsafe extern "system" fn queue_submit(
    _: vk::Queue,
    count: u32,
    submits: *const vk::SubmitInfo<'_>,
    fence: vk::Fence,
) -> vk::Result {
    let waits = match count {
        0 => 0,
        _ => unsafe { (*submits).wait_semaphore_count },
    };
    for submit in unsafe { slice(submits, count) } {
        let waits = unsafe { slice(submit.p_wait_semaphores, submit.wait_semaphore_count) };
        let is_mixed = waits.contains(&vk::Semaphore::from_raw(GAME)) && waits.len() > 1;
        assert!(!is_mixed, "{waits:?}");
    }
    calls(|calls| calls.submissions.push((waits, fence.as_raw())));
    vk::Result::SUCCESS
}

unsafe extern "system" fn get_semaphore_fd(
    _: vk::Device,
    _: *const vk::SemaphoreGetFdInfoKHR<'_>,
    output: *mut c_int,
) -> vk::Result {
    unsafe { *output = fence("rendered").into_raw_fd() };
    vk::Result::SUCCESS
}

pub fn imported(fd: c_int) -> String {
    if fd < 0 {
        return "signalled".into();
    }
    read(unsafe { OwnedFd::from_raw_fd(fd) })
}

unsafe extern "system" fn import_semaphore_fd(
    _: vk::Device,
    info: *const vk::ImportSemaphoreFdInfoKHR<'_>,
) -> vk::Result {
    let content = imported(unsafe { (*info).fd });
    calls(|calls| calls.semaphores.push(content));
    vk::Result::SUCCESS
}

unsafe extern "system" fn import_fence_fd(
    _: vk::Device,
    info: *const vk::ImportFenceFdInfoKHR<'_>,
) -> vk::Result {
    let content = imported(unsafe { (*info).fd });
    calls(|calls| calls.fences.push(content));
    vk::Result::SUCCESS
}

type Create =
    unsafe extern "system" fn(vk::Device, *const c_void, *const c_void, *mut u64) -> vk::Result;
type Destroy = unsafe extern "system" fn(vk::Device, u64, *const c_void);

unsafe extern "system" fn create_object(
    _: vk::Device,
    _: *const c_void,
    _: *const c_void,
    output: *mut u64,
) -> vk::Result {
    unsafe { *output = create() };
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_object(_: vk::Device, object: u64, _: *const c_void) {
    destroy(object);
}

unsafe extern "system" fn create_pipelines(
    _: vk::Device,
    _: vk::PipelineCache,
    count: u32,
    _: *const vk::GraphicsPipelineCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Pipeline,
) -> vk::Result {
    assert_eq!(count, 1);
    unsafe { *output = vk::Pipeline::from_raw(create()) };
    vk::Result::SUCCESS
}

unsafe extern "system" fn allocate_sets(
    _: vk::Device,
    _: *const vk::DescriptorSetAllocateInfo<'_>,
    output: *mut vk::DescriptorSet,
) -> vk::Result {
    unsafe { *output = vk::DescriptorSet::from_raw(1) };
    vk::Result::SUCCESS
}

unsafe extern "system" fn update_sets(
    _: vk::Device,
    _: u32,
    _: *const vk::WriteDescriptorSet<'_>,
    _: u32,
    _: *const vk::CopyDescriptorSet<'_>,
) {
}

unsafe extern "system" fn get_requirements(
    _: vk::Device,
    _: vk::Image,
    output: *mut vk::MemoryRequirements,
) {
    unsafe {
        *output = vk::MemoryRequirements {
            size: 4096,
            alignment: 1,
            memory_type_bits: 0b100,
        };
    }
}

unsafe extern "system" fn allocate_commands(
    _: vk::Device,
    info: *const vk::CommandBufferAllocateInfo<'_>,
    output: *mut vk::CommandBuffer,
) -> vk::Result {
    unsafe {
        for index in 0..(*info).command_buffer_count {
            *output.add(index as usize) = vk::CommandBuffer::from_raw(1 + u64::from(index));
        }
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn begin_commands(
    _: vk::CommandBuffer,
    _: *const vk::CommandBufferBeginInfo<'_>,
) -> vk::Result {
    vk::Result::SUCCESS
}

unsafe extern "system" fn end_commands(_: vk::CommandBuffer) -> vk::Result {
    vk::Result::SUCCESS
}

unsafe extern "system" fn wait_fences(
    _: vk::Device,
    _: u32,
    _: *const vk::Fence,
    _: vk::Bool32,
    _: u64,
) -> vk::Result {
    vk::Result::SUCCESS
}

unsafe extern "system" fn reset_fences(_: vk::Device, _: u32, _: *const vk::Fence) -> vk::Result {
    vk::Result::SUCCESS
}

unsafe extern "system" fn get_queue(_: vk::Device, _: u32, _: u32, output: *mut vk::Queue) {
    unsafe { *output = vk::Queue::from_raw(5) };
}

unsafe extern "system" fn get_families(
    _: vk::PhysicalDevice,
    count: *mut u32,
    output: *mut vk::QueueFamilyProperties,
) {
    unsafe {
        *count = 1;
        if !output.is_null() {
            (*output).queue_flags = vk::QueueFlags::GRAPHICS;
        }
    }
}

unsafe extern "system" fn get_memory(
    _: vk::PhysicalDevice,
    output: *mut vk::PhysicalDeviceMemoryProperties,
) {
    unsafe {
        (*output).memory_type_count = 3;
        (*output).memory_types[2].property_flags = vk::MemoryPropertyFlags::DEVICE_LOCAL
            | vk::MemoryPropertyFlags::HOST_VISIBLE
            | vk::MemoryPropertyFlags::HOST_COHERENT;
    }
}

unsafe extern "system" fn begin_pass(
    _: vk::CommandBuffer,
    _: *const vk::RenderPassBeginInfo<'_>,
    _: vk::SubpassContents,
) {
}

unsafe extern "system" fn end_pass(_: vk::CommandBuffer) {}

unsafe extern "system" fn bind_pipeline(
    _: vk::CommandBuffer,
    _: vk::PipelineBindPoint,
    _: vk::Pipeline,
) {
}

unsafe extern "system" fn set_viewport(
    _: vk::CommandBuffer,
    _: u32,
    _: u32,
    _: *const vk::Viewport,
) {
}

unsafe extern "system" fn set_scissor(_: vk::CommandBuffer, _: u32, _: u32, _: *const vk::Rect2D) {}

unsafe extern "system" fn bind_sets(
    _: vk::CommandBuffer,
    _: vk::PipelineBindPoint,
    _: vk::PipelineLayout,
    _: u32,
    _: u32,
    _: *const vk::DescriptorSet,
    _: u32,
    _: *const u32,
) {
}

unsafe extern "system" fn push_constants(
    _: vk::CommandBuffer,
    _: vk::PipelineLayout,
    _: vk::ShaderStageFlags,
    _: u32,
    _: u32,
    _: *const c_void,
) {
}

unsafe extern "system" fn draw(_: vk::CommandBuffer, _: u32, _: u32, _: u32, _: u32) {
    calls(|calls| calls.draws += 1);
}

unsafe extern "system" fn barrier(
    _: vk::CommandBuffer,
    _: vk::PipelineStageFlags,
    _: vk::PipelineStageFlags,
    _: vk::DependencyFlags,
    _: u32,
    _: *const vk::MemoryBarrier<'_>,
    _: u32,
    _: *const vk::BufferMemoryBarrier<'_>,
    _: u32,
    _: *const vk::ImageMemoryBarrier<'_>,
) {
}

macro_rules! table {
    ($name:expr, $($vulkan:literal => $function:expr, $type:ty;)*) => {
        match $name.to_bytes_with_nul() {
            $($vulkan => {
                let function: $type = $function;
                Some(unsafe {
                    std::mem::transmute::<$type, unsafe extern "system" fn()>(function)
                })
            })*
            _ => None,
        }
    };
}

unsafe extern "system" fn driver_device_function(
    _: vk::Device,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let name = unsafe { CStr::from_ptr(name) };
    table! { name,
        b"vkDestroyDevice\0" => destroy_device, vk::PFN_vkDestroyDevice;
        b"vkCreateImage\0" => create_image, vk::PFN_vkCreateImage;
        b"vkDestroyImage\0" => destroy_image, vk::PFN_vkDestroyImage;
        b"vkAllocateMemory\0" => allocate_memory, vk::PFN_vkAllocateMemory;
        b"vkFreeMemory\0" => free_memory, vk::PFN_vkFreeMemory;
        b"vkMapMemory\0" => map_memory, vk::PFN_vkMapMemory;
        b"vkCreateBuffer\0" => create_buffer, vk::PFN_vkCreateBuffer;
        b"vkDestroyBuffer\0" => destroy_object, Destroy;
        b"vkGetBufferMemoryRequirements\0" => get_buffer_requirements,
            vk::PFN_vkGetBufferMemoryRequirements;
        b"vkBindBufferMemory\0" => bind_buffer_memory, vk::PFN_vkBindBufferMemory;
        b"vkCmdCopyImageToBuffer\0" => copy_to_buffer, vk::PFN_vkCmdCopyImageToBuffer;
        b"vkCmdCopyBufferToImage\0" => copy_from_buffer, vk::PFN_vkCmdCopyBufferToImage;
        b"vkBindImageMemory\0" => bind_image_memory, vk::PFN_vkBindImageMemory;
        b"vkCreateSemaphore\0" => create_semaphore, vk::PFN_vkCreateSemaphore;
        b"vkDestroySemaphore\0" => destroy_semaphore, vk::PFN_vkDestroySemaphore;
        b"vkQueueSubmit\0" => queue_submit, vk::PFN_vkQueueSubmit;
        b"vkGetSemaphoreFdKHR\0" => get_semaphore_fd, vk::PFN_vkGetSemaphoreFdKHR;
        b"vkImportSemaphoreFdKHR\0" => import_semaphore_fd, vk::PFN_vkImportSemaphoreFdKHR;
        b"vkImportFenceFdKHR\0" => import_fence_fd, vk::PFN_vkImportFenceFdKHR;
        b"vkGetAndroidHardwareBufferPropertiesANDROID\0" => get_buffer_properties,
            vk::PFN_vkGetAndroidHardwareBufferPropertiesANDROID;
        b"vkCreateSampler\0" => create_object, Create;
        b"vkDestroySampler\0" => destroy_object, Destroy;
        b"vkCreateDescriptorSetLayout\0" => create_object, Create;
        b"vkDestroyDescriptorSetLayout\0" => destroy_object, Destroy;
        b"vkCreatePipelineLayout\0" => create_object, Create;
        b"vkDestroyPipelineLayout\0" => destroy_object, Destroy;
        b"vkCreateDescriptorPool\0" => create_object, Create;
        b"vkDestroyDescriptorPool\0" => destroy_object, Destroy;
        b"vkCreateRenderPass\0" => create_object, Create;
        b"vkDestroyRenderPass\0" => destroy_object, Destroy;
        b"vkCreateFramebuffer\0" => create_object, Create;
        b"vkDestroyFramebuffer\0" => destroy_object, Destroy;
        b"vkCreateImageView\0" => create_object, Create;
        b"vkDestroyImageView\0" => destroy_object, Destroy;
        b"vkCreateShaderModule\0" => create_object, Create;
        b"vkDestroyShaderModule\0" => destroy_object, Destroy;
        b"vkCreateCommandPool\0" => create_object, Create;
        b"vkDestroyCommandPool\0" => destroy_object, Destroy;
        b"vkCreateFence\0" => create_object, Create;
        b"vkDestroyFence\0" => destroy_object, Destroy;
        b"vkCreateGraphicsPipelines\0" => create_pipelines, vk::PFN_vkCreateGraphicsPipelines;
        b"vkDestroyPipeline\0" => destroy_object, Destroy;
        b"vkAllocateDescriptorSets\0" => allocate_sets, vk::PFN_vkAllocateDescriptorSets;
        b"vkUpdateDescriptorSets\0" => update_sets, vk::PFN_vkUpdateDescriptorSets;
        b"vkGetImageMemoryRequirements\0" => get_requirements,
            vk::PFN_vkGetImageMemoryRequirements;
        b"vkAllocateCommandBuffers\0" => allocate_commands, vk::PFN_vkAllocateCommandBuffers;
        b"vkBeginCommandBuffer\0" => begin_commands, vk::PFN_vkBeginCommandBuffer;
        b"vkEndCommandBuffer\0" => end_commands, vk::PFN_vkEndCommandBuffer;
        b"vkWaitForFences\0" => wait_fences, vk::PFN_vkWaitForFences;
        b"vkResetFences\0" => reset_fences, vk::PFN_vkResetFences;
        b"vkGetDeviceQueue\0" => get_queue, vk::PFN_vkGetDeviceQueue;
        b"vkCmdBeginRenderPass\0" => begin_pass, vk::PFN_vkCmdBeginRenderPass;
        b"vkCmdEndRenderPass\0" => end_pass, vk::PFN_vkCmdEndRenderPass;
        b"vkCmdBindPipeline\0" => bind_pipeline, vk::PFN_vkCmdBindPipeline;
        b"vkCmdSetViewport\0" => set_viewport, vk::PFN_vkCmdSetViewport;
        b"vkCmdSetScissor\0" => set_scissor, vk::PFN_vkCmdSetScissor;
        b"vkCmdBindDescriptorSets\0" => bind_sets, vk::PFN_vkCmdBindDescriptorSets;
        b"vkCmdPushConstants\0" => push_constants, vk::PFN_vkCmdPushConstants;
        b"vkCmdDraw\0" => draw, vk::PFN_vkCmdDraw;
        b"vkCmdPipelineBarrier\0" => barrier, vk::PFN_vkCmdPipelineBarrier;
    }
}

unsafe extern "system" fn driver_function(
    _: vk::Instance,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let name = unsafe { CStr::from_ptr(name) };
    table! { name,
        b"vkDestroyInstance\0" => destroy_instance, vk::PFN_vkDestroyInstance;
        b"vkEnumeratePhysicalDevices\0" => enumerate_physical_devices,
            vk::PFN_vkEnumeratePhysicalDevices;
        b"vkEnumerateDeviceExtensionProperties\0" => enumerate_device_extensions,
            vk::PFN_vkEnumerateDeviceExtensionProperties;
        b"vkGetPhysicalDeviceFeatures2\0" => get_features2, vk::PFN_vkGetPhysicalDeviceFeatures2;
        b"vkGetPhysicalDeviceImageFormatProperties2\0" => get_image_format_properties2,
            vk::PFN_vkGetPhysicalDeviceImageFormatProperties2;
        b"vkGetPhysicalDeviceQueueFamilyProperties\0" => get_families,
            vk::PFN_vkGetPhysicalDeviceQueueFamilyProperties;
        b"vkGetPhysicalDeviceMemoryProperties\0" => get_memory,
            vk::PFN_vkGetPhysicalDeviceMemoryProperties;
        b"vkCreateDevice\0" => create_device, vk::PFN_vkCreateDevice;
        b"vkGetDeviceProcAddr\0" => driver_device_function, vk::PFN_vkGetDeviceProcAddr;
    }
}

#[derive(Default)]
pub struct Recorder {
    pub frames: Vec<Frame<u8>>,
    pub sizes: Vec<(i32, i32)>,
    pub is_still: bool,
}

impl Presenter for Recorder {
    type Hardware = u8;

    fn import(&mut self, socket: OwnedFd, size: (i32, i32)) -> Option<u8> {
        self.sizes.push(size);
        let mut image = [0];
        let mut socket = UnixStream::from(socket);
        socket.set_nonblocking(true).unwrap();
        socket.read_exact(&mut image).ok()?;
        Some(image[0])
    }

    fn upload(&mut self, _: SurfaceId, _: Image<'_>) {}

    fn forget(&mut self, _: SurfaceId) {}

    fn present(&mut self, _: &[Layer], frames: Vec<Frame<u8>>) {
        self.frames.extend(frames);
    }
}

pub type Command = Box<dyn FnOnce(&mut Server<Recorder>) + Send>;

pub struct Session {
    commands: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

impl Session {
    pub fn new(socket: PathBuf) -> Self {
        let (commands, received) = channel::<Command>();
        let (ready, is_ready) = channel();
        let thread = std::thread::spawn(move || {
            let monitor = Monitor {
                width: 1920,
                height: 1080,
                refresh: 144_000,
            };
            let mut server = Server::new(socket, monitor, "fr", Recorder::default()).unwrap();
            ready.send(()).unwrap();
            loop {
                match received.recv_timeout(Duration::from_millis(1)) {
                    Ok(command) => command(&mut server),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                }
                server.dispatch().unwrap();
                if !server.presenter().is_still && server.wants_vsync() {
                    server.vsync(1);
                }
            }
        });
        is_ready.recv().unwrap();
        Self {
            commands: Some(commands),
            thread: Some(thread),
        }
    }

    pub fn run<T: Send + 'static>(
        &self,
        command: impl FnOnce(&mut Server<Recorder>) -> T + Send + 'static,
    ) -> T {
        let (sender, result) = channel();
        let command: Command = Box::new(move |server| {
            let _ = sender.send(command(server));
        });
        self.commands.as_ref().unwrap().send(command).unwrap();
        result.recv().unwrap()
    }

    pub fn frame(&self) -> Frame<u8> {
        for _ in 0..2000 {
            let frames = self.run(|server| {
                let frames = &mut server.presenter().frames;
                (!frames.is_empty()).then(|| frames.remove(0))
            });
            if let Some(frame) = frames {
                return frame;
            }
        }
        panic!("no frame was presented");
    }

    pub fn stop(&mut self) {
        self.commands = None;
        if let Some(thread) = self.thread.take() {
            thread.join().unwrap();
        }
    }
}

pub struct App;

impl Dispatch<xdg_surface::XdgSurface, ()> for App {
    fn event(
        _: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for App {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(App: wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_surface::WlSurface);
delegate_noop!(App: ignore xdg_wm_base::XdgWmBase);
delegate_noop!(App: ignore xdg_toplevel::XdgToplevel);

pub struct Window {
    pub connection: Connection,
    pub surface: wl_surface::WlSurface,
    pub _toplevel: xdg_toplevel::XdgToplevel,
    pub _queue: EventQueue<App>,
}

impl Window {
    pub fn new(socket: PathBuf) -> Self {
        let connection = Connection::from_socket(UnixStream::connect(socket).unwrap()).unwrap();
        let (globals, mut queue) = registry_queue_init::<App>(&connection).unwrap();
        let handle = queue.handle();
        let compositor: wl_compositor::WlCompositor = globals.bind(&handle, 4..=4, ()).unwrap();
        let shell: xdg_wm_base::XdgWmBase = globals.bind(&handle, 1..=1, ()).unwrap();
        let surface = compositor.create_surface(&handle, ());
        let toplevel = shell
            .get_xdg_surface(&surface, &handle, ())
            .get_toplevel(&handle, ());
        surface.commit();
        queue.roundtrip(&mut App).unwrap();
        Self {
            connection,
            surface,
            _toplevel: toplevel,
            _queue: queue,
        }
    }
}

macro_rules! call {
    ($get:expr, $handle:expr, $name:literal as $type:ty, $($argument:expr),* $(,)?) => {{
        #[allow(clippy::macro_metavars_in_unsafe)]
        unsafe {
            let function = $get($handle, $name.as_ptr()).expect("a known function");
            std::mem::transmute::<unsafe extern "system" fn(), $type>(function)($($argument),*)
        }
    }};
}
#[allow(unused_imports)]
pub(crate) use call;

pub static SERIAL: Mutex<()> = Mutex::new(());

#[allow(dead_code)]
pub const IMAGES: u32 = 6;

pub struct Game {
    pub session: Session,
    pub window: Window,
    pub instance: vk::Instance,
    pub physical: vk::PhysicalDevice,
    pub device: vk::Device,
    pub surface: vk::SurfaceKHR,
    pub _directory: tempfile::TempDir,
    pub _serial: MutexGuard<'static, ()>,
}

impl Game {
    pub fn new() -> Self {
        let serial = SERIAL.lock().unwrap_or_else(|error| error.into_inner());
        *CALLS.lock().unwrap_or_else(|error| error.into_inner()) = None;
        install(Driver {
            get_instance_proc_addr: driver_function,
            create_instance,
            enumerate_instance_extension_properties: enumerate_instance_extensions,
        });
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("wayland-0");
        let session = Session::new(socket.clone());
        let window = Window::new(socket);

        let names = [
            c"VK_KHR_surface".as_ptr(),
            c"VK_KHR_wayland_surface".as_ptr(),
        ];
        let info = vk::InstanceCreateInfo::default().enabled_extension_names(&names);
        let mut instance = vk::Instance::null();
        let result = call!(
            vkGetInstanceProcAddr,
            vk::Instance::null(),
            c"vkCreateInstance" as vk::PFN_vkCreateInstance,
            &info,
            ptr::null(),
            &mut instance
        );
        assert_eq!(result, vk::Result::SUCCESS);
        let (mut count, mut physical) = (1, vk::PhysicalDevice::null());
        let _ = call!(
            vkGetInstanceProcAddr,
            instance,
            c"vkEnumeratePhysicalDevices" as vk::PFN_vkEnumeratePhysicalDevices,
            instance,
            &mut count,
            &mut physical
        );

        let names = [c"VK_KHR_swapchain".as_ptr(), c"VK_KHR_present_id".as_ptr()];
        let mut wait = vk::PhysicalDevicePresentWaitFeaturesKHR::default().present_wait(true);
        let mut id = vk::PhysicalDevicePresentIdFeaturesKHR::default().present_id(true);
        let mut kept = vk::PhysicalDeviceVulkan13Features::default();
        let priorities = [1.0];
        let queues = [vk::DeviceQueueCreateInfo::default().queue_priorities(&priorities)];
        let info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&names)
            .push_next(&mut wait)
            .push_next(&mut kept)
            .push_next(&mut id);
        let before = unsafe { kinds(info.p_next) };
        let mut device = vk::Device::null();
        let result = call!(
            vkGetInstanceProcAddr,
            instance,
            c"vkCreateDevice" as vk::PFN_vkCreateDevice,
            physical,
            &info,
            ptr::null(),
            &mut device
        );
        assert_eq!(result, vk::Result::SUCCESS);
        assert_eq!(unsafe { kinds(info.p_next) }, before);

        let info = vk::WaylandSurfaceCreateInfoKHR::default()
            .display(window.connection.backend().display_ptr().cast())
            .surface(window.surface.id().as_ptr().cast());
        let mut surface = vk::SurfaceKHR::null();
        let result = call!(
            vkGetInstanceProcAddr,
            instance,
            c"vkCreateWaylandSurfaceKHR" as vk::PFN_vkCreateWaylandSurfaceKHR,
            instance,
            &info,
            ptr::null(),
            &mut surface
        );
        assert_eq!(result, vk::Result::SUCCESS);
        Self {
            session,
            window,
            instance,
            physical,
            device,
            surface,
            _directory: directory,
            _serial: serial,
        }
    }

    #[allow(dead_code)]
    pub fn limited_swapchain(&self, limit: &str, mode: vk::PresentModeKHR) -> vk::SwapchainKHR {
        std::env::set_var("DIRECTEC_FPS_CAP", limit);
        let swapchain = self.swapchain(mode, vk::SwapchainKHR::null());
        std::env::remove_var("DIRECTEC_FPS_CAP");
        swapchain
    }

    pub fn swapchain(&self, mode: vk::PresentModeKHR, old: vk::SwapchainKHR) -> vk::SwapchainKHR {
        self.coloured_swapchain(mode, old, vk::ColorSpaceKHR::SRGB_NONLINEAR)
    }

    pub fn coloured_swapchain(
        &self,
        mode: vk::PresentModeKHR,
        old: vk::SwapchainKHR,
        colours: vk::ColorSpaceKHR,
    ) -> vk::SwapchainKHR {
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface)
            .min_image_count(3)
            .image_format(vk::Format::R8G8B8A8_UNORM)
            .image_color_space(colours)
            .image_extent(vk::Extent2D {
                width: 640,
                height: 360,
            })
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .present_mode(mode)
            .old_swapchain(old);
        let mut swapchain = vk::SwapchainKHR::null();
        let result = call!(
            vkGetDeviceProcAddr,
            self.device,
            c"vkCreateSwapchainKHR" as vk::PFN_vkCreateSwapchainKHR,
            self.device,
            &info,
            ptr::null(),
            &mut swapchain
        );
        assert_eq!(result, vk::Result::SUCCESS);
        swapchain
    }

    pub fn acquire(&self, swapchain: vk::SwapchainKHR, timeout: u64) -> Result<u32, vk::Result> {
        let mut index = u32::MAX;
        let result = call!(
            vkGetDeviceProcAddr,
            self.device,
            c"vkAcquireNextImageKHR" as vk::PFN_vkAcquireNextImageKHR,
            self.device,
            swapchain,
            timeout,
            vk::Semaphore::from_raw(77),
            vk::Fence::from_raw(78),
            &mut index
        );
        result.result_with_success(index)
    }

    pub fn present(&self, swapchain: vk::SwapchainKHR, index: u32, id: u64) -> vk::Result {
        let (swapchains, indices, ids) = ([swapchain], [index], [id]);
        let (waits, fences) = ([vk::Semaphore::from_raw(GAME)], [vk::Fence::from_raw(80)]);
        let mut ids = vk::PresentIdKHR::default().present_ids(&ids);
        let mut fences = vk::SwapchainPresentFenceInfoEXT::default().fences(&fences);
        let info = vk::PresentInfoKHR::default()
            .wait_semaphores(&waits)
            .swapchains(&swapchains)
            .image_indices(&indices)
            .push_next(&mut ids)
            .push_next(&mut fences);
        call!(
            vkGetDeviceProcAddr,
            self.device,
            c"vkQueuePresentKHR" as vk::PFN_vkQueuePresentKHR,
            vk::Queue::from_raw(5),
            &info
        )
    }

    pub fn wait(&self, swapchain: vk::SwapchainKHR, id: u64, timeout: Duration) -> vk::Result {
        call!(
            vkGetDeviceProcAddr,
            self.device,
            c"vkWaitForPresentKHR" as vk::PFN_vkWaitForPresentKHR,
            self.device,
            swapchain,
            id,
            timeout.as_nanos() as u64
        )
    }

    pub fn destroy_swapchain(&self, swapchain: vk::SwapchainKHR) {
        call!(
            vkGetDeviceProcAddr,
            self.device,
            c"vkDestroySwapchainKHR" as vk::PFN_vkDestroySwapchainKHR,
            self.device,
            swapchain,
            ptr::null()
        );
    }

    pub fn finish(self) {
        call!(
            vkGetDeviceProcAddr,
            self.device,
            c"vkDestroyDevice" as vk::PFN_vkDestroyDevice,
            self.device,
            ptr::null()
        );
        call!(
            vkGetInstanceProcAddr,
            self.instance,
            c"vkDestroySurfaceKHR" as vk::PFN_vkDestroySurfaceKHR,
            self.instance,
            self.surface,
            ptr::null()
        );
        call!(
            vkGetInstanceProcAddr,
            self.instance,
            c"vkDestroyInstance" as vk::PFN_vkDestroyInstance,
            self.instance,
            ptr::null()
        );
        assert!(calls(|calls| calls.objects.is_empty()));
        assert!(self.window.connection.protocol_error().is_none());
    }
}

pub const SECOND: Duration = Duration::from_secs(1);

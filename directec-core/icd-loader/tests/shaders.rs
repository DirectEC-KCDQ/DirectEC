// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! A program that compiles shaders through the loader, with a fake graphics
//! driver whose shaders are the numbers of the pipelines.
#![cfg(target_os = "linux")]

use ash::vk::{self, Handle};
use directec_vulkan::{chain, install, vkGetInstanceProcAddr, Driver};
use std::collections::BTreeMap;
use std::ffi::{c_char, c_void, CStr};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

// The driver

#[derive(Default)]
struct State {
    /// Which driver this one claims to be.
    driver: vk::DriverId,
    next: u64,
    /// Content of the caches alive.
    caches: BTreeMap<u64, Vec<u8>>,
    /// Content given for each cache created.
    given: Vec<Vec<u8>>,
    /// Cache used by each compilation.
    compiled: Vec<u64>,
    /// Shaders this driver was given, with their pipeline or not.
    shaders: Vec<Vec<u32>>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state<T>(read: impl FnOnce(&mut State) -> T) -> T {
    let mut state = STATE.lock().unwrap_or_else(|error| error.into_inner());
    read(state.get_or_insert_with(State::default))
}

fn next() -> u64 {
    state(|state| {
        state.next += 1;
        state.next
    })
}

fn properties() -> vk::PhysicalDeviceProperties {
    vk::PhysicalDeviceProperties {
        api_version: vk::API_VERSION_1_3,
        vendor_id: 0x5143,
        device_id: 9,
        device_name: std::array::from_fn(|index| {
            *b"Adreno (TM) 840\0".get(index).unwrap_or(&0) as c_char
        }),
        pipeline_cache_uuid: [7; 16],
        ..Default::default()
    }
}

fn header() -> Vec<u8> {
    let mut data = Vec::new();
    for field in [32, 1, 0x5143, 9_u32] {
        data.extend(field.to_le_bytes());
    }
    data.extend([7; 16]);
    data
}

unsafe extern "system" fn enumerate_instance_extensions(
    _: *const c_char,
    count: *mut u32,
    _: *mut vk::ExtensionProperties,
) -> vk::Result {
    // SAFETY: the loader gives a valid pointer.
    unsafe { *count = 0 };
    vk::Result::SUCCESS
}

unsafe extern "system" fn create_instance(
    _: *const vk::InstanceCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Instance,
) -> vk::Result {
    // SAFETY: the loader gives a valid pointer.
    unsafe { *output = vk::Instance::from_raw(next()) };
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_instance(_: vk::Instance, _: *const vk::AllocationCallbacks<'_>) {
}

unsafe extern "system" fn enumerate_physical_devices(
    _: vk::Instance,
    count: *mut u32,
    output: *mut vk::PhysicalDevice,
) -> vk::Result {
    // SAFETY: the loader forwards the valid pointers of the test.
    unsafe {
        *count = 1;
        if !output.is_null() {
            *output = vk::PhysicalDevice::from_raw(0x9000);
        }
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn get_properties(
    _: vk::PhysicalDevice,
    output: *mut vk::PhysicalDeviceProperties,
) {
    // SAFETY: the loader gives a valid pointer.
    unsafe { *output = properties() };
}

unsafe extern "system" fn get_properties2(
    _: vk::PhysicalDevice,
    output: *mut vk::PhysicalDeviceProperties2<'_>,
) {
    // SAFETY: the chain is valid, and the type is that of the structure.
    unsafe {
        (*output).properties = properties();
        let kind = vk::StructureType::PHYSICAL_DEVICE_DRIVER_PROPERTIES;
        if let Some(driver) = chain::find_mut((*output).p_next, kind) {
            let driver = driver.cast::<vk::PhysicalDeviceDriverProperties<'_>>();
            (*driver).driver_id = state(|state| state.driver);
        }
    }
}

/// # Safety
/// `info` must be valid.
unsafe fn keep_shader(info: *const vk::ShaderModuleCreateInfo<'_>) {
    // SAFETY: according to the caller.
    let code = unsafe { std::slice::from_raw_parts((*info).p_code, (*info).code_size / 4) };
    state(|state| state.shaders.push(code.to_vec()));
}

/// # Safety
/// `stage` must be valid.
unsafe fn keep_stage(stage: &vk::PipelineShaderStageCreateInfo<'_>) {
    // SAFETY: the chain is valid according to the caller.
    unsafe {
        let kind = vk::StructureType::SHADER_MODULE_CREATE_INFO;
        if let Some(info) = chain::find(stage.p_next, kind) {
            keep_shader(info.cast());
        }
    }
}

unsafe extern "system" fn create_module(
    _: vk::Device,
    info: *const vk::ShaderModuleCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::ShaderModule,
) -> vk::Result {
    // SAFETY: the loader forwards valid pointers.
    unsafe {
        keep_shader(info);
        *output = vk::ShaderModule::from_raw(next());
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn identify_code(
    _: vk::Device,
    info: *const vk::ShaderModuleCreateInfo<'_>,
    _: *mut vk::ShaderModuleIdentifierEXT<'_>,
) {
    // SAFETY: the loader forwards a valid pointer.
    unsafe { keep_shader(info) };
}

unsafe extern "system" fn get_memory_properties(
    _: vk::PhysicalDevice,
    output: *mut vk::PhysicalDeviceMemoryProperties,
) {
    use vk::MemoryPropertyFlags as Flags;
    let uncached = Flags::HOST_VISIBLE | Flags::HOST_COHERENT;
    // SAFETY: the loader gives a valid pointer.
    let output = unsafe { &mut *output };
    *output = vk::PhysicalDeviceMemoryProperties::default();
    output.memory_type_count = 2;
    output.memory_types[0].property_flags = uncached;
    output.memory_types[1].property_flags = uncached | Flags::HOST_CACHED;
}

unsafe extern "system" fn create_device(
    _: vk::PhysicalDevice,
    _: *const vk::DeviceCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Device,
) -> vk::Result {
    // SAFETY: the loader gives a valid pointer.
    unsafe { *output = vk::Device::from_raw(next()) };
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_device(_: vk::Device, _: *const vk::AllocationCallbacks<'_>) {}

unsafe extern "system" fn create_cache(
    _: vk::Device,
    info: *const vk::PipelineCacheCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::PipelineCache,
) -> vk::Result {
    let handle = next();
    // SAFETY: the structure is valid, and its data not null if there is any.
    let given = unsafe {
        *output = vk::PipelineCache::from_raw(handle);
        match (*info).initial_data_size {
            0 => Vec::new(),
            size => std::slice::from_raw_parts((*info).p_initial_data.cast(), size).to_vec(),
        }
    };
    state(|state| {
        let content = if given.is_empty() {
            header()
        } else {
            given.clone()
        };
        state.caches.insert(handle, content);
        state.given.push(given);
    });
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_cache(
    _: vk::Device,
    cache: vk::PipelineCache,
    _: *const vk::AllocationCallbacks<'_>,
) {
    assert!(state(|state| state.caches.remove(&cache.as_raw())).is_some());
}

unsafe extern "system" fn get_cache_data(
    _: vk::Device,
    cache: vk::PipelineCache,
    size: *mut usize,
    output: *mut c_void,
) -> vk::Result {
    let content = state(|state| state.caches[&cache.as_raw()].clone());
    // SAFETY: the loader follows the two calls idiom.
    unsafe {
        if !output.is_null() {
            assert!(*size >= content.len());
            std::ptr::copy_nonoverlapping(content.as_ptr(), output.cast(), content.len());
        }
        *size = content.len();
    }
    vk::Result::SUCCESS
}

/// The compiled shader of each pipeline is one byte: how many there were.
fn compile(cache: vk::PipelineCache) -> vk::Pipeline {
    state(|state| {
        state.compiled.push(cache.as_raw());
        let number = state.compiled.len() as u8;
        if let Some(content) = state.caches.get_mut(&cache.as_raw()) {
            content.push(number);
        }
    });
    vk::Pipeline::from_raw(next())
}

unsafe extern "system" fn create_graphics(
    _: vk::Device,
    cache: vk::PipelineCache,
    count: u32,
    info: *const vk::GraphicsPipelineCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Pipeline,
) -> vk::Result {
    assert_eq!(count, 1);
    // SAFETY: the loader forwards the valid pointers of the test.
    unsafe {
        for stage in 0..(*info).stage_count as usize {
            keep_stage(&*(*info).p_stages.add(stage));
        }
        *output = compile(cache);
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn create_compute(
    _: vk::Device,
    cache: vk::PipelineCache,
    count: u32,
    info: *const vk::ComputePipelineCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Pipeline,
) -> vk::Result {
    assert_eq!(count, 1);
    // SAFETY: the loader forwards the valid pointers of the test.
    unsafe {
        keep_stage(&(*info).stage);
        *output = compile(cache);
    }
    vk::Result::SUCCESS
}

macro_rules! table {
    ($name:expr, $($vulkan:literal => $function:expr, $type:ty;)*) => {
        match $name.to_bytes_with_nul() {
            $($vulkan => {
                let function: $type = $function;
                // SAFETY: function pointers of the same convention.
                Some(unsafe {
                    std::mem::transmute::<$type, unsafe extern "system" fn()>(function)
                })
            })*
            _ => None,
        }
    };
}

unsafe extern "system" fn device_function(
    _: vk::Device,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    // SAFETY: the loader gives a valid string.
    let name = unsafe { CStr::from_ptr(name) };
    table! { name,
        b"vkDestroyDevice\0" => destroy_device, vk::PFN_vkDestroyDevice;
        b"vkCreatePipelineCache\0" => create_cache, vk::PFN_vkCreatePipelineCache;
        b"vkDestroyPipelineCache\0" => destroy_cache, vk::PFN_vkDestroyPipelineCache;
        b"vkGetPipelineCacheData\0" => get_cache_data, vk::PFN_vkGetPipelineCacheData;
        b"vkCreateGraphicsPipelines\0" => create_graphics, vk::PFN_vkCreateGraphicsPipelines;
        b"vkCreateComputePipelines\0" => create_compute, vk::PFN_vkCreateComputePipelines;
        b"vkCreateShaderModule\0" => create_module, vk::PFN_vkCreateShaderModule;
        b"vkGetShaderModuleCreateInfoIdentifierEXT\0" => identify_code,
            vk::PFN_vkGetShaderModuleCreateInfoIdentifierEXT;
    }
}

unsafe extern "system" fn instance_function(
    _: vk::Instance,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    // SAFETY: the loader gives a valid string.
    let name = unsafe { CStr::from_ptr(name) };
    table! { name,
        b"vkDestroyInstance\0" => destroy_instance, vk::PFN_vkDestroyInstance;
        b"vkEnumeratePhysicalDevices\0" => enumerate_physical_devices,
            vk::PFN_vkEnumeratePhysicalDevices;
        b"vkGetPhysicalDeviceProperties\0" => get_properties,
            vk::PFN_vkGetPhysicalDeviceProperties;
        b"vkGetPhysicalDeviceProperties2\0" => get_properties2,
            vk::PFN_vkGetPhysicalDeviceProperties2;
        b"vkGetPhysicalDeviceMemoryProperties\0" => get_memory_properties,
            vk::PFN_vkGetPhysicalDeviceMemoryProperties;
        b"vkCreateDevice\0" => create_device, vk::PFN_vkCreateDevice;
        b"vkGetDeviceProcAddr\0" => device_function, vk::PFN_vkGetDeviceProcAddr;
    }
}

// The program

static SERIAL: Mutex<()> = Mutex::new(());

/// Tests share the driver and the variables of the process: one at a time.
fn prepare(driver: vk::DriverId, variables: &[(&str, &str)]) -> MutexGuard<'static, ()> {
    let serial = SERIAL.lock().unwrap_or_else(|error| error.into_inner());
    install(Driver {
        get_instance_proc_addr: instance_function,
        create_instance,
        enumerate_instance_extension_properties: enumerate_instance_extensions,
    });
    state(|state| {
        *state = State {
            driver,
            ..Default::default()
        }
    });
    for name in ["DIRECTEC_PIPELINE_CACHE", "DIRECTEC_HOST_CACHED"] {
        std::env::remove_var(name);
    }
    for (name, value) in variables {
        std::env::set_var(name, value);
    }
    serial
}

/// Runs `play` with a device, then closes everything.
fn session(play: impl FnOnce(&ash::Instance, vk::PhysicalDevice, &ash::Device)) {
    let get_instance_proc_addr = vkGetInstanceProcAddr;
    // SAFETY: the functions of the loader, called as Vulkan specifies.
    unsafe {
        let entry = ash::Entry::from_static_fn(ash::StaticFn {
            get_instance_proc_addr,
        });
        let instance = entry
            .create_instance(&vk::InstanceCreateInfo::default(), None)
            .unwrap();
        let physical = instance.enumerate_physical_devices().unwrap()[0];
        let device = instance
            .create_device(physical, &vk::DeviceCreateInfo::default(), None)
            .unwrap();
        play(&instance, physical, &device);
        device.destroy_device(None);
        instance.destroy_instance(None);
    }
}

fn draw(device: &ash::Device, cache: vk::PipelineCache) {
    let info = [vk::GraphicsPipelineCreateInfo::default()];
    // SAFETY: the fake driver does not read the description.
    unsafe { device.create_graphics_pipelines(cache, &info, None) }.unwrap();
}

fn dispatch(device: &ash::Device, cache: vk::PipelineCache) {
    let info = [vk::ComputePipelineCreateInfo::default()];
    // SAFETY: as above.
    unsafe { device.create_compute_pipelines(cache, &info, None) }.unwrap();
}

/// Content of the files, without the empty ones that are only locked.
fn files(directory: &Path) -> Vec<Vec<u8>> {
    std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension() != Some("lock".as_ref()))
        .map(|path| std::fs::read(path).unwrap())
        .collect()
}

/// A specialization constant copied by the instruction `operation`.
fn copying(operation: u32) -> Vec<u32> {
    vec![
        0x0723_0203,
        0x0001_0600,
        0,
        9,
        0,
        4 << 16 | 21,
        1,
        32,
        0,
        4 << 16 | 50,
        1,
        2,
        0,
        4 << 16 | operation,
        1,
        3,
        2,
    ]
}

#[test]
fn shaders_are_repaired_for_the_driver_that_refuses_them() {
    const COPY: u32 = 83;
    const BITCAST: u32 = 124;
    for (driver, given) in [
        (vk::DriverId::QUALCOMM_PROPRIETARY, BITCAST),
        (vk::DriverId::MESA_TURNIP, COPY),
    ] {
        let _serial = prepare(driver, &[]);
        let code = copying(COPY);
        session(|instance, _, device| {
            let mut module = vk::ShaderModuleCreateInfo::default().code(&code);
            let null = vk::PipelineCache::null();
            // SAFETY: every structure lives long enough, and the types are those of the names.
            unsafe {
                device.create_shader_module(&module, None).unwrap();
                let name = c"vkGetShaderModuleCreateInfoIdentifierEXT".as_ptr();
                let identify = instance.get_device_proc_addr(device.handle(), name);
                let identify: vk::PFN_vkGetShaderModuleCreateInfoIdentifierEXT =
                    std::mem::transmute(identify.unwrap());
                let mut identifier = vk::ShaderModuleIdentifierEXT::default();
                identify(device.handle(), &module, &mut identifier);
                let stage = vk::PipelineShaderStageCreateInfo::default().push_next(&mut module);
                let compute = [vk::ComputePipelineCreateInfo::default().stage(stage)];
                device
                    .create_compute_pipelines(null, &compute, None)
                    .unwrap();
                let stages = [stage];
                let graphics = [vk::GraphicsPipelineCreateInfo::default().stages(&stages)];
                device
                    .create_graphics_pipelines(null, &graphics, None)
                    .unwrap();
            }
            // Those of the application are as before.
            assert_eq!(module.p_code, code.as_ptr());
        });
        state(|state| assert_eq!(state.shaders, vec![copying(given); 4]));
        assert_eq!(code, copying(COPY));
    }
}

#[test]
fn texel_buffers_are_announced_as_they_work() {
    for (driver, announced) in [
        (vk::DriverId::QUALCOMM_PROPRIETARY, vk::TRUE),
        (vk::DriverId::MESA_TURNIP, vk::FALSE),
    ] {
        let _serial = prepare(driver, &[]);
        session(|instance, physical, _| {
            let mut found = vk::PhysicalDeviceVulkan13Properties::default();
            let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut found);
            // SAFETY: the structures are valid.
            unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
            assert_eq!(
                [
                    found.storage_texel_buffer_offset_single_texel_alignment,
                    found.uniform_texel_buffer_offset_single_texel_alignment,
                ],
                [announced; 2]
            );
        });
    }
}

#[test]
fn the_shaders_of_the_phone_survive_the_session() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pipelines");
    let _serial = prepare(
        vk::DriverId::QUALCOMM_PROPRIETARY,
        &[("DIRECTEC_PIPELINE_CACHE", path.to_str().unwrap())],
    );
    session(|_, _, device| {
        draw(device, vk::PipelineCache::null());
        dispatch(device, vk::PipelineCache::null());
    });
    let content = [header(), vec![1, 2]].concat();
    assert_eq!(files(&path), std::slice::from_ref(&content));
    // The first session starts with nothing, the second one with the first's.
    session(|_, _, device| draw(device, vk::PipelineCache::null()));
    state(|state| {
        assert_eq!(state.given, [Vec::new(), content.clone()]);
        assert!(state.caches.is_empty(), "a cache was not destroyed");
        assert!(!state.compiled.contains(&0));
    });
    assert_eq!(files(&path), [[content, vec![3]].concat()]);
}

#[test]
fn a_program_with_its_own_cache_keeps_it() {
    let directory = tempfile::tempdir().unwrap();
    let _serial = prepare(
        vk::DriverId::QUALCOMM_PROPRIETARY,
        &[(
            "DIRECTEC_PIPELINE_CACHE",
            directory.path().to_str().unwrap(),
        )],
    );
    session(|_, _, device| {
        let info = vk::PipelineCacheCreateInfo::default();
        // SAFETY: the fake driver only needs an alive device.
        let cache = unsafe { device.create_pipeline_cache(&info, None) }.unwrap();
        draw(device, cache);
        dispatch(device, cache);
        assert_eq!(state(|state| state.compiled.clone()), [cache.as_raw(); 2]);
        // SAFETY: not used any more.
        unsafe { device.destroy_pipeline_cache(cache, None) };
    });
    assert_eq!(files(directory.path()), Vec::<Vec<u8>>::new());
}

#[test]
fn drivers_that_keep_their_shaders_are_left_alone() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().to_str().unwrap();
    for (driver, variables) in [
        (
            vk::DriverId::MESA_TURNIP,
            vec![("DIRECTEC_PIPELINE_CACHE", path)],
        ),
        (vk::DriverId::QUALCOMM_PROPRIETARY, Vec::new()),
    ] {
        let _serial = prepare(driver, &variables);
        session(|_, _, device| draw(device, vk::PipelineCache::null()));
        assert_eq!(state(|state| state.compiled.clone()), [0]);
        assert_eq!(files(directory.path()), Vec::<Vec<u8>>::new());
    }
}

#[test]
fn programs_write_in_cached_memory_unless_told_otherwise() {
    use vk::MemoryPropertyFlags as Flags;
    let uncached = Flags::HOST_VISIBLE | Flags::HOST_COHERENT;
    for (variables, expected) in [
        (vec![], Flags::empty()),
        (vec![("DIRECTEC_HOST_CACHED", "0")], uncached),
    ] {
        let _serial = prepare(vk::DriverId::QUALCOMM_PROPRIETARY, &variables);
        session(|instance, physical, _| {
            // SAFETY: the instance is alive.
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            assert_eq!(memory.memory_types[0].property_flags, expected);
            assert_eq!(
                memory.memory_types[1].property_flags,
                uncached | Flags::HOST_CACHED
            );
        });
    }
}

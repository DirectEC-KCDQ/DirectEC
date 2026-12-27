// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::calls;
use crate::driver::{self, Driver};
use crate::pipelines::{Keeper, Store, QUIET};
use crate::platform;
use crate::recording::{self, Functions, Graphics, Program, Recording};
use crate::repairs::{self, graphics_stages, Stages};
use crate::surface::{self, Surface, PRESENT_MODES};
use crate::swapchain::Swapchain;
use crate::{chain, extensions, memory, textures, turbo};
use ash::vk::{self, Handle};
use directec_cores::nano;
use directec_shader_engine::{Object, Pipelines as PipelineKind};
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr};
use std::ptr;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};
use std::time::Instant;

pub type Function = unsafe extern "system" fn();

pub struct Instance {
    pub raw: ash::Instance,
    driver: &'static Driver,
    program: Option<Program>,
    has_hdr10: bool,
}

pub struct Device {
    pub raw: ash::Device,
    pub buffers: ash::android::external_memory_android_hardware_buffer::Device,
    pub semaphores: ash::khr::external_semaphore_fd::Device,
    pub fences: ash::khr::external_fence_fd::Device,
    instance: Arc<Instance>,
    physical: vk::PhysicalDevice,
    pipelines: Option<Pipelines>,
    recording: Option<Recording>,
    drawing_queues: HashMap<u64, u32>,
    pub textures: Option<textures::Textures>,
    needs_repairs: bool,
    identify_code: Option<vk::PFN_vkGetShaderModuleCreateInfoIdentifierEXT>,
}

struct Pipelines {
    cache: vk::PipelineCache,
    keeper: Keeper,
}

const KEEPS_SHADERS: [vk::DriverId; 3] = [
    vk::DriverId::MESA_TURNIP,
    vk::DriverId::MESA_PANVK,
    vk::DriverId::MESA_RADV,
];

pub struct Handles<T>(LazyLock<RwLock<HashMap<u64, Arc<T>>>>);

impl<T> Handles<T> {
    pub const fn new() -> Self {
        Self(LazyLock::new(RwLock::default))
    }

    pub fn get(&self, handle: impl Handle) -> Option<Arc<T>> {
        let map = self.0.read().unwrap_or_else(PoisonError::into_inner);
        map.get(&handle.as_raw()).cloned()
    }

    pub fn insert(&self, handle: impl Handle, value: Arc<T>) {
        let mut map = self.0.write().unwrap_or_else(PoisonError::into_inner);
        map.insert(handle.as_raw(), value);
    }

    pub fn retain(&self, keep: impl Fn(u64, &Arc<T>) -> bool) {
        let mut map = self.0.write().unwrap_or_else(PoisonError::into_inner);
        map.retain(|&handle, value| keep(handle, value));
    }

    pub fn remove(&self, handle: impl Handle) -> Option<Arc<T>> {
        let mut map = self.0.write().unwrap_or_else(PoisonError::into_inner);
        map.remove(&handle.as_raw())
    }

    pub fn all(&self, wanted: impl Fn(&Arc<T>) -> bool) -> Vec<Arc<T>> {
        let map = self.0.read().unwrap_or_else(PoisonError::into_inner);
        map.values()
            .filter(|value| wanted(value))
            .cloned()
            .collect()
    }

    pub fn keys(&self, wanted: impl Fn(&Arc<T>) -> bool) -> Vec<u64> {
        let map = self.0.read().unwrap_or_else(PoisonError::into_inner);
        let wanted = map.iter().filter(|(_, value)| wanted(value));
        wanted.map(|(&handle, _)| handle).collect()
    }
}

static INSTANCES: Handles<Instance> = Handles::new();
pub static PHYSICAL_DEVICES: Handles<Instance> = Handles::new();
pub static DEVICES: Handles<Device> = Handles::new();

const FEATURES: [vk::StructureType; 3] = [
    vk::StructureType::PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_EXT,
    vk::StructureType::PHYSICAL_DEVICE_PRESENT_ID_FEATURES_KHR,
    vk::StructureType::PHYSICAL_DEVICE_PRESENT_WAIT_FEATURES_KHR,
];

impl Instance {
    pub unsafe fn function<T: Copy>(&self, names: &[&CStr]) -> Option<T> {
        const { assert!(size_of::<T>() == size_of::<Function>()) };
        names.iter().find_map(|name| unsafe {
            (self.driver.get_instance_proc_addr)(self.raw.handle(), name.as_ptr())
                .map(|function| std::mem::transmute_copy::<Function, T>(&function))
        })
    }
}

impl Pipelines {
    fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &ash::Device,
    ) -> Option<Self> {
        let directory = crate::caches::folder("DIRECTEC_PIPELINE_CACHE", "gpu/pipelines")?;
        if KEEPS_SHADERS.contains(&driver_properties(instance, physical).driver_id) {
            return None;
        }
        let properties = unsafe { instance.raw.get_physical_device_properties(physical) };
        let program = std::fs::read_to_string("/proc/self/comm").unwrap_or_default();
        let mut store = Store::new(&directory, &program, &properties)
            .inspect_err(|error| eprintln!("directec-vulkan: shaders not kept: {error}"))
            .ok()?;
        let create = |content: &[u8]| {
            let info = vk::PipelineCacheCreateInfo::default().initial_data(content);
            unsafe { device.create_pipeline_cache(&info, None) }
        };
        let cache = create(&store.read()).or_else(|_| create(&[])).ok()?;
        store.accepted();
        let prepare = || {
            platform::block_signals();
            platform::lower_priority();
        };
        let content = {
            let device = device.clone();
            move || unsafe { device.get_pipeline_cache_data(cache) }.ok()
        };
        match Keeper::new(store, QUIET, prepare, content) {
            Ok(keeper) => Some(Self { cache, keeper }),
            Err(_) => {
                unsafe { device.destroy_pipeline_cache(cache, None) };
                None
            }
        }
    }
}

fn driver_properties(
    instance: &Instance,
    physical: vk::PhysicalDevice,
) -> vk::PhysicalDeviceDriverProperties<'static> {
    let mut driver = vk::PhysicalDeviceDriverProperties::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut driver);
    unsafe {
        if let Some(query) = instance.function::<vk::PFN_vkGetPhysicalDeviceProperties2>(&[
            c"vkGetPhysicalDeviceProperties2",
            c"vkGetPhysicalDeviceProperties2KHR",
        ]) {
            query(physical, &mut properties);
        }
    }
    driver
}

impl Device {
    fn compile(
        &self,
        cache: vk::PipelineCache,
        call: impl FnOnce(vk::PipelineCache) -> vk::Result,
    ) -> vk::Result {
        let start = Instant::now();
        let result = match &self.pipelines {
            Some(ours) if cache == vk::PipelineCache::null() => {
                let result = call(ours.cache);
                ours.keeper.notice();
                result
            }
            _ => call(cache),
        };
        nano::compiled(start.elapsed());
        result
    }

    unsafe fn keep_pipelines<T>(
        &self,
        kind: PipelineKind,
        infos: *const T,
        count: u32,
        output: *const vk::Pipeline,
        result: vk::Result,
    ) {
        if let (vk::Result::SUCCESS, Some(recording)) = (result, &self.recording) {
            unsafe {
                let pipelines = slice(output, count);
                recording.keep_pipelines(kind, self.raw.handle(), infos, pipelines);
            }
        }
    }

    pub fn drawing_family(&self, queue: vk::Queue) -> Option<u32> {
        self.drawing_queues.get(&queue.as_raw()).copied()
    }

    pub fn memory_properties(&self) -> vk::PhysicalDeviceMemoryProperties {
        unsafe { (self.instance.raw).get_physical_device_memory_properties(self.physical) }
    }

    pub fn can_share(&self, create: &vk::ImageCreateInfo<'_>) -> bool {
        let (format, usage) = (create.format, create.usage);
        unsafe { shared_image_usage(&self.instance, self.physical, format, usage, create.flags) }
            .is_some()
    }

    pub fn buffer_usage(&self, create: &vk::ImageCreateInfo<'_>) -> u64 {
        unsafe {
            shared_image_usage(
                &self.instance,
                self.physical,
                create.format,
                create.usage,
                create.flags,
            )
        }
        .unwrap_or(0)
    }
}

unsafe fn shared_image_usage(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    format: vk::Format,
    usage: vk::ImageUsageFlags,
    flags: vk::ImageCreateFlags,
) -> Option<u64> {
    let query: vk::PFN_vkGetPhysicalDeviceImageFormatProperties2 = unsafe {
        instance.function(&[
            c"vkGetPhysicalDeviceImageFormatProperties2",
            c"vkGetPhysicalDeviceImageFormatProperties2KHR",
        ])
    }?;
    let mut external = vk::PhysicalDeviceExternalImageFormatInfo::default()
        .handle_type(vk::ExternalMemoryHandleTypeFlags::ANDROID_HARDWARE_BUFFER_ANDROID);
    let info = vk::PhysicalDeviceImageFormatInfo2::default()
        .format(format)
        .ty(vk::ImageType::TYPE_2D)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(usage)
        .flags(flags)
        .push_next(&mut external);
    let mut buffer = vk::AndroidHardwareBufferUsageANDROID::default();
    let mut properties = vk::ImageFormatProperties2::default().push_next(&mut buffer);
    let result = unsafe { query(physical, &info, &mut properties) };
    (result == vk::Result::SUCCESS).then_some(buffer.android_hardware_buffer_usage)
}

unsafe fn names<'a>(names: *const *const c_char, count: u32) -> Vec<&'a CStr> {
    if names.is_null() {
        return Vec::new();
    }
    unsafe { std::slice::from_raw_parts(names, count as usize) }
        .iter()
        .map(|&name| unsafe { CStr::from_ptr(name) })
        .collect()
}

pub unsafe fn slice<'a, T>(items: *const T, count: u32) -> &'a [T] {
    if items.is_null() {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(items, count as usize) }
}

pub fn is_writable(address: *const c_void) -> bool {
    let Ok((output, input)) = rustix::pipe::pipe() else {
        return false;
    };
    unsafe {
        use std::os::fd::AsRawFd;
        libc::write(input.as_raw_fd(), address, 8) == 8
            && libc::read(output.as_raw_fd(), address.cast_mut(), 8) == 8
    }
}

fn read_all<T: Copy + Default>(
    mut call: impl FnMut(*mut u32, *mut T) -> vk::Result,
) -> Result<Vec<T>, vk::Result> {
    loop {
        let mut count = 0;
        call(&mut count, ptr::null_mut()).result()?;
        let mut items = vec![T::default(); count as usize];
        match call(&mut count, items.as_mut_ptr()) {
            vk::Result::INCOMPLETE => {}
            result => {
                result.result()?;
                items.truncate(count as usize);
                return Ok(items);
            }
        }
    }
}

unsafe extern "system" fn enumerate_instance_version(version: *mut u32) -> vk::Result {
    let function = driver::current().and_then(|driver| unsafe {
        (driver.get_instance_proc_addr)(
            vk::Instance::null(),
            c"vkEnumerateInstanceVersion".as_ptr(),
        )
    });
    match function {
        Some(function) => unsafe {
            std::mem::transmute::<Function, vk::PFN_vkEnumerateInstanceVersion>(function)(version)
        },
        None => {
            unsafe { *version = vk::API_VERSION_1_0 };
            vk::Result::SUCCESS
        }
    }
}

unsafe extern "system" fn enumerate_instance_layers(
    count: *mut u32,
    output: *mut vk::LayerProperties,
) -> vk::Result {
    unsafe { extensions::enumerate(&[], count, output) }
}

unsafe extern "system" fn enumerate_instance_extensions(
    layer: *const c_char,
    count: *mut u32,
    output: *mut vk::ExtensionProperties,
) -> vk::Result {
    if !layer.is_null() {
        return vk::Result::ERROR_LAYER_NOT_PRESENT;
    }
    let Some(driver) = driver::current() else {
        return vk::Result::ERROR_INCOMPATIBLE_DRIVER;
    };
    let list = read_all(|count, items| unsafe {
        (driver.enumerate_instance_extension_properties)(ptr::null(), count, items)
    });
    match list {
        Ok(list) => {
            let list = extensions::advertise(&list, &extensions::INSTANCE);
            unsafe { extensions::enumerate(&list, count, output) }
        }
        Err(error) => error,
    }
}

unsafe extern "system" fn create_instance(
    info: *const vk::InstanceCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Instance,
) -> vk::Result {
    let Some(driver) = driver::current() else {
        return vk::Result::ERROR_INCOMPATIBLE_DRIVER;
    };
    directec_flux::join_from_environment();
    let mut info = unsafe { *info };
    let requested = unsafe {
        names(
            info.pp_enabled_extension_names,
            info.enabled_extension_count,
        )
    };
    let forwarded: Vec<_> = extensions::forward(&requested, &extensions::INSTANCE, &[])
        .into_iter()
        .map(CStr::as_ptr)
        .collect();
    info.enabled_extension_count = forwarded.len() as u32;
    info.pp_enabled_extension_names = forwarded.as_ptr();
    #[cfg(directec_guest)]
    let _without = {
        let callbacks = [
            vk::StructureType::DEBUG_UTILS_MESSENGER_CREATE_INFO_EXT,
            vk::StructureType::DEBUG_REPORT_CALLBACK_CREATE_INFO_EXT,
        ];
        let without = unsafe { chain::Without::new(info.p_next, &callbacks, is_writable) };
        let Some(without) = without else {
            return vk::Result::ERROR_INITIALIZATION_FAILED;
        };
        info.p_next = without.head();
        without
    };
    let result = unsafe { (driver.create_instance)(&info, allocator, output) };
    if result == vk::Result::SUCCESS {
        let (handle, raw) = unsafe {
            let handle = *output;
            let raw = ash::Instance::load_with(
                |name| {
                    (driver.get_instance_proc_addr)(handle, name.as_ptr())
                        .map_or(ptr::null(), |function| function as *const c_void)
                },
                handle,
            );
            (handle, raw)
        };
        let program = unsafe { Program::new(info.p_application_info) };
        let instance = Instance {
            raw,
            driver,
            program,
            has_hdr10: requested.contains(&extensions::COLOUR_SPACES)
                && std::env::var_os("DIRECTEC_HDR").is_some_and(|value| value == "1"),
        };
        INSTANCES.insert(handle, Arc::new(instance));
    }
    result
}

unsafe extern "system" fn destroy_instance(
    handle: vk::Instance,
    allocator: *const vk::AllocationCallbacks<'_>,
) {
    let Some(instance) = INSTANCES.get(handle) else {
        return;
    };
    let gone = PHYSICAL_DEVICES.keys(|owner| owner.raw.handle() == handle);
    textures::forget(|physical| gone.contains(&physical));
    PHYSICAL_DEVICES.retain(|_, owner| owner.raw.handle() != handle);
    INSTANCES.retain(|key, _| key != handle.as_raw());
    unsafe { (instance.raw.fp_v1_0().destroy_instance)(handle, allocator) }
}

unsafe extern "system" fn enumerate_physical_devices(
    handle: vk::Instance,
    count: *mut u32,
    output: *mut vk::PhysicalDevice,
) -> vk::Result {
    let Some(instance) = INSTANCES.get(handle) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    unsafe {
        let result = (instance.raw.fp_v1_0().enumerate_physical_devices)(handle, count, output);
        if result.as_raw() >= 0 && !output.is_null() {
            for &physical in slice(output, *count) {
                PHYSICAL_DEVICES.insert(physical, instance.clone());
            }
        }
        result
    }
}

unsafe extern "system" fn enumerate_physical_device_groups(
    handle: vk::Instance,
    count: *mut u32,
    output: *mut vk::PhysicalDeviceGroupProperties<'_>,
) -> vk::Result {
    let Some(instance) = INSTANCES.get(handle) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    unsafe {
        let Some(function) = instance.function::<vk::PFN_vkEnumeratePhysicalDeviceGroups>(&[
            c"vkEnumeratePhysicalDeviceGroups",
            c"vkEnumeratePhysicalDeviceGroupsKHR",
        ]) else {
            return vk::Result::ERROR_INITIALIZATION_FAILED;
        };
        let result = function(handle, count, output);
        if result.as_raw() >= 0 && !output.is_null() {
            for group in slice(output, *count) {
                let members = group.physical_device_count as usize;
                for &physical in group.physical_devices.iter().take(members) {
                    PHYSICAL_DEVICES.insert(physical, instance.clone());
                }
            }
        }
        result
    }
}

fn driver_extensions(
    instance: &Instance,
    physical: vk::PhysicalDevice,
) -> Result<Vec<vk::ExtensionProperties>, vk::Result> {
    let function = instance.raw.fp_v1_0().enumerate_device_extension_properties;
    read_all(|count, items| unsafe { function(physical, ptr::null(), count, items) })
}

unsafe extern "system" fn enumerate_device_extensions(
    physical: vk::PhysicalDevice,
    layer: *const c_char,
    count: *mut u32,
    output: *mut vk::ExtensionProperties,
) -> vk::Result {
    if !layer.is_null() {
        return vk::Result::ERROR_LAYER_NOT_PRESENT;
    }
    let Some(instance) = PHYSICAL_DEVICES.get(physical) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    match driver_extensions(&instance, physical) {
        Ok(mut list) => {
            if textures::emulation(&instance, physical).is_some() {
                let is_hidden = |found: &vk::ExtensionProperties| {
                    (found.extension_name_as_c_str())
                        .is_ok_and(|name| textures::HIDDEN.contains(&name))
                };
                list.retain(|found| !is_hidden(found));
            }
            let has = |wanted: &&CStr| {
                list.iter()
                    .any(|properties| properties.extension_name_as_c_str() == Ok(*wanted))
            };
            let ours: &[_] = if extensions::REQUIRED.iter().all(has) {
                &extensions::DEVICE
            } else {
                &[]
            };
            let list = extensions::advertise(&list, ours);
            unsafe { extensions::enumerate(&list, count, output) }
        }
        Err(error) => error,
    }
}

unsafe extern "system" fn get_features2(
    physical: vk::PhysicalDevice,
    features: *mut vk::PhysicalDeviceFeatures2<'_>,
) {
    let Some(instance) = PHYSICAL_DEVICES.get(physical) else {
        return;
    };
    unsafe {
        if let Some(function) = instance.function::<vk::PFN_vkGetPhysicalDeviceFeatures2>(&[
            c"vkGetPhysicalDeviceFeatures2",
            c"vkGetPhysicalDeviceFeatures2KHR",
        ]) {
            function(physical, features);
        }
        if let Some(emulation) = textures::emulation(&instance, physical) {
            if let Some(emulation) = &*emulation {
                emulation.announce(&mut (*features).features);
            }
        }
        for kind in FEATURES {
            if let Some(found) = chain::find_mut((*features).p_next, kind) {
                (*found.cast::<vk::PhysicalDevicePresentIdFeaturesKHR>()).present_id = vk::TRUE;
            }
        }
    }
}

unsafe extern "system" fn get_properties2(
    physical: vk::PhysicalDevice,
    properties: *mut vk::PhysicalDeviceProperties2<'_>,
) {
    let Some(instance) = PHYSICAL_DEVICES.get(physical) else {
        return;
    };
    unsafe {
        if let Some(function) = instance.function::<vk::PFN_vkGetPhysicalDeviceProperties2>(&[
            c"vkGetPhysicalDeviceProperties2",
            c"vkGetPhysicalDeviceProperties2KHR",
        ]) {
            function(physical, properties);
        }
        let driver = driver_properties(&instance, physical).driver_id;
        let name = (*properties).properties.device_name_as_c_str();
        if name.is_ok_and(|name| repairs::reads_any_texel(driver, name)) {
            repairs::announce_any_texel((*properties).p_next);
        }
    }
}

fn memory_limit() -> Option<u64> {
    static LIMIT: LazyLock<Option<u64>> = LazyLock::new(|| {
        memory::limit_from(std::env::var("DIRECTEC_VRAM_MB").ok().as_deref())
            .or_else(|| memory::automatic(&std::fs::read_to_string("/proc/meminfo").ok()?))
    });
    *LIMIT
}

fn adjust_memory(properties: &mut vk::PhysicalDeviceMemoryProperties) {
    memory::clamp_heaps(properties, memory_limit());
    if std::env::var_os("DIRECTEC_HOST_CACHED").is_none_or(|value| value != "0") {
        memory::prefer_cached(properties);
    }
}

unsafe extern "system" fn get_memory_properties(
    physical: vk::PhysicalDevice,
    output: *mut vk::PhysicalDeviceMemoryProperties,
) {
    if let Some(instance) = PHYSICAL_DEVICES.get(physical) {
        unsafe {
            (instance.raw.fp_v1_0().get_physical_device_memory_properties)(physical, output);
            adjust_memory(&mut *output);
        }
    }
}

unsafe extern "system" fn get_memory_properties2(
    physical: vk::PhysicalDevice,
    output: *mut vk::PhysicalDeviceMemoryProperties2<'_>,
) {
    let Some(instance) = PHYSICAL_DEVICES.get(physical) else {
        return;
    };
    unsafe {
        if let Some(function) =
            instance.function::<vk::PFN_vkGetPhysicalDeviceMemoryProperties2>(&[
                c"vkGetPhysicalDeviceMemoryProperties2",
                c"vkGetPhysicalDeviceMemoryProperties2KHR",
            ])
        {
            function(physical, output);
        }
        adjust_memory(&mut (*output).memory_properties);
        let budget = chain::find_mut(
            (*output).p_next,
            vk::StructureType::PHYSICAL_DEVICE_MEMORY_BUDGET_PROPERTIES_EXT,
        );
        if let Some(budget) = budget {
            let heaps = &(*output).memory_properties;
            memory::clamp_budget(&mut *budget.cast(), heaps, memory_limit());
        }
    }
}

unsafe fn surface<'a>(handle: vk::SurfaceKHR) -> Option<&'a Surface> {
    unsafe { (handle.as_raw() as *const Surface).as_ref() }
}

unsafe extern "system" fn create_wayland_surface(
    _: vk::Instance,
    info: *const vk::WaylandSurfaceCreateInfoKHR<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::SurfaceKHR,
) -> vk::Result {
    unsafe {
        let surface = Box::new(Surface::new((*info).display.cast(), (*info).surface.cast()));
        *output = vk::SurfaceKHR::from_raw(Box::into_raw(surface) as u64);
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn create_headless_surface(
    _: vk::Instance,
    _: *const vk::HeadlessSurfaceCreateInfoEXT<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::SurfaceKHR,
) -> vk::Result {
    let surface = Box::into_raw(Box::new(Surface::hidden()));
    unsafe { *output = vk::SurfaceKHR::from_raw(surface as u64) };
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_surface(
    _: vk::Instance,
    handle: vk::SurfaceKHR,
    _: *const vk::AllocationCallbacks<'_>,
) {
    if handle != vk::SurfaceKHR::null() {
        drop(unsafe { Box::from_raw(handle.as_raw() as *mut Surface) });
    }
}

unsafe extern "system" fn get_surface_support(
    physical: vk::PhysicalDevice,
    family: u32,
    _: vk::SurfaceKHR,
    output: *mut vk::Bool32,
) -> vk::Result {
    unsafe { *output = get_wayland_support(physical, family, ptr::null_mut()) };
    vk::Result::SUCCESS
}

unsafe extern "system" fn get_wayland_support(
    _: vk::PhysicalDevice,
    _: u32,
    _: *mut vk::wl_display,
) -> vk::Bool32 {
    vk::TRUE
}

unsafe extern "system" fn get_surface_capabilities(
    _: vk::PhysicalDevice,
    _: vk::SurfaceKHR,
    output: *mut vk::SurfaceCapabilitiesKHR,
) -> vk::Result {
    unsafe { *output = surface::capabilities() };
    vk::Result::SUCCESS
}

unsafe extern "system" fn get_surface_capabilities2(
    _: vk::PhysicalDevice,
    _: *const vk::PhysicalDeviceSurfaceInfo2KHR<'_>,
    output: *mut vk::SurfaceCapabilities2KHR<'_>,
) -> vk::Result {
    unsafe {
        (*output).surface_capabilities = surface::capabilities();
        let modes = chain::find_mut(
            (*output).p_next,
            vk::StructureType::SURFACE_PRESENT_MODE_COMPATIBILITY_EXT,
        );
        if let Some(modes) = modes {
            let modes = &mut *modes.cast::<vk::SurfacePresentModeCompatibilityEXT>();
            let _ = extensions::enumerate(
                &PRESENT_MODES,
                &mut modes.present_mode_count,
                modes.p_present_modes,
            );
        }
        let scaling = chain::find_mut(
            (*output).p_next,
            vk::StructureType::SURFACE_PRESENT_SCALING_CAPABILITIES_EXT,
        );
        if let Some(scaling) = scaling {
            let scaling = &mut *scaling.cast::<vk::SurfacePresentScalingCapabilitiesEXT>();
            let extents = surface::capabilities();
            scaling.supported_present_scaling = vk::PresentScalingFlagsEXT::empty();
            scaling.supported_present_gravity_x = vk::PresentGravityFlagsEXT::empty();
            scaling.supported_present_gravity_y = vk::PresentGravityFlagsEXT::empty();
            scaling.min_scaled_image_extent = extents.min_image_extent;
            scaling.max_scaled_image_extent = extents.max_image_extent;
        }
    }
    vk::Result::SUCCESS
}

fn formats(physical: vk::PhysicalDevice) -> Vec<vk::SurfaceFormatKHR> {
    let Some(instance) = PHYSICAL_DEVICES.get(physical) else {
        return Vec::new();
    };
    let is_importable = |format| {
        unsafe {
            shared_image_usage(
                &instance,
                physical,
                format,
                vk::ImageUsageFlags::COLOR_ATTACHMENT,
                vk::ImageCreateFlags::empty(),
            )
        }
        .is_some()
    };
    surface::formats(is_importable, instance.has_hdr10)
}

unsafe extern "system" fn get_surface_formats(
    physical: vk::PhysicalDevice,
    _: vk::SurfaceKHR,
    count: *mut u32,
    output: *mut vk::SurfaceFormatKHR,
) -> vk::Result {
    unsafe { extensions::enumerate(&formats(physical), count, output) }
}

unsafe extern "system" fn get_surface_formats2(
    physical: vk::PhysicalDevice,
    _: *const vk::PhysicalDeviceSurfaceInfo2KHR<'_>,
    count: *mut u32,
    output: *mut vk::SurfaceFormat2KHR<'_>,
) -> vk::Result {
    let formats = formats(physical);
    unsafe {
        if output.is_null() {
            *count = formats.len() as u32;
            return vk::Result::SUCCESS;
        }
        let written = formats.len().min(*count as usize);
        for (index, &format) in formats[..written].iter().enumerate() {
            (*output.add(index)).surface_format = format;
        }
        *count = written as u32;
        if written < formats.len() {
            vk::Result::INCOMPLETE
        } else {
            vk::Result::SUCCESS
        }
    }
}

unsafe extern "system" fn get_surface_present_modes(
    _: vk::PhysicalDevice,
    _: vk::SurfaceKHR,
    count: *mut u32,
    output: *mut vk::PresentModeKHR,
) -> vk::Result {
    unsafe { extensions::enumerate(&PRESENT_MODES, count, output) }
}

unsafe extern "system" fn create_device(
    physical: vk::PhysicalDevice,
    info: *const vk::DeviceCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Device,
) -> vk::Result {
    let Some(instance) = PHYSICAL_DEVICES.get(physical) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let mut info = unsafe { *info };
    let requested = unsafe {
        names(
            info.pp_enabled_extension_names,
            info.enabled_extension_count,
        )
    };
    let needed: &[_] = if requested.contains(&c"VK_KHR_swapchain") {
        &extensions::REQUIRED
    } else {
        &[]
    };
    let mut forwarded: Vec<_> = extensions::forward(&requested, &extensions::DEVICE, needed)
        .into_iter()
        .map(CStr::as_ptr)
        .collect();
    let emulation = textures::emulation(&instance, physical);
    let mut replaced = FEATURES.to_vec();
    if emulation.is_some() {
        replaced.extend(textures::FEATURES);
        if !requested.contains(&textures::EXTENSION)
            && has_extension(&instance, physical, textures::EXTENSION)
        {
            forwarded.push(textures::EXTENSION.as_ptr());
        }
    }
    info.enabled_extension_count = forwarded.len() as u32;
    info.pp_enabled_extension_names = forwarded.as_ptr();
    let application = info;
    let Some(without) = (unsafe { chain::Without::new(info.p_next, &replaced, is_writable) })
    else {
        return vk::Result::ERROR_FEATURE_NOT_PRESENT;
    };
    info.p_next = without.head();
    let _enabled = emulation
        .as_deref()
        .and_then(Option::as_ref)
        .map(|emulation| unsafe {
            textures::Enabled::new(emulation, application.p_next, &mut info)
        });
    let create = |info: &vk::DeviceCreateInfo<'_>| unsafe {
        (instance.raw.fp_v1_0().create_device)(physical, info, allocator, output)
    };
    let turbo = can_turbo(&instance, physical, &requested) && {
        let features = turbo::Features::before(info.p_next);
        forwarded.push(turbo::EXTENSION.as_ptr());
        let mut faster = info;
        faster.enabled_extension_count = forwarded.len() as u32;
        faster.pp_enabled_extension_names = forwarded.as_ptr();
        faster.p_next = ptr::from_ref(&features).cast();
        create(&faster) == vk::Result::SUCCESS
    };
    let result = if turbo {
        vk::Result::SUCCESS
    } else {
        info.pp_enabled_extension_names = forwarded.as_ptr();
        create(&info)
    };
    drop(without);
    if result == vk::Result::SUCCESS {
        let handle = unsafe { *output };
        let raw = unsafe { ash::Device::load(instance.raw.fp_v1_0(), handle) };
        if turbo {
            unsafe { start_turbo(&instance, physical, &raw, &info) };
        }
        let keeps_shaders = requested.contains(&c"VK_KHR_pipeline_binary")
            && std::env::var_os("DIRECTEC_SHADER_REPLAY").is_none();
        let pipelines = (!keeps_shaders)
            .then(|| Pipelines::new(&instance, physical, &raw))
            .flatten();
        let recording = unsafe {
            info.p_next = application.p_next;
            info.p_enabled_features = application.p_enabled_features;
            record(&instance, physical, &raw, &info)
        };
        let textures = emulation.map(|emulation| unsafe {
            let memory = (instance.raw).get_physical_device_memory_properties(physical);
            textures::Textures::new(&instance, &raw, memory, emulation)
        });
        let textures = match textures.transpose() {
            Ok(textures) => textures,
            Err(error) => {
                if let Some(pipelines) = &pipelines {
                    pipelines.keeper.finish();
                    unsafe { raw.destroy_pipeline_cache(pipelines.cache, None) };
                }
                unsafe { (raw.fp_v1_0().destroy_device)(handle, allocator) };
                return error;
            }
        };
        let drawing_queues = if requested.contains(&ash::khr::swapchain::NAME) {
            unsafe { drawing_queues(&instance, physical, &raw, &info) }
        } else {
            HashMap::new()
        };
        let driver = driver_properties(&instance, physical).driver_id;
        let identify_code = unsafe {
            let load = instance.raw.fp_v1_0().get_device_proc_addr;
            std::mem::transmute::<
                Option<Function>,
                Option<vk::PFN_vkGetShaderModuleCreateInfoIdentifierEXT>,
            >(load(
                handle,
                c"vkGetShaderModuleCreateInfoIdentifierEXT".as_ptr(),
            ))
        };
        let device = Device {
            needs_repairs: driver == vk::DriverId::QUALCOMM_PROPRIETARY,
            identify_code,
            pipelines,
            recording,
            drawing_queues,
            textures,
            buffers: ash::android::external_memory_android_hardware_buffer::Device::new(
                &instance.raw,
                &raw,
            ),
            semaphores: ash::khr::external_semaphore_fd::Device::new(&instance.raw, &raw),
            fences: ash::khr::external_fence_fd::Device::new(&instance.raw, &raw),
            raw,
            instance,
            physical,
        };
        DEVICES.insert(handle, Arc::new(device));
    }
    result
}

unsafe fn drawing_queues(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    info: &vk::DeviceCreateInfo<'_>,
) -> HashMap<u64, u32> {
    unsafe {
        let families = (instance.raw).get_physical_device_queue_family_properties(physical);
        slice(info.p_queue_create_infos, info.queue_create_info_count)
            .iter()
            .filter(|create| create.flags.is_empty())
            .filter(|create| {
                (families.get(create.queue_family_index as usize))
                    .is_some_and(|family| family.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            })
            .flat_map(|create| {
                let family = create.queue_family_index;
                (0..create.queue_count)
                    .map(move |index| (device.get_device_queue(family, index).as_raw(), family))
            })
            .collect()
    }
}

fn can_turbo(instance: &Instance, physical: vk::PhysicalDevice, requested: &[&CStr]) -> bool {
    turbo::is_wanted()
        && !requested.contains(&turbo::EXTENSION)
        && has_extension(instance, physical, turbo::EXTENSION)
}

fn has_extension(instance: &Instance, physical: vk::PhysicalDevice, name: &CStr) -> bool {
    driver_extensions(instance, physical).is_ok_and(|list| {
        list.iter()
            .any(|found| found.extension_name_as_c_str() == Ok(name))
    })
}

unsafe fn start_turbo(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    info: &vk::DeviceCreateInfo<'_>,
) {
    let started = unsafe {
        let Some(query) = instance.function::<vk::PFN_vkGetPhysicalDeviceProperties2>(&[
            c"vkGetPhysicalDeviceProperties2",
            c"vkGetPhysicalDeviceProperties2KHR",
        ]) else {
            return;
        };
        let supported = turbo::supported_queues(query, physical);
        let families = instance
            .raw
            .get_physical_device_queue_family_properties(physical);
        let function = (instance.raw.fp_v1_0().get_device_proc_addr)(
            device.handle(),
            turbo::SET_HINT.as_ptr(),
        );
        let created = slice(info.p_queue_create_infos, info.queue_create_info_count);
        turbo::start(device, function, &families, supported, created)
    };
    eprintln!("directec-vulkan: GPU Turbo on {started} queues");
}

unsafe fn record(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    info: &vk::DeviceCreateInfo<'_>,
) -> Option<Recording> {
    if !recording::is_wanted() {
        return None;
    }
    unsafe {
        let load = instance.raw.fp_v1_0().get_device_proc_addr;
        let find = |names: &[&CStr]| {
            names
                .iter()
                .find_map(|name| load(device.handle(), name.as_ptr()))
        };
        let identifies = chain::find(
            info.p_next,
            vk::StructureType::PHYSICAL_DEVICE_SHADER_MODULE_IDENTIFIER_FEATURES_EXT,
        )
        .is_some_and(|features| {
            let features: *const vk::PhysicalDeviceShaderModuleIdentifierFeaturesEXT<'_> =
                features.cast();
            (*features).shader_module_identifier == vk::TRUE
        });
        let identify = |name: &CStr| identifies.then(|| find(&[name])).flatten();
        let functions = Functions {
            create_render_pass2: std::mem::transmute::<
                Option<Function>,
                Option<vk::PFN_vkCreateRenderPass2>,
            >(find(&[
                c"vkCreateRenderPass2",
                c"vkCreateRenderPass2KHR",
            ])),
            create_conversion: std::mem::transmute::<
                Option<Function>,
                Option<vk::PFN_vkCreateSamplerYcbcrConversion>,
            >(find(&[
                c"vkCreateSamplerYcbcrConversion",
                c"vkCreateSamplerYcbcrConversionKHR",
            ])),
            create_ray_tracing: std::mem::transmute::<
                Option<Function>,
                Option<vk::PFN_vkCreateRayTracingPipelinesKHR>,
            >(find(&[c"vkCreateRayTracingPipelinesKHR"])),
            identify_module: std::mem::transmute::<
                Option<Function>,
                Option<vk::PFN_vkGetShaderModuleIdentifierEXT>,
            >(identify(c"vkGetShaderModuleIdentifierEXT")),
            identify_code: identify(c"vkGetShaderModuleCreateInfoIdentifierEXT")
                .map(|_| identify_code as vk::PFN_vkGetShaderModuleCreateInfoIdentifierEXT),
        };
        let graphics = Graphics {
            properties: &instance.raw.get_physical_device_properties(physical),
            driver: &driver_properties(instance, physical),
            process: &std::fs::read_to_string("/proc/self/comm").unwrap_or_default(),
        };
        Recording::new(instance.program.as_ref(), &graphics, info, functions)
    }
}

unsafe extern "system" fn destroy_device(
    handle: vk::Device,
    allocator: *const vk::AllocationCallbacks<'_>,
) {
    let Some(device) = DEVICES.get(handle) else {
        return;
    };
    DEVICES.retain(|key, _| key != handle.as_raw());
    if let Some(pipelines) = &device.pipelines {
        pipelines.keeper.finish();
        unsafe { device.raw.destroy_pipeline_cache(pipelines.cache, None) };
    }
    if let Some(textures) = &device.textures {
        unsafe { textures.destroy(handle) };
    }
    unsafe { (device.raw.fp_v1_0().destroy_device)(handle, allocator) }
}

unsafe extern "system" fn create_graphics_pipelines(
    handle: vk::Device,
    cache: vk::PipelineCache,
    count: u32,
    infos: *const vk::GraphicsPipelineCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Pipeline,
) -> vk::Result {
    let Some(device) = DEVICES.get(handle) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let create = device.raw.fp_v1_0().create_graphics_pipelines;
    let repaired = (device.needs_repairs)
        .then(|| unsafe { Stages::repair(graphics_stages(infos, count), is_writable) });
    let result = device.compile(cache, |cache| unsafe {
        create(handle, cache, count, infos, allocator, output)
    });
    drop(repaired);
    unsafe { device.keep_pipelines(PipelineKind::Graphics, infos, count, output, result) };
    result
}

unsafe extern "system" fn create_compute_pipelines(
    handle: vk::Device,
    cache: vk::PipelineCache,
    count: u32,
    infos: *const vk::ComputePipelineCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Pipeline,
) -> vk::Result {
    let Some(device) = DEVICES.get(handle) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let create = device.raw.fp_v1_0().create_compute_pipelines;
    let repaired = device.needs_repairs.then(|| unsafe {
        let stages = slice(infos, count).iter().map(|info| &info.stage);
        Stages::repair(stages, is_writable)
    });
    let result = device.compile(cache, |cache| unsafe {
        create(handle, cache, count, infos, allocator, output)
    });
    drop(repaired);
    unsafe { device.keep_pipelines(PipelineKind::Compute, infos, count, output, result) };
    result
}

unsafe extern "system" fn create_ray_tracing_pipelines(
    handle: vk::Device,
    deferred: vk::DeferredOperationKHR,
    cache: vk::PipelineCache,
    count: u32,
    infos: *const vk::RayTracingPipelineCreateInfoKHR<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Pipeline,
) -> vk::Result {
    let found = DEVICES.get(handle);
    let Some((device, create)) = found.and_then(|device| {
        let create = device.recording.as_ref()?.functions.create_ray_tracing?;
        Some((device, create))
    }) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let result = device.compile(cache, |cache| unsafe {
        create(handle, deferred, cache, count, infos, allocator, output)
    });
    unsafe { device.keep_pipelines(PipelineKind::RayTracing, infos, count, output, result) };
    result
}

macro_rules! recorded {
    ($name:ident($info:ty) -> $handle:ty, $object:expr, $create:expr) => {
        unsafe extern "system" fn $name(
            handle: vk::Device,
            info: *const $info,
            allocator: *const vk::AllocationCallbacks<'_>,
            output: *mut $handle,
        ) -> vk::Result {
            let device = DEVICES.get(handle);
            let create = device.as_deref().and_then($create);
            let (Some(device), Some(create)) = (device, create) else {
                return vk::Result::ERROR_INITIALIZATION_FAILED;
            };
            let result = unsafe { create(handle, info, allocator, output) };
            if let (vk::Result::SUCCESS, Some(recording)) = (result, &device.recording) {
                unsafe { recording.keep($object, *output, info) };
            }
            result
        }
    };
}

recorded!(
    create_sampler(vk::SamplerCreateInfo<'_>) -> vk::Sampler,
    Object::Sampler,
    |device| Some(device.raw.fp_v1_0().create_sampler)
);
recorded!(
    create_set_layout(vk::DescriptorSetLayoutCreateInfo<'_>) -> vk::DescriptorSetLayout,
    Object::SetLayout,
    |device| Some(device.raw.fp_v1_0().create_descriptor_set_layout)
);
recorded!(
    create_pipeline_layout(vk::PipelineLayoutCreateInfo<'_>) -> vk::PipelineLayout,
    Object::PipelineLayout,
    |device| Some(device.raw.fp_v1_0().create_pipeline_layout)
);
recorded!(
    create_render_pass(vk::RenderPassCreateInfo<'_>) -> vk::RenderPass,
    Object::RenderPass,
    |device| Some(device.raw.fp_v1_0().create_render_pass)
);
recorded!(
    create_render_pass2(vk::RenderPassCreateInfo2<'_>) -> vk::RenderPass,
    Object::RenderPass2,
    |device| device.recording.as_ref()?.functions.create_render_pass2
);
recorded!(
    create_conversion(vk::SamplerYcbcrConversionCreateInfo<'_>) -> vk::SamplerYcbcrConversion,
    Object::YcbcrConversion,
    |device| device.recording.as_ref()?.functions.create_conversion
);

unsafe extern "system" fn create_shader_module(
    handle: vk::Device,
    info: *const vk::ShaderModuleCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::ShaderModule,
) -> vk::Result {
    let Some(device) = DEVICES.get(handle) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let create = device.raw.fp_v1_0().create_shader_module;
    let result = unsafe {
        if device.needs_repairs {
            repairs::with_module(&*info, |info| create(handle, info, allocator, output))
        } else {
            create(handle, info, allocator, output)
        }
    };
    if let (vk::Result::SUCCESS, Some(recording)) = (result, &device.recording) {
        unsafe { recording.keep_module(handle, *output, &*info) };
    }
    result
}

unsafe extern "system" fn identify_code(
    handle: vk::Device,
    info: *const vk::ShaderModuleCreateInfo<'_>,
    output: *mut vk::ShaderModuleIdentifierEXT<'_>,
) {
    let Some(device) = DEVICES.get(handle) else {
        return;
    };
    let Some(identify) = device.identify_code else {
        return;
    };
    unsafe {
        if device.needs_repairs {
            repairs::with_module(&*info, |info| identify(handle, info, output));
        } else {
            identify(handle, info, output);
        }
    }
}

unsafe fn swapchain<'a>(handle: vk::SwapchainKHR) -> Option<&'a Swapchain> {
    unsafe { (handle.as_raw() as *const Swapchain).as_ref() }
}

unsafe extern "system" fn create_swapchain(
    device: vk::Device,
    info: *const vk::SwapchainCreateInfoKHR<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::SwapchainKHR,
) -> vk::Result {
    let (info, surface, old) = unsafe {
        let info = &*info;
        (info, surface(info.surface), swapchain(info.old_swapchain))
    };
    let (Some(device), Some(surface)) = (DEVICES.get(device), surface) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    if let Some(old) = old {
        old.retire();
    }
    let link = match surface.link() {
        Ok(link) => link,
        Err(error) => {
            eprintln!("directec-vulkan: {error}");
            return vk::Result::ERROR_SURFACE_LOST_KHR;
        }
    };
    match unsafe { Swapchain::new(device, link, info) } {
        Ok(swapchain) => {
            let handle = Box::into_raw(Box::new(swapchain)) as u64;
            unsafe { *output = vk::SwapchainKHR::from_raw(handle) };
            vk::Result::SUCCESS
        }
        Err(error) => error,
    }
}

unsafe extern "system" fn destroy_swapchain(
    _: vk::Device,
    handle: vk::SwapchainKHR,
    _: *const vk::AllocationCallbacks<'_>,
) {
    if handle != vk::SwapchainKHR::null() {
        drop(unsafe { Box::from_raw(handle.as_raw() as *mut Swapchain) });
    }
}

unsafe extern "system" fn get_swapchain_images(
    _: vk::Device,
    handle: vk::SwapchainKHR,
    count: *mut u32,
    output: *mut vk::Image,
) -> vk::Result {
    unsafe {
        match swapchain(handle) {
            Some(swapchain) => extensions::enumerate(&swapchain.images(), count, output),
            None => vk::Result::ERROR_OUT_OF_DATE_KHR,
        }
    }
}

unsafe extern "system" fn acquire_next_image(
    _: vk::Device,
    handle: vk::SwapchainKHR,
    timeout: u64,
    semaphore: vk::Semaphore,
    fence: vk::Fence,
    output: *mut u32,
) -> vk::Result {
    let Some(swapchain) = (unsafe { swapchain(handle) }) else {
        return vk::Result::ERROR_OUT_OF_DATE_KHR;
    };
    match swapchain.acquire(timeout, semaphore, fence) {
        Ok(index) => {
            unsafe { *output = index };
            vk::Result::SUCCESS
        }
        Err(result) => result,
    }
}

unsafe extern "system" fn acquire_next_image2(
    device: vk::Device,
    info: *const vk::AcquireNextImageInfoKHR<'_>,
    output: *mut u32,
) -> vk::Result {
    unsafe {
        let info = &*info;
        acquire_next_image(
            device,
            info.swapchain,
            info.timeout,
            info.semaphore,
            info.fence,
            output,
        )
    }
}

unsafe extern "system" fn queue_present(
    queue: vk::Queue,
    info: *const vk::PresentInfoKHR<'_>,
) -> vk::Result {
    let (info, swapchains, indices, mut waits, fences, ids, modes) = unsafe {
        let info = &*info;
        let count = info.swapchain_count;
        let find = |kind| chain::find(info.p_next, kind);
        let fences = find(vk::StructureType::SWAPCHAIN_PRESENT_FENCE_INFO_EXT)
            .map(|found| (*found.cast::<vk::SwapchainPresentFenceInfoEXT>()).p_fences);
        let ids = find(vk::StructureType::PRESENT_ID_KHR)
            .map(|found| (*found.cast::<vk::PresentIdKHR>()).p_present_ids);
        let modes = find(vk::StructureType::SWAPCHAIN_PRESENT_MODE_INFO_EXT)
            .map(|found| (*found.cast::<vk::SwapchainPresentModeInfoEXT>()).p_present_modes);
        (
            info,
            slice(info.p_swapchains, count),
            slice(info.p_image_indices, count),
            slice(info.p_wait_semaphores, info.wait_semaphore_count),
            slice(fences.unwrap_or(ptr::null()), count),
            slice(ids.unwrap_or(ptr::null()), count),
            slice(modes.unwrap_or(ptr::null()), count),
        )
    };
    let mut worst = vk::Result::SUCCESS;
    for (position, (&handle, &index)) in swapchains.iter().zip(indices).enumerate() {
        let result = match unsafe { swapchain(handle) } {
            Some(swapchain) => {
                if let Some(&mode) = modes.get(position) {
                    swapchain.set_mode(mode);
                }
                let result = calls::measure(calls::Work::Present, || unsafe {
                    swapchain.present(
                        queue,
                        index,
                        std::mem::take(&mut waits),
                        fences.get(position).copied().unwrap_or_default(),
                        ids.get(position).copied().unwrap_or_default(),
                    )
                });
                result.err().unwrap_or(vk::Result::SUCCESS)
            }
            None => vk::Result::ERROR_OUT_OF_DATE_KHR,
        };
        if !info.p_results.is_null() {
            unsafe { *info.p_results.add(position) = result };
        }
        if result != vk::Result::SUCCESS {
            worst = result;
        }
    }
    worst
}

unsafe extern "system" fn release_swapchain_images(
    _: vk::Device,
    info: *const vk::ReleaseSwapchainImagesInfoEXT<'_>,
) -> vk::Result {
    unsafe {
        let info = &*info;
        if let Some(swapchain) = swapchain(info.swapchain) {
            for &index in slice(info.p_image_indices, info.image_index_count) {
                swapchain.give_up(index);
            }
        }
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn wait_for_present(
    _: vk::Device,
    handle: vk::SwapchainKHR,
    present_id: u64,
    timeout: u64,
) -> vk::Result {
    unsafe { swapchain(handle) }.map_or(vk::Result::ERROR_OUT_OF_DATE_KHR, |swapchain| {
        swapchain.wait_for_present(present_id, timeout)
    })
}

unsafe extern "system" fn get_group_present_capabilities(
    _: vk::Device,
    output: *mut vk::DeviceGroupPresentCapabilitiesKHR<'_>,
) -> vk::Result {
    unsafe {
        (*output).present_mask = [0; vk::MAX_DEVICE_GROUP_SIZE];
        (*output).present_mask[0] = 1;
        (*output).modes = vk::DeviceGroupPresentModeFlagsKHR::LOCAL;
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn get_group_surface_present_modes(
    _: vk::Device,
    _: vk::SurfaceKHR,
    output: *mut vk::DeviceGroupPresentModeFlagsKHR,
) -> vk::Result {
    unsafe { *output = vk::DeviceGroupPresentModeFlagsKHR::LOCAL };
    vk::Result::SUCCESS
}

enum Interception {
    Ours(Function),
    Wrapped(Function),
}

macro_rules! erase {
    ($function:expr, $type:ty) => {{
        let function: $type = $function;
        unsafe { std::mem::transmute::<$type, Function>(function) }
    }};
}
pub(crate) use erase;

fn intercept_device(name: &[u8]) -> Option<Interception> {
    use Interception::{Ours, Wrapped};
    Some(match name {
        b"vkGetDeviceProcAddr" => Ours(erase!(vkGetDeviceProcAddr, vk::PFN_vkGetDeviceProcAddr)),
        b"vkDestroyDevice" => Wrapped(erase!(destroy_device, vk::PFN_vkDestroyDevice)),
        b"vkCreateGraphicsPipelines" => Wrapped(erase!(
            create_graphics_pipelines,
            vk::PFN_vkCreateGraphicsPipelines
        )),
        b"vkCreateComputePipelines" => Wrapped(erase!(
            create_compute_pipelines,
            vk::PFN_vkCreateComputePipelines
        )),
        b"vkCreateShaderModule" => {
            Wrapped(erase!(create_shader_module, vk::PFN_vkCreateShaderModule))
        }
        b"vkGetShaderModuleCreateInfoIdentifierEXT" => Wrapped(erase!(
            identify_code,
            vk::PFN_vkGetShaderModuleCreateInfoIdentifierEXT
        )),
        b"vkCreateSwapchainKHR" => Ours(erase!(create_swapchain, vk::PFN_vkCreateSwapchainKHR)),
        b"vkDestroySwapchainKHR" => Ours(erase!(destroy_swapchain, vk::PFN_vkDestroySwapchainKHR)),
        b"vkGetSwapchainImagesKHR" => Ours(erase!(
            get_swapchain_images,
            vk::PFN_vkGetSwapchainImagesKHR
        )),
        b"vkAcquireNextImageKHR" => Ours(erase!(acquire_next_image, vk::PFN_vkAcquireNextImageKHR)),
        b"vkAcquireNextImage2KHR" => {
            Ours(erase!(acquire_next_image2, vk::PFN_vkAcquireNextImage2KHR))
        }
        b"vkQueuePresentKHR" => Ours(erase!(queue_present, vk::PFN_vkQueuePresentKHR)),
        b"vkReleaseSwapchainImagesEXT" | b"vkReleaseSwapchainImagesKHR" => Ours(erase!(
            release_swapchain_images,
            vk::PFN_vkReleaseSwapchainImagesEXT
        )),
        b"vkWaitForPresentKHR" => Ours(erase!(wait_for_present, vk::PFN_vkWaitForPresentKHR)),
        b"vkGetDeviceGroupPresentCapabilitiesKHR" => Ours(erase!(
            get_group_present_capabilities,
            vk::PFN_vkGetDeviceGroupPresentCapabilitiesKHR
        )),
        b"vkGetDeviceGroupSurfacePresentModesKHR" => Ours(erase!(
            get_group_surface_present_modes,
            vk::PFN_vkGetDeviceGroupSurfacePresentModesKHR
        )),
        _ => return intercept_recorded(name),
    })
}

fn intercept_recorded(name: &[u8]) -> Option<Interception> {
    if !recording::is_wanted() {
        return None;
    }
    Some(Interception::Wrapped(match name {
        b"vkCreateSampler" => erase!(create_sampler, vk::PFN_vkCreateSampler),
        b"vkCreateDescriptorSetLayout" => {
            erase!(create_set_layout, vk::PFN_vkCreateDescriptorSetLayout)
        }
        b"vkCreatePipelineLayout" => erase!(create_pipeline_layout, vk::PFN_vkCreatePipelineLayout),
        b"vkCreateRenderPass" => erase!(create_render_pass, vk::PFN_vkCreateRenderPass),
        b"vkCreateRenderPass2" | b"vkCreateRenderPass2KHR" => {
            erase!(create_render_pass2, vk::PFN_vkCreateRenderPass2)
        }
        b"vkCreateSamplerYcbcrConversion" | b"vkCreateSamplerYcbcrConversionKHR" => {
            erase!(create_conversion, vk::PFN_vkCreateSamplerYcbcrConversion)
        }
        b"vkCreateRayTracingPipelinesKHR" => erase!(
            create_ray_tracing_pipelines,
            vk::PFN_vkCreateRayTracingPipelinesKHR
        ),
        _ => return None,
    }))
}

fn intercept_instance(name: &[u8]) -> Option<Interception> {
    use Interception::{Ours, Wrapped};
    Some(match name {
        b"vkDestroyInstance" => Wrapped(erase!(destroy_instance, vk::PFN_vkDestroyInstance)),
        b"vkEnumeratePhysicalDevices" => Wrapped(erase!(
            enumerate_physical_devices,
            vk::PFN_vkEnumeratePhysicalDevices
        )),
        b"vkEnumeratePhysicalDeviceGroups" | b"vkEnumeratePhysicalDeviceGroupsKHR" => {
            Wrapped(erase!(
                enumerate_physical_device_groups,
                vk::PFN_vkEnumeratePhysicalDeviceGroups
            ))
        }
        b"vkEnumerateDeviceExtensionProperties" => Wrapped(erase!(
            enumerate_device_extensions,
            vk::PFN_vkEnumerateDeviceExtensionProperties
        )),
        b"vkGetPhysicalDeviceFeatures2" | b"vkGetPhysicalDeviceFeatures2KHR" => {
            Wrapped(erase!(get_features2, vk::PFN_vkGetPhysicalDeviceFeatures2))
        }
        b"vkGetPhysicalDeviceProperties2" | b"vkGetPhysicalDeviceProperties2KHR" => Wrapped(
            erase!(get_properties2, vk::PFN_vkGetPhysicalDeviceProperties2),
        ),
        b"vkGetPhysicalDeviceMemoryProperties" => Wrapped(erase!(
            get_memory_properties,
            vk::PFN_vkGetPhysicalDeviceMemoryProperties
        )),
        b"vkGetPhysicalDeviceMemoryProperties2" | b"vkGetPhysicalDeviceMemoryProperties2KHR" => {
            Wrapped(erase!(
                get_memory_properties2,
                vk::PFN_vkGetPhysicalDeviceMemoryProperties2
            ))
        }
        b"vkCreateDevice" => Wrapped(erase!(create_device, vk::PFN_vkCreateDevice)),
        b"vkCreateWaylandSurfaceKHR" => Ours(erase!(
            create_wayland_surface,
            vk::PFN_vkCreateWaylandSurfaceKHR
        )),
        b"vkCreateHeadlessSurfaceEXT" => Ours(erase!(
            create_headless_surface,
            vk::PFN_vkCreateHeadlessSurfaceEXT
        )),
        b"vkDestroySurfaceKHR" => Ours(erase!(destroy_surface, vk::PFN_vkDestroySurfaceKHR)),
        b"vkGetPhysicalDeviceSurfaceSupportKHR" => Ours(erase!(
            get_surface_support,
            vk::PFN_vkGetPhysicalDeviceSurfaceSupportKHR
        )),
        b"vkGetPhysicalDeviceWaylandPresentationSupportKHR" => Ours(erase!(
            get_wayland_support,
            vk::PFN_vkGetPhysicalDeviceWaylandPresentationSupportKHR
        )),
        b"vkGetPhysicalDeviceSurfaceCapabilitiesKHR" => Ours(erase!(
            get_surface_capabilities,
            vk::PFN_vkGetPhysicalDeviceSurfaceCapabilitiesKHR
        )),
        b"vkGetPhysicalDeviceSurfaceCapabilities2KHR" => Ours(erase!(
            get_surface_capabilities2,
            vk::PFN_vkGetPhysicalDeviceSurfaceCapabilities2KHR
        )),
        b"vkGetPhysicalDeviceSurfaceFormatsKHR" => Ours(erase!(
            get_surface_formats,
            vk::PFN_vkGetPhysicalDeviceSurfaceFormatsKHR
        )),
        b"vkGetPhysicalDeviceSurfaceFormats2KHR" => Ours(erase!(
            get_surface_formats2,
            vk::PFN_vkGetPhysicalDeviceSurfaceFormats2KHR
        )),
        b"vkGetPhysicalDeviceSurfacePresentModesKHR" => Ours(erase!(
            get_surface_present_modes,
            vk::PFN_vkGetPhysicalDeviceSurfacePresentModesKHR
        )),
        _ => {
            return textures::intercept_instance(name)
                .map(Wrapped)
                .or_else(|| intercept_device(name))
        }
    })
}

fn choose(ours: Option<Interception>, driver: Option<Function>) -> Option<Function> {
    match ours {
        Some(Interception::Ours(function)) => Some(function),
        Some(Interception::Wrapped(function)) => driver.map(|_| function),
        None => driver,
    }
}

#[no_mangle]
pub unsafe extern "system" fn vkGetInstanceProcAddr(
    instance: vk::Instance,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let bytes = unsafe { CStr::from_ptr(name) }.to_bytes();
    match bytes {
        b"vkGetInstanceProcAddr" => {
            return Some(erase!(vkGetInstanceProcAddr, vk::PFN_vkGetInstanceProcAddr))
        }
        b"vkCreateInstance" => return Some(erase!(create_instance, vk::PFN_vkCreateInstance)),
        b"vkEnumerateInstanceVersion" => {
            return Some(erase!(
                enumerate_instance_version,
                vk::PFN_vkEnumerateInstanceVersion
            ))
        }
        b"vkEnumerateInstanceLayerProperties" => {
            return Some(erase!(
                enumerate_instance_layers,
                vk::PFN_vkEnumerateInstanceLayerProperties
            ))
        }
        b"vkEnumerateInstanceExtensionProperties" => {
            return Some(erase!(
                enumerate_instance_extensions,
                vk::PFN_vkEnumerateInstanceExtensionProperties
            ))
        }
        _ => {}
    }
    let data = INSTANCES.get(instance)?;
    let driver = unsafe { (data.driver.get_instance_proc_addr)(instance, name) };
    let decoded = textures::intercept_device(bytes).filter(|_| textures::is_wanted(&data));
    let ours = decoded.map(Interception::Wrapped);
    choose(ours.or_else(|| intercept_instance(bytes)), driver)
}

#[no_mangle]
pub unsafe extern "system" fn vkGetDeviceProcAddr(
    device: vk::Device,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let data = DEVICES.get(device)?;
    let (bytes, driver) = unsafe {
        (
            CStr::from_ptr(name).to_bytes(),
            (data.instance.raw.fp_v1_0().get_device_proc_addr)(device, name),
        )
    };
    let decoded = textures::intercept_device(bytes).filter(|_| data.textures.is_some());
    let ours = decoded.map(Interception::Wrapped);
    let chosen = choose(ours.or_else(|| intercept_device(bytes)), driver);
    calls::follow(bytes, chosen)
}

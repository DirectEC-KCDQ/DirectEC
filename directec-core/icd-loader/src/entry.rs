// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The Vulkan functions given to applications instead of the driver's.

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
use std::path::Path;
use std::ptr;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};
use std::time::Instant;

pub type Function = unsafe extern "system" fn();

pub struct Instance {
    pub raw: ash::Instance,
    driver: &'static Driver,
    program: Option<Program>,
    /// The player wants HDR10, and the program knows that there are several colour spaces.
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
    /// Families of the queues that draw, by queue. Only known if images are finished.
    drawing_queues: HashMap<u64, u32>,
    /// Only if the driver lacks formats of the games.
    pub textures: Option<textures::Textures>,
    /// The driver refuses shaders that it should accept, see `repairs.rs`.
    needs_repairs: bool,
    /// Names a shader without creating it, if the driver can.
    identify_code: Option<vk::PFN_vkGetShaderModuleCreateInfoIdentifierEXT>,
}

/// Compiled shaders, kept for a driver that does not do it.
struct Pipelines {
    cache: vk::PipelineCache,
    keeper: Keeper,
}

/// Drivers that keep their compiled shaders themselves.
const KEEPS_SHADERS: [vk::DriverId; 3] = [
    vk::DriverId::MESA_TURNIP,
    vk::DriverId::MESA_PANVK,
    vk::DriverId::MESA_RADV,
];

/// Finds our data from the handles of the driver.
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

/// Features implemented here, which the driver must not hear of.
const FEATURES: [vk::StructureType; 3] = [
    vk::StructureType::PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_EXT,
    vk::StructureType::PHYSICAL_DEVICE_PRESENT_ID_FEATURES_KHR,
    vk::StructureType::PHYSICAL_DEVICE_PRESENT_WAIT_FEATURES_KHR,
];

impl Instance {
    /// Looks a function up in the driver, under any of its names.
    ///
    /// # Safety
    /// `T` must be the type of the function.
    pub unsafe fn function<T: Copy>(&self, names: &[&CStr]) -> Option<T> {
        const { assert!(size_of::<T>() == size_of::<Function>()) };
        names.iter().find_map(|name| {
            // SAFETY: the instance is alive, and the type right according to the
            // caller.
            unsafe {
                (self.driver.get_instance_proc_addr)(self.raw.handle(), name.as_ptr())
                    .map(|function| std::mem::transmute_copy::<Function, T>(&function))
            }
        })
    }
}

impl Pipelines {
    /// `None` if the driver does this, or if there is nowhere to do it.
    fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &ash::Device,
    ) -> Option<Self> {
        let directory = std::env::var_os("DIRECTEC_PIPELINE_CACHE")?;
        if directory.is_empty()
            || KEEPS_SHADERS.contains(&driver_properties(instance, physical).driver_id)
        {
            return None;
        }
        // SAFETY: the physical device belongs to the instance.
        let properties = unsafe { instance.raw.get_physical_device_properties(physical) };
        // Wine names its processes after the program they run.
        let program = std::fs::read_to_string("/proc/self/comm").unwrap_or_default();
        let mut store = Store::new(Path::new(&directory), &program, &properties)
            .inspect_err(|error| eprintln!("directec-vulkan: shaders not kept: {error}"))
            .ok()?;
        let create = |content: &[u8]| {
            let info = vk::PipelineCacheCreateInfo::default().initial_data(content);
            // SAFETY: the device is alive, and the driver checks the content.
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
            // SAFETY: `destroy_device` ends the thread before the cache.
            move || unsafe { device.get_pipeline_cache_data(cache) }.ok()
        };
        match Keeper::new(store, QUIET, prepare, content) {
            Ok(keeper) => Some(Self { cache, keeper }),
            Err(_) => {
                // SAFETY: just created, and not used.
                unsafe { device.destroy_pipeline_cache(cache, None) };
                None
            }
        }
    }
}

/// Empty if the driver does not tell.
fn driver_properties(
    instance: &Instance,
    physical: vk::PhysicalDevice,
) -> vk::PhysicalDeviceDriverProperties<'static> {
    let mut driver = vk::PhysicalDeviceDriverProperties::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut driver);
    // SAFETY: the type is that of both names, and the structures are valid.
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
    /// Compiles with the cache of the application, or with ours if it has none.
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

    /// Keeps the recipes of the pipelines that were created.
    ///
    /// # Safety
    /// The arguments must be those of the function that returned `result`.
    unsafe fn keep_pipelines<T>(
        &self,
        kind: PipelineKind,
        infos: *const T,
        count: u32,
        output: *const vk::Pipeline,
        result: vk::Result,
    ) {
        if let (vk::Result::SUCCESS, Some(recording)) = (result, &self.recording) {
            // SAFETY: according to the caller.
            unsafe {
                let pipelines = slice(output, count);
                recording.keep_pipelines(kind, self.raw.handle(), infos, pipelines);
            }
        }
    }

    /// The family of a queue, if it draws.
    pub fn drawing_family(&self, queue: vk::Queue) -> Option<u32> {
        self.drawing_queues.get(&queue.as_raw()).copied()
    }

    pub fn memory_properties(&self) -> vk::PhysicalDeviceMemoryProperties {
        // SAFETY: the physical device belongs to the instance.
        unsafe { (self.instance.raw).get_physical_device_memory_properties(self.physical) }
    }

    /// Whether the driver shares images of this kind.
    pub fn can_share(&self, create: &vk::ImageCreateInfo<'_>) -> bool {
        let (format, usage) = (create.format, create.usage);
        // SAFETY: the physical device belongs to the instance.
        unsafe { shared_image_usage(&self.instance, self.physical, format, usage, create.flags) }
            .is_some()
    }

    /// Flags the driver wants on the buffers behind such an image.
    pub fn buffer_usage(&self, create: &vk::ImageCreateInfo<'_>) -> u64 {
        // SAFETY: the physical device belongs to the instance.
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

/// `None` if the driver cannot share images of this kind.
///
/// # Safety
/// `physical` must belong to `instance`.
unsafe fn shared_image_usage(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    format: vk::Format,
    usage: vk::ImageUsageFlags,
    flags: vk::ImageCreateFlags,
) -> Option<u64> {
    // SAFETY: the type is that of both names.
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
    // SAFETY: the structures are valid for the call.
    let result = unsafe { query(physical, &info, &mut properties) };
    (result == vk::Result::SUCCESS).then_some(buffer.android_hardware_buffer_usage)
}

/// # Safety
/// `names` must point to `count` strings, valid as long as the result.
unsafe fn names<'a>(names: *const *const c_char, count: u32) -> Vec<&'a CStr> {
    if names.is_null() {
        return Vec::new();
    }
    // SAFETY: valid according to the caller.
    unsafe { std::slice::from_raw_parts(names, count as usize) }
        .iter()
        // SAFETY: as above.
        .map(|&name| unsafe { CStr::from_ptr(name) })
        .collect()
}

/// # Safety
/// `items` must be null or point to `count` items, valid as long as the result.
pub unsafe fn slice<'a, T>(items: *const T, count: u32) -> &'a [T] {
    if items.is_null() {
        return &[];
    }
    // SAFETY: valid according to the caller.
    unsafe { std::slice::from_raw_parts(items, count as usize) }
}

/// Lets the kernel write eight bytes over themselves: it reports an error where
/// the processor would crash.
pub fn is_writable(address: *const c_void) -> bool {
    let Ok((output, input)) = rustix::pipe::pipe() else {
        return false;
    };
    // SAFETY: the kernel checks the address, and the content does not change.
    unsafe {
        use std::os::fd::AsRawFd;
        libc::write(input.as_raw_fd(), address, 8) == 8
            && libc::read(output.as_raw_fd(), address.cast_mut(), 8) == 8
    }
}

/// Reads all the items of a `vkEnumerate*` function.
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

// Instances

unsafe extern "system" fn enumerate_instance_version(version: *mut u32) -> vk::Result {
    let function = driver::current().and_then(|driver| {
        // SAFETY: this function may be queried without an instance.
        unsafe {
            (driver.get_instance_proc_addr)(
                vk::Instance::null(),
                c"vkEnumerateInstanceVersion".as_ptr(),
            )
        }
    });
    match function {
        // SAFETY: the name designates a function of this type, called with the
        // arguments of the application.
        Some(function) => unsafe {
            std::mem::transmute::<Function, vk::PFN_vkEnumerateInstanceVersion>(function)(version)
        },
        None => {
            // SAFETY: valid according to the application.
            unsafe { *version = vk::API_VERSION_1_0 };
            vk::Result::SUCCESS
        }
    }
}

unsafe extern "system" fn enumerate_instance_layers(
    count: *mut u32,
    output: *mut vk::LayerProperties,
) -> vk::Result {
    // SAFETY: valid according to the application.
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
    let list = read_all(|count, items| {
        // SAFETY: called as specified.
        unsafe { (driver.enumerate_instance_extension_properties)(ptr::null(), count, items) }
    });
    match list {
        Ok(list) => {
            let list = extensions::advertise(&list, &extensions::INSTANCE);
            // SAFETY: valid according to the application.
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
    // SAFETY: valid according to the application.
    let mut info = unsafe { *info };
    // SAFETY: as above.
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
    // SAFETY: the structure is valid for the call.
    let result = unsafe { (driver.create_instance)(&info, allocator, output) };
    if result == vk::Result::SUCCESS {
        // SAFETY: the driver wrote the handle, and gives functions of the types
        // expected for their names.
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
        // SAFETY: valid according to the application.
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
    // SAFETY: valid according to the application.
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
    // SAFETY: valid according to the application.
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
    // SAFETY: the type is that of both names; the arguments are valid according to
    // the application.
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

// Physical devices

fn driver_extensions(
    instance: &Instance,
    physical: vk::PhysicalDevice,
) -> Result<Vec<vk::ExtensionProperties>, vk::Result> {
    let function = instance.raw.fp_v1_0().enumerate_device_extension_properties;
    read_all(|count, items| {
        // SAFETY: the physical device belongs to the instance; called as specified.
        unsafe { function(physical, ptr::null(), count, items) }
    })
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
            // SAFETY: valid according to the application.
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
    // SAFETY: the type is that of both names; the chain is valid and writable
    // according to the application.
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
            // Each of these structures holds a single flag.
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
    // SAFETY: the type is that of both names; the chain is valid and writable
    // according to the application.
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

/// Applies the choices of the player to what the driver announces.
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
        // SAFETY: valid according to the application.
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
    // SAFETY: the type is that of both names; the chain is valid and writable
    // according to the application.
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

// Surfaces

/// # Safety
/// `handle` must be null or a live surface created here.
unsafe fn surface<'a>(handle: vk::SurfaceKHR) -> Option<&'a Surface> {
    // SAFETY: valid according to the caller.
    unsafe { (handle.as_raw() as *const Surface).as_ref() }
}

unsafe extern "system" fn create_wayland_surface(
    _: vk::Instance,
    info: *const vk::WaylandSurfaceCreateInfoKHR<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::SurfaceKHR,
) -> vk::Result {
    // SAFETY: valid according to the application.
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
    // SAFETY: valid according to the application.
    unsafe { *output = vk::SurfaceKHR::from_raw(surface as u64) };
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_surface(
    _: vk::Instance,
    handle: vk::SurfaceKHR,
    _: *const vk::AllocationCallbacks<'_>,
) {
    if handle != vk::SurfaceKHR::null() {
        // SAFETY: created by one of the functions above, destroyed once.
        drop(unsafe { Box::from_raw(handle.as_raw() as *mut Surface) });
    }
}

unsafe extern "system" fn get_surface_support(
    physical: vk::PhysicalDevice,
    family: u32,
    _: vk::SurfaceKHR,
    output: *mut vk::Bool32,
) -> vk::Result {
    // SAFETY: valid according to the application.
    unsafe { *output = get_wayland_support(physical, family, ptr::null_mut()) };
    vk::Result::SUCCESS
}

/// Presenting only takes a submission, which every queue accepts.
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
    // SAFETY: valid according to the application.
    unsafe { *output = surface::capabilities() };
    vk::Result::SUCCESS
}

unsafe extern "system" fn get_surface_capabilities2(
    _: vk::PhysicalDevice,
    _: *const vk::PhysicalDeviceSurfaceInfo2KHR<'_>,
    output: *mut vk::SurfaceCapabilities2KHR<'_>,
) -> vk::Result {
    // SAFETY: the chain is valid and writable according to the application.
    unsafe {
        (*output).surface_capabilities = surface::capabilities();
        let modes = chain::find_mut(
            (*output).p_next,
            vk::StructureType::SURFACE_PRESENT_MODE_COMPATIBILITY_EXT,
        );
        if let Some(modes) = modes {
            // They only differ by the pacing: a swapchain may use any of them.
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
        // SAFETY: the physical device belongs to this instance.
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
    // SAFETY: valid according to the application.
    unsafe { extensions::enumerate(&formats(physical), count, output) }
}

unsafe extern "system" fn get_surface_formats2(
    physical: vk::PhysicalDevice,
    _: *const vk::PhysicalDeviceSurfaceInfo2KHR<'_>,
    count: *mut u32,
    output: *mut vk::SurfaceFormat2KHR<'_>,
) -> vk::Result {
    let formats = formats(physical);
    // SAFETY: valid according to the application. The items may start chains, which
    // are not to be overwritten.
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
    // SAFETY: valid according to the application.
    unsafe { extensions::enumerate(&PRESENT_MODES, count, output) }
}

// Devices

unsafe extern "system" fn create_device(
    physical: vk::PhysicalDevice,
    info: *const vk::DeviceCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Device,
) -> vk::Result {
    let Some(instance) = PHYSICAL_DEVICES.get(physical) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    // SAFETY: valid according to the application.
    let mut info = unsafe { *info };
    // SAFETY: as above.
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
    // SAFETY: the application must not touch the chain during the call.
    let Some(without) = (unsafe { chain::Without::new(info.p_next, &replaced, is_writable) })
    else {
        return vk::Result::ERROR_FEATURE_NOT_PRESENT;
    };
    info.p_next = without.head();
    // SAFETY: the chain is that of the application, and this lives until the end.
    let _enabled = emulation
        .as_deref()
        .and_then(Option::as_ref)
        .map(|emulation| unsafe {
            textures::Enabled::new(emulation, application.p_next, &mut info)
        });
    let create = |info: &vk::DeviceCreateInfo<'_>| {
        // SAFETY: the structure is valid for the call.
        unsafe { (instance.raw.fp_v1_0().create_device)(physical, info, allocator, output) }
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
        // `push` may have moved the names.
        info.pp_enabled_extension_names = forwarded.as_ptr();
        create(&info)
    };
    drop(without);
    if result == vk::Result::SUCCESS {
        // SAFETY: the driver wrote the handle.
        let handle = unsafe { *output };
        // SAFETY: the device is alive.
        let raw = unsafe { ash::Device::load(instance.raw.fp_v1_0(), handle) };
        if turbo {
            // SAFETY: the device is new, and was created with this.
            unsafe { start_turbo(&instance, physical, &raw, &info) };
        }
        // An application that asks for this extension keeps its shaders itself, but the
        // replay of recipes asks for everything there is.
        let keeps_shaders = requested.contains(&c"VK_KHR_pipeline_binary")
            && std::env::var_os("DIRECTEC_SHADER_REPLAY").is_none();
        let pipelines = (!keeps_shaders)
            .then(|| Pipelines::new(&instance, physical, &raw))
            .flatten();
        // SAFETY: the structure is valid, with the chain of the application.
        let recording = unsafe {
            info.p_next = application.p_next;
            info.p_enabled_features = application.p_enabled_features;
            record(&instance, physical, &raw, &info)
        };
        let textures = emulation.map(|emulation| {
            // SAFETY: the device is new, and was created with what this needs.
            unsafe {
                let memory = (instance.raw).get_physical_device_memory_properties(physical);
                textures::Textures::new(&instance, &raw, memory, emulation)
            }
        });
        let textures = match textures.transpose() {
            Ok(textures) => textures,
            Err(error) => {
                if let Some(pipelines) = &pipelines {
                    pipelines.keeper.finish();
                    // SAFETY: the thread that read it is over.
                    unsafe { raw.destroy_pipeline_cache(pipelines.cache, None) };
                }
                // SAFETY: the device is new, and nothing is left of it.
                unsafe { (raw.fp_v1_0().destroy_device)(handle, allocator) };
                return error;
            }
        };
        let drawing_queues = if requested.contains(&ash::khr::swapchain::NAME) {
            // SAFETY: the device is new, and was created from this structure.
            unsafe { drawing_queues(&instance, physical, &raw, &info) }
        } else {
            HashMap::new()
        };
        let driver = driver_properties(&instance, physical).driver_id;
        // SAFETY: the device is alive, and the type is that of the name.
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

/// # Safety
/// `device` must have been created from `info`.
unsafe fn drawing_queues(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    info: &vk::DeviceCreateInfo<'_>,
) -> HashMap<u64, u32> {
    // SAFETY: according to the caller, and the physical device belongs to the instance.
    unsafe {
        let families = (instance.raw).get_physical_device_queue_family_properties(physical);
        slice(info.p_queue_create_infos, info.queue_create_info_count)
            .iter()
            // The others are only found by another function, with their flags.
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
    // An application that uses the extension decides by itself.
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

/// # Safety
/// `device` must have just been created from `info` with the extension of [`turbo`].
unsafe fn start_turbo(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    info: &vk::DeviceCreateInfo<'_>,
) {
    // SAFETY: the physical device belongs to the instance, the type is that of both names,
    // and the rest is according to the caller.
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

/// Starts keeping the recipes of the pipelines of a new device.
///
/// # Safety
/// `info` must be the structure of the application.
unsafe fn record(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    info: &vk::DeviceCreateInfo<'_>,
) -> Option<Recording> {
    if !recording::is_wanted() {
        return None;
    }
    // SAFETY: the structure and its chain are valid, and the types are those of the
    // names.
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
            // Ours: recipes hold the shaders of the game, named like those it created.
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
        // SAFETY: the thread that read it is over, and the application must have
        // stopped using the device.
        unsafe { device.raw.destroy_pipeline_cache(pipelines.cache, None) };
    }
    if let Some(textures) = &device.textures {
        // SAFETY: the application must have stopped using the device.
        unsafe { textures.destroy(handle) };
    }
    // SAFETY: valid according to the application.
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
    // SAFETY: valid according to the application, which must not touch them during the call.
    let repaired = (device.needs_repairs)
        .then(|| unsafe { Stages::repair(graphics_stages(infos, count), is_writable) });
    // SAFETY: valid according to the application.
    let result = device.compile(cache, |cache| unsafe {
        create(handle, cache, count, infos, allocator, output)
    });
    drop(repaired);
    // SAFETY: as above.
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
    // SAFETY: valid according to the application, which must not touch them during the call.
    let repaired = device.needs_repairs.then(|| unsafe {
        let stages = slice(infos, count).iter().map(|info| &info.stage);
        Stages::repair(stages, is_writable)
    });
    // SAFETY: valid according to the application.
    let result = device.compile(cache, |cache| unsafe {
        create(handle, cache, count, infos, allocator, output)
    });
    drop(repaired);
    // SAFETY: as above.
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
    // SAFETY: valid according to the application.
    let result = device.compile(cache, |cache| unsafe {
        create(handle, deferred, cache, count, infos, allocator, output)
    });
    // SAFETY: as above.
    unsafe { device.keep_pipelines(PipelineKind::RayTracing, infos, count, output, result) };
    result
}

/// Defines a function of the driver whose results are recorded.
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
            // SAFETY: valid according to the application.
            let result = unsafe { create(handle, info, allocator, output) };
            if let (vk::Result::SUCCESS, Some(recording)) = (result, &device.recording) {
                // SAFETY: the driver wrote the handle, for this structure.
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
    // SAFETY: valid according to the application.
    let result = unsafe {
        if device.needs_repairs {
            repairs::with_module(&*info, |info| create(handle, info, allocator, output))
        } else {
            create(handle, info, allocator, output)
        }
    };
    if let (vk::Result::SUCCESS, Some(recording)) = (result, &device.recording) {
        // SAFETY: the driver wrote the handle, for this structure.
        unsafe { recording.keep_module(handle, *output, &*info) };
    }
    result
}

/// The name has to be that of the shader the driver was given.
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
    // SAFETY: valid according to the application.
    unsafe {
        if device.needs_repairs {
            repairs::with_module(&*info, |info| identify(handle, info, output));
        } else {
            identify(handle, info, output);
        }
    }
}

// Swapchains

/// # Safety
/// `handle` must be null or a live swapchain created here.
unsafe fn swapchain<'a>(handle: vk::SwapchainKHR) -> Option<&'a Swapchain> {
    // SAFETY: valid according to the caller.
    unsafe { (handle.as_raw() as *const Swapchain).as_ref() }
}

unsafe extern "system" fn create_swapchain(
    device: vk::Device,
    info: *const vk::SwapchainCreateInfoKHR<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::SwapchainKHR,
) -> vk::Result {
    // SAFETY: valid according to the application.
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
    // SAFETY: valid according to the application.
    match unsafe { Swapchain::new(device, link, info) } {
        Ok(swapchain) => {
            let handle = Box::into_raw(Box::new(swapchain)) as u64;
            // SAFETY: valid according to the application.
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
        // SAFETY: created by `create_swapchain`, destroyed once.
        drop(unsafe { Box::from_raw(handle.as_raw() as *mut Swapchain) });
    }
}

unsafe extern "system" fn get_swapchain_images(
    _: vk::Device,
    handle: vk::SwapchainKHR,
    count: *mut u32,
    output: *mut vk::Image,
) -> vk::Result {
    // SAFETY: valid according to the application.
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
    // SAFETY: valid according to the application.
    let Some(swapchain) = (unsafe { swapchain(handle) }) else {
        return vk::Result::ERROR_OUT_OF_DATE_KHR;
    };
    match swapchain.acquire(timeout, semaphore, fence) {
        Ok(index) => {
            // SAFETY: as above.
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
    // SAFETY: valid according to the application.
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
    // SAFETY: the structure, its chain and its arrays are valid according to the
    // application.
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
        // SAFETY: valid according to the application.
        let result = match unsafe { swapchain(handle) } {
            Some(swapchain) => {
                if let Some(&mode) = modes.get(position) {
                    swapchain.set_mode(mode);
                }
                // The first submission waits for all, and the next ones come after.
                // SAFETY: valid according to the application.
                let result = unsafe {
                    swapchain.present(
                        queue,
                        index,
                        std::mem::take(&mut waits),
                        fences.get(position).copied().unwrap_or_default(),
                        ids.get(position).copied().unwrap_or_default(),
                    )
                };
                result.err().unwrap_or(vk::Result::SUCCESS)
            }
            None => vk::Result::ERROR_OUT_OF_DATE_KHR,
        };
        if !info.p_results.is_null() {
            // SAFETY: valid for each swapchain according to the application.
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
    // SAFETY: valid according to the application.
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
    // SAFETY: valid according to the application.
    unsafe { swapchain(handle) }.map_or(vk::Result::ERROR_OUT_OF_DATE_KHR, |swapchain| {
        swapchain.wait_for_present(present_id, timeout)
    })
}

unsafe extern "system" fn get_group_present_capabilities(
    _: vk::Device,
    output: *mut vk::DeviceGroupPresentCapabilitiesKHR<'_>,
) -> vk::Result {
    // SAFETY: valid according to the application.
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
    // SAFETY: valid according to the application.
    unsafe { *output = vk::DeviceGroupPresentModeFlagsKHR::LOCAL };
    vk::Result::SUCCESS
}

// Dispatch

enum Interception {
    /// Exists whatever the driver.
    Ours(Function),
    /// Only exists if the driver has it.
    Wrapped(Function),
}

/// Checks the signature of a function, then erases it.
macro_rules! erase {
    ($function:expr, $type:ty) => {{
        let function: $type = $function;
        // SAFETY: function pointers of the same convention; the application casts
        // it back according to its name.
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

/// Functions only followed while recipes are kept.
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

/// # Safety
/// As specified by Vulkan.
#[no_mangle]
pub unsafe extern "system" fn vkGetInstanceProcAddr(
    instance: vk::Instance,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    // SAFETY: valid according to the application.
    let bytes = unsafe { CStr::from_ptr(name) }.to_bytes();
    // These exist without an instance.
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
    // SAFETY: the instance is alive and the name valid.
    let driver = unsafe { (data.driver.get_instance_proc_addr)(instance, name) };
    let decoded = textures::intercept_device(bytes).filter(|_| textures::is_wanted(&data));
    let ours = decoded.map(Interception::Wrapped);
    choose(ours.or_else(|| intercept_instance(bytes)), driver)
}

/// # Safety
/// As specified by Vulkan.
#[no_mangle]
pub unsafe extern "system" fn vkGetDeviceProcAddr(
    device: vk::Device,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let data = DEVICES.get(device)?;
    // SAFETY: the device is alive and the name valid.
    let (bytes, driver) = unsafe {
        (
            CStr::from_ptr(name).to_bytes(),
            (data.instance.raw.fp_v1_0().get_device_proc_addr)(device, name),
        )
    };
    let decoded = textures::intercept_device(bytes).filter(|_| data.textures.is_some());
    let ours = decoded.map(Interception::Wrapped);
    choose(ours.or_else(|| intercept_device(bytes)), driver)
}

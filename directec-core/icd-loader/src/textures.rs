// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The compressed textures of PC games, on drivers that do not read them.
//!
//! The game believes that they are supported. Its images are made in plain formats, and its
//! copies are decoded on their way by [`directec_bcn`]. Nothing is intercepted if the driver
//! reads all of them.

use crate::chain;
use crate::entry::{
    erase, is_writable, slice, Device, Function, Handles, Instance, DEVICES, PHYSICAL_DEVICES,
};
use ash::vk::{self, Handle};
use directec_bcn::{Decoder, Kind, Origin, Used};
use std::ffi::{c_void, CStr};
use std::sync::{Arc, Mutex, Once, PoisonError};

const LISTS: [vk::StructureType; 1] = [vk::StructureType::IMAGE_FORMAT_LIST_CREATE_INFO];

/// Structures of a new device that say something of what is changed here.
pub const FEATURES: [vk::StructureType; 3] = [
    vk::StructureType::PHYSICAL_DEVICE_FEATURES_2,
    vk::StructureType::PHYSICAL_DEVICE_VULKAN_1_2_FEATURES,
    vk::StructureType::PHYSICAL_DEVICE_BUFFER_DEVICE_ADDRESS_FEATURES,
];
pub const EXTENSION: &CStr = c"VK_KHR_buffer_device_address";

/// Other ways to describe or to fill an image, that would escape this module. Those who use
/// them also know the common ones.
pub const HIDDEN: [&CStr; 4] = [
    c"VK_EXT_descriptor_heap",
    c"VK_EXT_host_image_copy",
    c"VK_KHR_device_address_commands",
    c"VK_NV_copy_memory_indirect",
];

/// What a game may do with such an image: neither draw in it nor map it.
const USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::SAMPLED.as_raw()
        | vk::ImageUsageFlags::TRANSFER_SRC.as_raw()
        | vk::ImageUsageFlags::TRANSFER_DST.as_raw(),
);
const FORMAT_FEATURES: vk::FormatFeatureFlags = vk::FormatFeatureFlags::from_raw(
    vk::FormatFeatureFlags::SAMPLED_IMAGE.as_raw()
        | vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR.as_raw()
        | vk::FormatFeatureFlags::BLIT_SRC.as_raw()
        | vk::FormatFeatureFlags::TRANSFER_SRC.as_raw()
        | vk::FormatFeatureFlags::TRANSFER_DST.as_raw(),
);
/// Its memory cannot be given in parts, nor its blocks seen as pixels.
const REFUSED: vk::ImageCreateFlags = vk::ImageCreateFlags::from_raw(
    vk::ImageCreateFlags::SPARSE_BINDING.as_raw()
        | vk::ImageCreateFlags::SPARSE_RESIDENCY.as_raw()
        | vk::ImageCreateFlags::SPARSE_ALIASED.as_raw()
        | vk::ImageCreateFlags::BLOCK_TEXEL_VIEW_COMPATIBLE.as_raw(),
);

/// Which formats the player wants to be decoded here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    /// Those the driver lacks.
    Missing,
    All,
    /// BC6 and BC7.
    Newest,
}

fn choice(value: Option<&str>) -> Option<Choice> {
    match value {
        Some("auto") => Some(Choice::Missing),
        Some("full") => Some(Choice::All),
        Some("partial") => Some(Choice::Newest),
        _ => None,
    }
}

fn wanted() -> Option<Choice> {
    choice(std::env::var("DIRECTEC_BCN").ok().as_deref())
}

/// What is done for a graphics card.
pub struct Emulation {
    /// Which of [`Kind::FORMATS`] are decoded here.
    replaced: [bool; Kind::FORMATS.len()],
    /// Whether the driver reads the others.
    is_complete: bool,
    is_native: bool,
    /// The first families of queues, that all compute.
    families: u32,
}

static EMULATIONS: Handles<Option<Emulation>> = Handles::new();

/// `None` if there is nothing to do, or no way to do it.
pub fn emulation(
    instance: &Instance,
    physical: vk::PhysicalDevice,
) -> Option<Arc<Option<Emulation>>> {
    let choice = wanted()?;
    let found = EMULATIONS.get(physical).unwrap_or_else(|| {
        let emulation = Arc::new(Emulation::new(instance, physical, choice));
        EMULATIONS.insert(physical, emulation.clone());
        emulation
    });
    found.is_some().then_some(found)
}

/// Forgets the cards of an instance.
pub fn forget(is_gone: impl Fn(u64) -> bool) {
    EMULATIONS.retain(|physical, _| !is_gone(physical));
}

impl Emulation {
    fn new(instance: &Instance, physical: vk::PhysicalDevice, choice: Choice) -> Option<Self> {
        let raw = &instance.raw;
        // SAFETY: the physical device belongs to the instance.
        let (features, native, families) = unsafe {
            let version = raw.get_physical_device_properties(physical).api_version;
            if version < vk::API_VERSION_1_2 {
                return None;
            }
            let native = Kind::FORMATS.map(|format| {
                (raw.get_physical_device_format_properties(physical, format))
                    .optimal_tiling_features
                    .contains(vk::FormatFeatureFlags::SAMPLED_IMAGE)
            });
            (
                raw.get_physical_device_features(physical),
                native,
                raw.get_physical_device_queue_family_properties(physical),
            )
        };
        let mut index = 0;
        let replaced = Kind::FORMATS.map(|format| {
            index += 1;
            match choice {
                Choice::Missing => !native[index - 1],
                Choice::All => true,
                Choice::Newest => matches!(
                    Kind::of(format),
                    Some(Kind::Bc6 | Kind::Bc6Signed | Kind::Bc7)
                ),
            }
        });
        let families = (families.iter())
            .take_while(|family| family.queue_flags.contains(vk::QueueFlags::COMPUTE))
            .count() as u32;
        if !replaced.contains(&true) || families == 0 || !has_addresses(instance, physical) {
            return None;
        }
        eprintln!("directec-vulkan: compressed textures are decoded here");
        Some(Self {
            is_complete: (replaced.iter().zip(native))
                .all(|(&replaced, native)| replaced || native),
            is_native: features.texture_compression_bc == vk::TRUE,
            replaced,
            families,
        })
    }

    /// What the blocks of this format are, if they are decoded here.
    fn kind(&self, format: vk::Format) -> Option<Kind> {
        let index = Kind::FORMATS.iter().position(|&other| other == format)?;
        self.replaced[index].then(|| Kind::of(format)).flatten()
    }

    fn format(&self, format: vk::Format) -> vk::Format {
        if self.kind(format).is_some() {
            Kind::decoded(format)
        } else {
            format
        }
    }

    pub fn announce(&self, features: &mut vk::PhysicalDeviceFeatures) {
        features.texture_compression_bc = self.is_complete.into();
    }

    /// The driver must not hear of a feature it lacks.
    fn correct(&self, features: &mut vk::PhysicalDeviceFeatures) {
        features.texture_compression_bc &= vk::Bool32::from(self.is_native);
    }

    fn can_be(
        &self,
        tiling: vk::ImageTiling,
        usage: vk::ImageUsageFlags,
        flags: vk::ImageCreateFlags,
    ) -> bool {
        tiling == vk::ImageTiling::OPTIMAL && USAGE.contains(usage) && !flags.intersects(REFUSED)
    }
}

fn has_addresses(instance: &Instance, physical: vk::PhysicalDevice) -> bool {
    let mut addresses = vk::PhysicalDeviceBufferDeviceAddressFeatures::default();
    let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut addresses);
    // SAFETY: the type is that of both names, and the structures are valid.
    unsafe {
        let query = instance.function::<vk::PFN_vkGetPhysicalDeviceFeatures2>(&[
            c"vkGetPhysicalDeviceFeatures2",
            c"vkGetPhysicalDeviceFeatures2KHR",
        ]);
        if let Some(query) = query {
            query(physical, &mut features);
        }
    }
    addresses.buffer_device_address == vk::TRUE
}

// A new device

/// The structures that replace [`FEATURES`] in the chain of a new device.
#[derive(Default)]
pub struct Enabled {
    core: Option<Box<vk::PhysicalDeviceFeatures>>,
    features: Option<Box<vk::PhysicalDeviceFeatures2<'static>>>,
    twelve: Option<Box<vk::PhysicalDeviceVulkan12Features<'static>>>,
    addresses: Option<Box<vk::PhysicalDeviceBufferDeviceAddressFeatures<'static>>>,
}

impl Enabled {
    /// Changes `info`, whose chain no longer has any of [`FEATURES`].
    ///
    /// # Safety
    /// `chain` must be the valid chain of the application. The result must live as long as
    /// `info` is used.
    pub unsafe fn new(
        emulation: &Emulation,
        chain: *const c_void,
        info: &mut vk::DeviceCreateInfo<'_>,
    ) -> Self {
        let mut own = Self::default();
        // SAFETY: the types are those of the structures found, valid according to the caller.
        unsafe {
            let [features, twelve, addresses] = FEATURES.map(|kind| chain::find(chain, kind));
            if let Some(core) = info.p_enabled_features.as_ref() {
                let mut core = Box::new(*core);
                emulation.correct(&mut core);
                info.p_enabled_features = &raw const **own.core.insert(core);
            }
            if let Some(found) = features {
                let mut copy = Box::new(*found.cast::<vk::PhysicalDeviceFeatures2<'static>>());
                emulation.correct(&mut copy.features);
                copy.p_next = info.p_next.cast_mut();
                info.p_next = (&raw const **own.features.insert(copy)).cast();
            }
            if let Some(found) = twelve {
                let found = found.cast::<vk::PhysicalDeviceVulkan12Features<'static>>();
                let mut copy = Box::new((*found).buffer_device_address(true));
                copy.p_next = info.p_next.cast_mut();
                info.p_next = (&raw const **own.twelve.insert(copy)).cast();
            } else {
                let mut copy = addresses
                    .map(|found| *found.cast::<vk::PhysicalDeviceBufferDeviceAddressFeatures<'_>>())
                    .unwrap_or_default()
                    .buffer_device_address(true);
                copy.p_next = info.p_next.cast_mut();
                info.p_next = (&raw const **own.addresses.insert(Box::new(copy))).cast();
            }
        }
        own
    }
}

type CopyBuffer = vk::PFN_vkCmdCopyBufferToImage2;
type CopyImage = vk::PFN_vkCmdCopyImage2;
type Download = vk::PFN_vkCmdCopyImageToBuffer2;
type ImageNeeds = vk::PFN_vkGetDeviceImageMemoryRequirements;
type SparseNeeds = vk::PFN_vkGetDeviceImageSparseMemoryRequirements;

/// Functions of the driver that have several names.
struct Functions {
    copy_buffer: Option<CopyBuffer>,
    copy_image: Option<CopyImage>,
    download: Option<Download>,
    image_needs: Option<ImageNeeds>,
    sparse_needs: Option<SparseNeeds>,
}

/// What is done for a device.
pub struct Textures {
    emulation: Arc<Option<Emulation>>,
    decoder: Decoder,
    functions: Functions,
    /// Images that are not in the format the application believes.
    images: Handles<Kind>,
}

/// A command buffer, whose pool belongs to such a device.
struct Commands {
    device: Arc<Device>,
    pool: vk::CommandPool,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// To be bound again after a dispatch of ours.
    pipeline: vk::Pipeline,
    used: Used,
}

static COMMANDS: Handles<Commands> = Handles::new();

impl Textures {
    /// # Safety
    /// The device must be alive, and have been created with [`Enabled`].
    pub unsafe fn new(
        instance: &Instance,
        device: &ash::Device,
        memory: vk::PhysicalDeviceMemoryProperties,
        emulation: Arc<Option<Emulation>>,
    ) -> Result<Self, vk::Result> {
        let load = instance.raw.fp_v1_0().get_device_proc_addr;
        // SAFETY: the types are those of the names, and the device is alive.
        unsafe {
            let find = |names: [&CStr; 2]| {
                (names.iter()).find_map(|name| load(device.handle(), name.as_ptr()))
            };
            let address = find([c"vkGetBufferDeviceAddress", c"vkGetBufferDeviceAddressKHR"])
                .ok_or(vk::Result::ERROR_FEATURE_NOT_PRESENT)?;
            let address =
                std::mem::transmute::<Function, vk::PFN_vkGetBufferDeviceAddress>(address);
            let functions = Functions {
                copy_buffer: std::mem::transmute::<Option<Function>, Option<CopyBuffer>>(find([
                    c"vkCmdCopyBufferToImage2",
                    c"vkCmdCopyBufferToImage2KHR",
                ])),
                copy_image: std::mem::transmute::<Option<Function>, Option<CopyImage>>(find([
                    c"vkCmdCopyImage2",
                    c"vkCmdCopyImage2KHR",
                ])),
                download: std::mem::transmute::<Option<Function>, Option<Download>>(find([
                    c"vkCmdCopyImageToBuffer2",
                    c"vkCmdCopyImageToBuffer2KHR",
                ])),
                image_needs: std::mem::transmute::<Option<Function>, Option<ImageNeeds>>(find([
                    c"vkGetDeviceImageMemoryRequirements",
                    c"vkGetDeviceImageMemoryRequirementsKHR",
                ])),
                sparse_needs: std::mem::transmute::<Option<Function>, Option<SparseNeeds>>(find([
                    c"vkGetDeviceImageSparseMemoryRequirements",
                    c"vkGetDeviceImageSparseMemoryRequirementsKHR",
                ])),
            };
            Ok(Self {
                emulation,
                decoder: Decoder::new(device, memory, address)?,
                functions,
                images: Handles::new(),
            })
        }
    }

    /// # Safety
    /// The application must have stopped using the device.
    pub unsafe fn destroy(&self, device: vk::Device) {
        for commands in take(|commands| commands.device.raw.handle() == device) {
            // SAFETY: according to the caller.
            unsafe { commands.start_again() };
        }
        // SAFETY: as above.
        unsafe { self.decoder.destroy() };
    }

    fn emulation(&self) -> &Emulation {
        (*self.emulation)
            .as_ref()
            .expect("there is one, or no `Textures`")
    }
}

impl Commands {
    /// Gives back what was borrowed.
    ///
    /// # Safety
    /// The command buffer must be over.
    unsafe fn start_again(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let State { used, .. } = std::mem::take(&mut *state);
        if let (Some(textures), false) = (&self.device.textures, used.is_empty()) {
            // SAFETY: according to the caller.
            unsafe { textures.decoder.release(used) };
        }
    }

    /// Decodes blocks into an image.
    ///
    /// # Safety
    /// As the copy that this replaces.
    unsafe fn decode(
        &self,
        commands: vk::CommandBuffer,
        kind: Kind,
        origin: Origin<'_>,
        image: (vk::Image, vk::ImageLayout),
    ) {
        let Some(textures) = &self.device.textures else {
            return;
        };
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: according to the caller.
        unsafe {
            let result = (textures.decoder).copy(commands, kind, origin, image, &mut state.used);
            if let Err(error) = result {
                eprintln!("directec-vulkan: a texture is lost: {error}");
            }
            if state.pipeline != vk::Pipeline::null() {
                let point = vk::PipelineBindPoint::COMPUTE;
                (self.device.raw).cmd_bind_pipeline(commands, point, state.pipeline);
            }
        }
    }

    fn kind(&self, image: vk::Image) -> Option<Kind> {
        let textures = self.device.textures.as_ref()?;
        textures.images.get(image).map(|kind| *kind)
    }
}

/// Reading them back would take a compressor.
fn refuse_download() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| eprintln!("directec-vulkan: compressed textures are not read back"));
}

// Images

/// A description of an image in the format it really has.
struct Changed {
    formats: Vec<vk::Format>,
    list: vk::ImageFormatListCreateInfo<'static>,
    without: Option<chain::Without>,
}

impl Changed {
    /// Gives the chain to use instead of `next`.
    ///
    /// # Safety
    /// `next` must be the valid chain of the application, which does not use it until the
    /// result is dropped. The result must stay in place as long as the chain is used.
    unsafe fn new(emulation: &Emulation, next: *const c_void) -> Box<Self> {
        let mut changed = Box::new(Self {
            formats: Vec::new(),
            list: vk::ImageFormatListCreateInfo::default(),
            without: None,
        });
        // SAFETY: according to the caller.
        unsafe {
            let Some(found) = chain::find(next, LISTS[0]) else {
                return changed;
            };
            let found = &*found.cast::<vk::ImageFormatListCreateInfo<'_>>();
            let formats = slice(found.p_view_formats, found.view_format_count);
            changed.formats = formats
                .iter()
                .map(|&format| emulation.format(format))
                .collect();
            changed.without = chain::Without::new(next, &LISTS, is_writable);
        }
        if let Some(without) = &changed.without {
            changed.list.p_next = without.head();
            changed.list.view_format_count = changed.formats.len() as u32;
            changed.list.p_view_formats = changed.formats.as_ptr();
        }
        changed
    }

    fn chain(&self, next: *const c_void) -> *const c_void {
        if self.without.is_some() {
            (&raw const self.list).cast()
        } else {
            next
        }
    }
}

/// Calls `then` with the description of the image that is really made.
///
/// # Safety
/// `info` must be valid.
unsafe fn with_image<T>(
    emulation: &Emulation,
    info: *const vk::ImageCreateInfo<'_>,
    then: impl FnOnce(*const vk::ImageCreateInfo<'_>, Option<Kind>) -> T,
) -> T {
    // SAFETY: according to the caller.
    unsafe {
        let Some(kind) = emulation.kind((*info).format) else {
            return then(info, None);
        };
        let mut info = *info;
        let changed = Changed::new(emulation, info.p_next);
        info.p_next = changed.chain(info.p_next);
        info.format = Kind::decoded(info.format);
        info.flags &= !REFUSED;
        then(&info, Some(kind))
    }
}

unsafe extern "system" fn create_image(
    handle: vk::Device,
    info: *const vk::ImageCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Image,
) -> vk::Result {
    let Some(device) = DEVICES.get(handle) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let create = device.raw.fp_v1_0().create_image;
    // SAFETY: valid according to the application.
    unsafe {
        let Some(textures) = &device.textures else {
            return create(handle, info, allocator, output);
        };
        with_image(textures.emulation(), info, |info, kind| {
            let result = create(handle, info, allocator, output);
            if let (vk::Result::SUCCESS, Some(kind)) = (result, kind) {
                textures.images.insert(*output, Arc::new(kind));
            }
            result
        })
    }
}

unsafe extern "system" fn destroy_image(
    handle: vk::Device,
    image: vk::Image,
    allocator: *const vk::AllocationCallbacks<'_>,
) {
    let Some(device) = DEVICES.get(handle) else {
        return;
    };
    if let Some(textures) = &device.textures {
        // Before the driver gives the same handle to another one.
        textures.images.remove(image);
    }
    // SAFETY: valid according to the application.
    unsafe { (device.raw.fp_v1_0().destroy_image)(handle, image, allocator) }
}

unsafe extern "system" fn create_image_view(
    handle: vk::Device,
    info: *const vk::ImageViewCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::ImageView,
) -> vk::Result {
    let Some(device) = DEVICES.get(handle) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    // SAFETY: valid according to the application.
    unsafe {
        let mut info = *info;
        if let Some(textures) = &device.textures {
            info.format = textures.emulation().format(info.format);
        }
        (device.raw.fp_v1_0().create_image_view)(handle, &info, allocator, output)
    }
}

unsafe extern "system" fn get_image_needs(
    handle: vk::Device,
    info: *const vk::DeviceImageMemoryRequirements<'_>,
    output: *mut vk::MemoryRequirements2<'_>,
) {
    let device = DEVICES.get(handle);
    let Some(textures) = device.as_ref().and_then(|device| device.textures.as_ref()) else {
        return;
    };
    // SAFETY: valid according to the application.
    unsafe {
        with_image(textures.emulation(), (*info).p_create_info, |create, _| {
            let mut info = *info;
            info.p_create_info = create;
            if let Some(function) = textures.functions.image_needs {
                function(handle, &info, output);
            }
        });
    }
}

unsafe extern "system" fn get_sparse_needs(
    handle: vk::Device,
    info: *const vk::DeviceImageMemoryRequirements<'_>,
    count: *mut u32,
    output: *mut vk::SparseImageMemoryRequirements2<'_>,
) {
    let device = DEVICES.get(handle);
    let Some(textures) = device.as_ref().and_then(|device| device.textures.as_ref()) else {
        return;
    };
    // SAFETY: valid according to the application.
    unsafe {
        with_image(textures.emulation(), (*info).p_create_info, |create, _| {
            let mut info = *info;
            info.p_create_info = create;
            if let Some(function) = textures.functions.sparse_needs {
                function(handle, &info, count, output);
            }
        });
    }
}

// Command buffers

unsafe extern "system" fn allocate_commands(
    handle: vk::Device,
    info: *const vk::CommandBufferAllocateInfo<'_>,
    output: *mut vk::CommandBuffer,
) -> vk::Result {
    let Some(device) = DEVICES.get(handle) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    // SAFETY: valid according to the application.
    unsafe {
        let result = (device.raw.fp_v1_0().allocate_command_buffers)(handle, info, output);
        if result == vk::Result::SUCCESS {
            for &commands in slice(output, (*info).command_buffer_count) {
                let own = Commands {
                    device: device.clone(),
                    pool: (*info).command_pool,
                    state: Mutex::default(),
                };
                COMMANDS.insert(commands, Arc::new(own));
            }
        }
        result
    }
}

unsafe extern "system" fn free_commands(
    handle: vk::Device,
    pool: vk::CommandPool,
    count: u32,
    buffers: *const vk::CommandBuffer,
) {
    let Some(device) = DEVICES.get(handle) else {
        return;
    };
    // SAFETY: valid according to the application, which waited for their end.
    unsafe {
        for &commands in slice(buffers, count) {
            if let Some(own) = COMMANDS.remove(commands) {
                own.start_again();
            }
        }
        (device.raw.fp_v1_0().free_command_buffers)(handle, pool, count, buffers);
    }
}

unsafe extern "system" fn reset_pool(
    handle: vk::Device,
    pool: vk::CommandPool,
    flags: vk::CommandPoolResetFlags,
) -> vk::Result {
    let Some(device) = DEVICES.get(handle) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    for commands in COMMANDS.all(|commands| is_from(commands, handle, pool)) {
        // SAFETY: the application waited for their end.
        unsafe { commands.start_again() };
    }
    // SAFETY: valid according to the application.
    unsafe { (device.raw.fp_v1_0().reset_command_pool)(handle, pool, flags) }
}

unsafe extern "system" fn destroy_pool(
    handle: vk::Device,
    pool: vk::CommandPool,
    allocator: *const vk::AllocationCallbacks<'_>,
) {
    let Some(device) = DEVICES.get(handle) else {
        return;
    };
    for commands in take(|commands| is_from(commands, handle, pool)) {
        // SAFETY: the application waited for their end.
        unsafe { commands.start_again() };
    }
    // SAFETY: valid according to the application.
    unsafe { (device.raw.fp_v1_0().destroy_command_pool)(handle, pool, allocator) }
}

/// Forgets command buffers that are about to disappear.
fn take(is_gone: impl Fn(&Commands) -> bool) -> Vec<Arc<Commands>> {
    let gone = COMMANDS.all(|commands| is_gone(commands));
    COMMANDS.retain(|_, commands| !is_gone(commands));
    gone
}

fn is_from(commands: &Commands, device: vk::Device, pool: vk::CommandPool) -> bool {
    commands.pool == pool && commands.device.raw.handle() == device
}

unsafe extern "system" fn begin_commands(
    commands: vk::CommandBuffer,
    info: *const vk::CommandBufferBeginInfo<'_>,
) -> vk::Result {
    let Some(own) = COMMANDS.get(commands) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    // SAFETY: valid according to the application; what begins is not running.
    unsafe {
        own.start_again();
        (own.device.raw.fp_v1_0().begin_command_buffer)(commands, info)
    }
}

unsafe extern "system" fn reset_commands(
    commands: vk::CommandBuffer,
    flags: vk::CommandBufferResetFlags,
) -> vk::Result {
    let Some(own) = COMMANDS.get(commands) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    // SAFETY: valid according to the application; what is reset is not running.
    unsafe {
        own.start_again();
        (own.device.raw.fp_v1_0().reset_command_buffer)(commands, flags)
    }
}

unsafe extern "system" fn bind_pipeline(
    commands: vk::CommandBuffer,
    point: vk::PipelineBindPoint,
    pipeline: vk::Pipeline,
) {
    let Some(own) = COMMANDS.get(commands) else {
        return;
    };
    if point == vk::PipelineBindPoint::COMPUTE {
        let mut state = own.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.pipeline = pipeline;
    }
    // SAFETY: valid according to the application.
    unsafe { (own.device.raw.fp_v1_0().cmd_bind_pipeline)(commands, point, pipeline) }
}

unsafe extern "system" fn copy_buffer_to_image(
    commands: vk::CommandBuffer,
    buffer: vk::Buffer,
    image: vk::Image,
    layout: vk::ImageLayout,
    count: u32,
    regions: *const vk::BufferImageCopy,
) {
    let Some(own) = COMMANDS.get(commands) else {
        return;
    };
    // SAFETY: valid according to the application.
    unsafe {
        if let Some(kind) = own.kind(image) {
            let origin = Origin::Buffer(buffer, slice(regions, count));
            own.decode(commands, kind, origin, (image, layout));
        } else {
            let copy = own.device.raw.fp_v1_0().cmd_copy_buffer_to_image;
            copy(commands, buffer, image, layout, count, regions);
        }
    }
}

unsafe extern "system" fn copy_buffer_to_image2(
    commands: vk::CommandBuffer,
    info: *const vk::CopyBufferToImageInfo2<'_>,
) {
    let Some(own) = COMMANDS.get(commands) else {
        return;
    };
    // SAFETY: valid according to the application.
    unsafe {
        let copy = &*info;
        if let Some(kind) = own.kind(copy.dst_image) {
            let regions: Vec<_> = (slice(copy.p_regions, copy.region_count).iter())
                .map(|region| vk::BufferImageCopy {
                    buffer_offset: region.buffer_offset,
                    buffer_row_length: region.buffer_row_length,
                    buffer_image_height: region.buffer_image_height,
                    image_subresource: region.image_subresource,
                    image_offset: region.image_offset,
                    image_extent: region.image_extent,
                })
                .collect();
            let origin = Origin::Buffer(copy.src_buffer, &regions);
            let image = (copy.dst_image, copy.dst_image_layout);
            own.decode(commands, kind, origin, image);
        } else if let Some(function) = own.functions().and_then(|all| all.copy_buffer) {
            function(commands, info);
        }
    }
}

unsafe extern "system" fn copy_image(
    commands: vk::CommandBuffer,
    from: vk::Image,
    from_layout: vk::ImageLayout,
    to: vk::Image,
    to_layout: vk::ImageLayout,
    count: u32,
    regions: *const vk::ImageCopy,
) {
    let Some(own) = COMMANDS.get(commands) else {
        return;
    };
    // SAFETY: valid according to the application.
    unsafe {
        match (own.kind(from), own.kind(to)) {
            (None, Some(kind)) => {
                let origin = Origin::Image(from, from_layout, slice(regions, count));
                own.decode(commands, kind, origin, (to, to_layout));
            }
            (Some(_), None) => refuse_download(),
            _ => {
                let copy = own.device.raw.fp_v1_0().cmd_copy_image;
                copy(commands, from, from_layout, to, to_layout, count, regions);
            }
        }
    }
}

unsafe extern "system" fn copy_image2(
    commands: vk::CommandBuffer,
    info: *const vk::CopyImageInfo2<'_>,
) {
    let Some(own) = COMMANDS.get(commands) else {
        return;
    };
    // SAFETY: valid according to the application.
    unsafe {
        let copy = &*info;
        match (own.kind(copy.src_image), own.kind(copy.dst_image)) {
            (None, Some(kind)) => {
                let regions: Vec<_> = (slice(copy.p_regions, copy.region_count).iter())
                    .map(|region| vk::ImageCopy {
                        src_subresource: region.src_subresource,
                        src_offset: region.src_offset,
                        dst_subresource: region.dst_subresource,
                        dst_offset: region.dst_offset,
                        extent: region.extent,
                    })
                    .collect();
                let origin = Origin::Image(copy.src_image, copy.src_image_layout, &regions);
                let image = (copy.dst_image, copy.dst_image_layout);
                own.decode(commands, kind, origin, image);
            }
            (Some(_), None) => refuse_download(),
            _ => {
                if let Some(function) = own.functions().and_then(|all| all.copy_image) {
                    function(commands, info);
                }
            }
        }
    }
}

unsafe extern "system" fn copy_image_to_buffer(
    commands: vk::CommandBuffer,
    image: vk::Image,
    layout: vk::ImageLayout,
    buffer: vk::Buffer,
    count: u32,
    regions: *const vk::BufferImageCopy,
) {
    let Some(own) = COMMANDS.get(commands) else {
        return;
    };
    if own.kind(image).is_some() {
        // The pixels would not even fit.
        return refuse_download();
    }
    let copy = own.device.raw.fp_v1_0().cmd_copy_image_to_buffer;
    // SAFETY: valid according to the application.
    unsafe { copy(commands, image, layout, buffer, count, regions) }
}

unsafe extern "system" fn copy_image_to_buffer2(
    commands: vk::CommandBuffer,
    info: *const vk::CopyImageToBufferInfo2<'_>,
) {
    let Some(own) = COMMANDS.get(commands) else {
        return;
    };
    // SAFETY: valid according to the application.
    unsafe {
        if own.kind((*info).src_image).is_some() {
            refuse_download();
        } else if let Some(function) = own.functions().and_then(|all| all.download) {
            function(commands, info);
        }
    }
}

impl Commands {
    fn functions(&self) -> Option<&Functions> {
        self.device
            .textures
            .as_ref()
            .map(|textures| &textures.functions)
    }
}

// Physical devices

/// The instance of a physical device, and what is done for it.
struct Card {
    instance: Arc<Instance>,
    emulation: Option<Arc<Option<Emulation>>>,
}

impl Card {
    fn find(physical: vk::PhysicalDevice) -> Option<Self> {
        let instance = PHYSICAL_DEVICES.get(physical)?;
        let emulation = emulation(&instance, physical);
        Some(Self {
            instance,
            emulation,
        })
    }

    fn emulation(&self) -> Option<&Emulation> {
        self.emulation.as_deref()?.as_ref()
    }
}

unsafe extern "system" fn get_features(
    physical: vk::PhysicalDevice,
    output: *mut vk::PhysicalDeviceFeatures,
) {
    let Some(card) = Card::find(physical) else {
        return;
    };
    // SAFETY: valid according to the application.
    unsafe {
        (card.instance.raw.fp_v1_0().get_physical_device_features)(physical, output);
        if let Some(emulation) = card.emulation() {
            emulation.announce(&mut *output);
        }
    }
}

fn limit(properties: &mut vk::FormatProperties) {
    properties.linear_tiling_features = vk::FormatFeatureFlags::empty();
    properties.optimal_tiling_features &= FORMAT_FEATURES;
    properties.buffer_features = vk::FormatFeatureFlags::empty();
}

unsafe extern "system" fn get_format_properties(
    physical: vk::PhysicalDevice,
    format: vk::Format,
    output: *mut vk::FormatProperties,
) {
    let Some(card) = Card::find(physical) else {
        return;
    };
    let query = card
        .instance
        .raw
        .fp_v1_0()
        .get_physical_device_format_properties;
    // SAFETY: valid according to the application.
    unsafe {
        let emulation = card.emulation();
        if emulation.is_some_and(|emulation| emulation.kind(format).is_some()) {
            query(physical, Kind::decoded(format), output);
            limit(&mut *output);
        } else {
            query(physical, format, output);
        }
    }
}

unsafe extern "system" fn get_format_properties2(
    physical: vk::PhysicalDevice,
    format: vk::Format,
    output: *mut vk::FormatProperties2<'_>,
) {
    let Some(card) = Card::find(physical) else {
        return;
    };
    // SAFETY: the type is that of both names; the rest is valid according to the
    // application.
    unsafe {
        let query = card
            .instance
            .function::<vk::PFN_vkGetPhysicalDeviceFormatProperties2>(&[
                c"vkGetPhysicalDeviceFormatProperties2",
                c"vkGetPhysicalDeviceFormatProperties2KHR",
            ]);
        let Some(query) = query else {
            return;
        };
        let emulation = card.emulation();
        if emulation.is_none_or(|emulation| emulation.kind(format).is_none()) {
            return query(physical, format, output);
        }
        query(physical, Kind::decoded(format), output);
        limit(&mut (*output).format_properties);
        if let Some(found) =
            chain::find_mut((*output).p_next, vk::StructureType::FORMAT_PROPERTIES_3)
        {
            // The first bits are the same as before.
            let known = vk::FormatFeatureFlags2::from_raw(FORMAT_FEATURES.as_raw().into());
            let found = &mut *found.cast::<vk::FormatProperties3<'_>>();
            found.linear_tiling_features = vk::FormatFeatureFlags2::empty();
            found.optimal_tiling_features &= known;
            found.buffer_features = vk::FormatFeatureFlags2::empty();
        }
    }
}

unsafe extern "system" fn get_image_format_properties(
    physical: vk::PhysicalDevice,
    format: vk::Format,
    kind: vk::ImageType,
    tiling: vk::ImageTiling,
    usage: vk::ImageUsageFlags,
    flags: vk::ImageCreateFlags,
    output: *mut vk::ImageFormatProperties,
) -> vk::Result {
    let Some(card) = Card::find(physical) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let emulation = card.emulation();
    let format = match emulation {
        Some(emulation) if emulation.kind(format).is_some() => {
            if !emulation.can_be(tiling, usage, flags) {
                return vk::Result::ERROR_FORMAT_NOT_SUPPORTED;
            }
            Kind::decoded(format)
        }
        _ => format,
    };
    let query = (card.instance.raw.fp_v1_0()).get_physical_device_image_format_properties;
    // SAFETY: valid according to the application.
    unsafe { query(physical, format, kind, tiling, usage, flags, output) }
}

unsafe extern "system" fn get_image_format_properties2(
    physical: vk::PhysicalDevice,
    info: *const vk::PhysicalDeviceImageFormatInfo2<'_>,
    output: *mut vk::ImageFormatProperties2<'_>,
) -> vk::Result {
    let Some(card) = Card::find(physical) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    // SAFETY: the type is that of both names; the rest is valid according to the
    // application.
    unsafe {
        let query = card
            .instance
            .function::<vk::PFN_vkGetPhysicalDeviceImageFormatProperties2>(&[
                c"vkGetPhysicalDeviceImageFormatProperties2",
                c"vkGetPhysicalDeviceImageFormatProperties2KHR",
            ]);
        let Some(query) = query else {
            return vk::Result::ERROR_INITIALIZATION_FAILED;
        };
        let mut own = *info;
        let emulation = card.emulation();
        let Some(emulation) = emulation.filter(|all| all.kind(own.format).is_some()) else {
            return query(physical, info, output);
        };
        if !emulation.can_be(own.tiling, own.usage, own.flags) {
            return vk::Result::ERROR_FORMAT_NOT_SUPPORTED;
        }
        let changed = Changed::new(emulation, own.p_next);
        own.p_next = changed.chain(own.p_next);
        own.format = Kind::decoded(own.format);
        query(physical, &own, output)
    }
}

unsafe extern "system" fn get_sparse_properties(
    physical: vk::PhysicalDevice,
    format: vk::Format,
    kind: vk::ImageType,
    samples: vk::SampleCountFlags,
    usage: vk::ImageUsageFlags,
    tiling: vk::ImageTiling,
    count: *mut u32,
    output: *mut vk::SparseImageFormatProperties,
) {
    let Some(card) = Card::find(physical) else {
        return;
    };
    let emulation = card.emulation();
    // SAFETY: valid according to the application.
    unsafe {
        if emulation.is_some_and(|emulation| emulation.kind(format).is_some()) {
            *count = 0;
            return;
        }
        let query =
            (card.instance.raw.fp_v1_0()).get_physical_device_sparse_image_format_properties;
        query(
            physical, format, kind, samples, usage, tiling, count, output,
        );
    }
}

unsafe extern "system" fn get_sparse_properties2(
    physical: vk::PhysicalDevice,
    info: *const vk::PhysicalDeviceSparseImageFormatInfo2<'_>,
    count: *mut u32,
    output: *mut vk::SparseImageFormatProperties2<'_>,
) {
    let Some(card) = Card::find(physical) else {
        return;
    };
    let emulation = card.emulation();
    // SAFETY: the type is that of both names; the rest is valid according to the
    // application.
    unsafe {
        let format = (*info).format;
        if emulation.is_some_and(|emulation| emulation.kind(format).is_some()) {
            *count = 0;
            return;
        }
        let query = card
            .instance
            .function::<vk::PFN_vkGetPhysicalDeviceSparseImageFormatProperties2>(&[
                c"vkGetPhysicalDeviceSparseImageFormatProperties2",
                c"vkGetPhysicalDeviceSparseImageFormatProperties2KHR",
            ]);
        if let Some(query) = query {
            query(physical, info, count, output);
        }
    }
}

/// Hides the queues that copy without computing. Returns whether to ask the driver, which
/// writes no more than `count`.
///
/// # Safety
/// `count` must be valid.
unsafe fn hide_families<T>(emulation: Option<&Emulation>, count: *mut u32, output: *mut T) -> bool {
    let Some(emulation) = emulation else {
        return true;
    };
    // SAFETY: according to the caller.
    unsafe {
        if output.is_null() {
            *count = emulation.families;
            return false;
        }
        *count = (*count).min(emulation.families);
    }
    true
}

unsafe extern "system" fn get_families(
    physical: vk::PhysicalDevice,
    count: *mut u32,
    output: *mut vk::QueueFamilyProperties,
) {
    let Some(card) = Card::find(physical) else {
        return;
    };
    // SAFETY: valid according to the application.
    unsafe {
        let emulation = card.emulation();
        if hide_families(emulation, count, output) {
            let query = (card.instance.raw.fp_v1_0()).get_physical_device_queue_family_properties;
            query(physical, count, output);
        }
    }
}

unsafe extern "system" fn get_families2(
    physical: vk::PhysicalDevice,
    count: *mut u32,
    output: *mut vk::QueueFamilyProperties2<'_>,
) {
    let Some(card) = Card::find(physical) else {
        return;
    };
    // SAFETY: the type is that of both names; the rest is valid according to the
    // application.
    unsafe {
        let emulation = card.emulation();
        let query = card
            .instance
            .function::<vk::PFN_vkGetPhysicalDeviceQueueFamilyProperties2>(&[
                c"vkGetPhysicalDeviceQueueFamilyProperties2",
                c"vkGetPhysicalDeviceQueueFamilyProperties2KHR",
            ]);
        if let (true, Some(query)) = (hide_families(emulation, count, output), query) {
            query(physical, count, output);
        }
    }
}

// Dispatch

/// Whether a device of this instance needs the functions below.
pub fn is_wanted(instance: &Arc<Instance>) -> bool {
    wanted().is_some()
        && PHYSICAL_DEVICES
            .keys(|owner| Arc::ptr_eq(owner, instance))
            .into_iter()
            .any(|physical| emulation(instance, vk::PhysicalDevice::from_raw(physical)).is_some())
}

/// The functions of a device that decodes textures.
pub fn intercept_device(name: &[u8]) -> Option<Function> {
    Some(match name {
        b"vkCreateImage" => erase!(create_image, vk::PFN_vkCreateImage),
        b"vkDestroyImage" => erase!(destroy_image, vk::PFN_vkDestroyImage),
        b"vkCreateImageView" => erase!(create_image_view, vk::PFN_vkCreateImageView),
        b"vkGetDeviceImageMemoryRequirements" | b"vkGetDeviceImageMemoryRequirementsKHR" => {
            erase!(get_image_needs, ImageNeeds)
        }
        b"vkGetDeviceImageSparseMemoryRequirements"
        | b"vkGetDeviceImageSparseMemoryRequirementsKHR" => erase!(get_sparse_needs, SparseNeeds),
        b"vkAllocateCommandBuffers" => {
            erase!(allocate_commands, vk::PFN_vkAllocateCommandBuffers)
        }
        b"vkFreeCommandBuffers" => erase!(free_commands, vk::PFN_vkFreeCommandBuffers),
        b"vkResetCommandPool" => erase!(reset_pool, vk::PFN_vkResetCommandPool),
        b"vkDestroyCommandPool" => erase!(destroy_pool, vk::PFN_vkDestroyCommandPool),
        b"vkBeginCommandBuffer" => erase!(begin_commands, vk::PFN_vkBeginCommandBuffer),
        b"vkResetCommandBuffer" => erase!(reset_commands, vk::PFN_vkResetCommandBuffer),
        b"vkCmdBindPipeline" => erase!(bind_pipeline, vk::PFN_vkCmdBindPipeline),
        b"vkCmdCopyBufferToImage" => {
            erase!(copy_buffer_to_image, vk::PFN_vkCmdCopyBufferToImage)
        }
        b"vkCmdCopyBufferToImage2" | b"vkCmdCopyBufferToImage2KHR" => {
            erase!(copy_buffer_to_image2, CopyBuffer)
        }
        b"vkCmdCopyImage" => erase!(copy_image, vk::PFN_vkCmdCopyImage),
        b"vkCmdCopyImage2" | b"vkCmdCopyImage2KHR" => erase!(copy_image2, CopyImage),
        b"vkCmdCopyImageToBuffer" => {
            erase!(copy_image_to_buffer, vk::PFN_vkCmdCopyImageToBuffer)
        }
        b"vkCmdCopyImageToBuffer2" | b"vkCmdCopyImageToBuffer2KHR" => {
            erase!(copy_image_to_buffer2, Download)
        }
        _ => return None,
    })
}

/// The functions of the cards, while the player wants textures to be decoded.
pub fn intercept_instance(name: &[u8]) -> Option<Function> {
    wanted()?;
    Some(match name {
        b"vkGetPhysicalDeviceFeatures" => {
            erase!(get_features, vk::PFN_vkGetPhysicalDeviceFeatures)
        }
        b"vkGetPhysicalDeviceFormatProperties" => erase!(
            get_format_properties,
            vk::PFN_vkGetPhysicalDeviceFormatProperties
        ),
        b"vkGetPhysicalDeviceFormatProperties2" | b"vkGetPhysicalDeviceFormatProperties2KHR" => {
            erase!(
                get_format_properties2,
                vk::PFN_vkGetPhysicalDeviceFormatProperties2
            )
        }
        b"vkGetPhysicalDeviceImageFormatProperties" => erase!(
            get_image_format_properties,
            vk::PFN_vkGetPhysicalDeviceImageFormatProperties
        ),
        b"vkGetPhysicalDeviceImageFormatProperties2"
        | b"vkGetPhysicalDeviceImageFormatProperties2KHR" => erase!(
            get_image_format_properties2,
            vk::PFN_vkGetPhysicalDeviceImageFormatProperties2
        ),
        b"vkGetPhysicalDeviceSparseImageFormatProperties" => erase!(
            get_sparse_properties,
            vk::PFN_vkGetPhysicalDeviceSparseImageFormatProperties
        ),
        b"vkGetPhysicalDeviceSparseImageFormatProperties2"
        | b"vkGetPhysicalDeviceSparseImageFormatProperties2KHR" => erase!(
            get_sparse_properties2,
            vk::PFN_vkGetPhysicalDeviceSparseImageFormatProperties2
        ),
        b"vkGetPhysicalDeviceQueueFamilyProperties" => erase!(
            get_families,
            vk::PFN_vkGetPhysicalDeviceQueueFamilyProperties
        ),
        b"vkGetPhysicalDeviceQueueFamilyProperties2"
        | b"vkGetPhysicalDeviceQueueFamilyProperties2KHR" => erase!(
            get_families2,
            vk::PFN_vkGetPhysicalDeviceQueueFamilyProperties2
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    #[test]
    fn the_player_chooses() {
        assert_eq!(choice(Some("auto")), Some(Choice::Missing));
        assert_eq!(choice(Some("full")), Some(Choice::All));
        assert_eq!(choice(Some("partial")), Some(Choice::Newest));
        assert_eq!(choice(Some("none")), None);
        assert_eq!(choice(None), None);
    }

    #[test]
    fn only_replaced_formats_change() {
        let emulation = Emulation {
            replaced: Kind::FORMATS
                .map(|format| matches!(Kind::of(format), Some(Kind::Bc7 | Kind::Bc6))),
            is_complete: false,
            is_native: false,
            families: 1,
        };
        let same = vk::Format::BC1_RGBA_UNORM_BLOCK;
        assert_eq!(emulation.format(same), same);
        let changed = emulation.format(vk::Format::BC7_SRGB_BLOCK);
        assert_eq!(changed, vk::Format::R8G8B8A8_SRGB);
        let mut features = vk::PhysicalDeviceFeatures::default().texture_compression_bc(true);
        emulation.correct(&mut features);
        assert_eq!(features.texture_compression_bc, vk::FALSE);
    }

    #[test]
    fn features_are_replaced_in_the_chain() {
        let emulation = Emulation {
            replaced: [true; Kind::FORMATS.len()],
            is_complete: true,
            is_native: false,
            families: 1,
        };
        let core = vk::PhysicalDeviceFeatures::default()
            .texture_compression_bc(true)
            .sampler_anisotropy(true);
        let mut twelve = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
        let mut theirs = vk::PhysicalDeviceFeatures2::default()
            .features(core)
            .push_next(&mut twelve);
        let chain: *const c_void = ptr::from_mut(&mut theirs).cast_const().cast();
        let mut info = vk::DeviceCreateInfo::default();
        // SAFETY: the chain is valid, and everything lives until the end.
        unsafe {
            let without = chain::Without::new(chain, &FEATURES, |_| true).unwrap();
            info.p_next = without.head();
            let _own = Enabled::new(&emulation, chain, &mut info);
            let find = |kind| chain::find(info.p_next, kind);
            let features = find(FEATURES[0]).unwrap();
            let features = (*features.cast::<vk::PhysicalDeviceFeatures2<'_>>()).features;
            assert_eq!(features.texture_compression_bc, vk::FALSE);
            assert_eq!(features.sampler_anisotropy, vk::TRUE);
            let twelve =
                &*(find(FEATURES[1]).unwrap()).cast::<vk::PhysicalDeviceVulkan12Features<'_>>();
            assert_eq!(twelve.buffer_device_address, vk::TRUE);
            assert_eq!(twelve.timeline_semaphore, vk::TRUE);
            // Both would be an error.
            assert!(find(FEATURES[2]).is_none());
        }
        assert_eq!(theirs.features.texture_compression_bc, vk::TRUE);
    }
}

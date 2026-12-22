// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! A game presenting through the real compositor, with a fake graphics driver.
//! Fences are files, whose content tells which one arrived.
#![cfg(target_os = "linux")]

use ash::vk::{self, Handle};
use directec_compositor::scene::{Layer, SurfaceId};
use directec_compositor::server::{Frame, Image, Monitor, Presenter, Server};
use directec_vulkan::{install, vkGetDeviceProcAddr, vkGetInstanceProcAddr, Driver};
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

fn fence(content: &str) -> OwnedFd {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(content.as_bytes()).unwrap();
    file.into()
}

/// Copies of a file share its position, which fences do not have: every reader
/// starts from the beginning.
fn read(fence: OwnedFd) -> String {
    let mut content = [0; 32];
    let length = File::from(fence).read_at(&mut content, 0).unwrap();
    String::from_utf8(content[..length].to_vec()).unwrap()
}

// The driver

#[derive(Default)]
struct Calls {
    instance_extensions: Vec<String>,
    device_extensions: Vec<String>,
    device_chain: Vec<vk::StructureType>,
    /// Images, memory blocks and semaphores alive.
    objects: Vec<u64>,
    next: u64,
    /// Number of awaited semaphores, and the fence.
    submissions: Vec<(u32, u64)>,
    semaphores: Vec<String>,
    fences: Vec<String>,
}

static CALLS: Mutex<Option<Calls>> = Mutex::new(None);

fn calls<T>(read: impl FnOnce(&mut Calls) -> T) -> T {
    let mut calls = CALLS.lock().unwrap_or_else(|error| error.into_inner());
    read(calls.get_or_insert_with(Calls::default))
}

fn create() -> u64 {
    calls(|calls| {
        calls.next += 1;
        calls.objects.push(calls.next);
        calls.next
    })
}

fn destroy(object: u64) {
    calls(|calls| calls.objects.retain(|&other| other != object));
}

unsafe fn names(names: *const *const c_char, count: u32) -> Vec<String> {
    (0..count as usize)
        .map(|index| {
            // SAFETY: the loader gives as many names as it says.
            let name = unsafe { CStr::from_ptr(*names.add(index)) };
            name.to_str().unwrap().to_owned()
        })
        .collect()
}

unsafe fn list_extensions(
    names: &[&CStr],
    count: *mut u32,
    output: *mut vk::ExtensionProperties,
) -> vk::Result {
    // SAFETY: the loader follows the two calls idiom.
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
    // SAFETY: forwarded as is.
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
    // SAFETY: forwarded as is.
    unsafe { list_extensions(&names, count, output) }
}

unsafe extern "system" fn create_instance(
    info: *const vk::InstanceCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Instance,
) -> vk::Result {
    // SAFETY: the loader gives valid structures.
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
    // SAFETY: the loader forwards the valid pointers of the test.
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
    // SAFETY: the loader gives valid structures.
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
    // SAFETY: the loader gives valid structures.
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

unsafe fn kinds(mut head: *const c_void) -> Vec<vk::StructureType> {
    let mut kinds = Vec::new();
    // SAFETY: the chain is valid according to the caller.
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
    // SAFETY: the loader gives valid structures.
    unsafe {
        assert_eq!(
            kinds((*info).p_next),
            [vk::StructureType::EXTERNAL_MEMORY_IMAGE_CREATE_INFO]
        );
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
    // SAFETY: the loader gives a valid structure.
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
    // SAFETY: the loader gives valid structures.
    unsafe {
        let info = &*info;
        assert_eq!((info.allocation_size, info.memory_type_index), (4096, 2));
        let chain = kinds(info.p_next);
        assert!(chain.contains(&vk::StructureType::MEMORY_DEDICATED_ALLOCATE_INFO));
        assert!(chain.contains(&vk::StructureType::IMPORT_ANDROID_HARDWARE_BUFFER_INFO_ANDROID));
        *output = vk::DeviceMemory::from_raw(create());
    }
    vk::Result::SUCCESS
}

unsafe extern "system" fn free_memory(
    _: vk::Device,
    memory: vk::DeviceMemory,
    _: *const vk::AllocationCallbacks<'_>,
) {
    destroy(memory.as_raw());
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
    // SAFETY: the loader gives a valid pointer.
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

unsafe extern "system" fn queue_submit(
    _: vk::Queue,
    count: u32,
    submits: *const vk::SubmitInfo<'_>,
    fence: vk::Fence,
) -> vk::Result {
    assert_eq!(count, 1);
    // SAFETY: the loader gives valid structures.
    let waits = unsafe { (*submits).wait_semaphore_count };
    calls(|calls| calls.submissions.push((waits, fence.as_raw())));
    vk::Result::SUCCESS
}

unsafe extern "system" fn get_semaphore_fd(
    _: vk::Device,
    _: *const vk::SemaphoreGetFdInfoKHR<'_>,
    output: *mut c_int,
) -> vk::Result {
    // SAFETY: the loader gives a valid pointer.
    unsafe { *output = fence("rendered").into_raw_fd() };
    vk::Result::SUCCESS
}

fn imported(fd: c_int) -> String {
    if fd < 0 {
        return "signalled".into();
    }
    // SAFETY: importing takes the ownership of the descriptor.
    read(unsafe { OwnedFd::from_raw_fd(fd) })
}

unsafe extern "system" fn import_semaphore_fd(
    _: vk::Device,
    info: *const vk::ImportSemaphoreFdInfoKHR<'_>,
) -> vk::Result {
    // SAFETY: the loader gives a valid structure.
    let content = imported(unsafe { (*info).fd });
    calls(|calls| calls.semaphores.push(content));
    vk::Result::SUCCESS
}

unsafe extern "system" fn import_fence_fd(
    _: vk::Device,
    info: *const vk::ImportFenceFdInfoKHR<'_>,
) -> vk::Result {
    // SAFETY: the loader gives a valid structure.
    let content = imported(unsafe { (*info).fd });
    calls(|calls| calls.fences.push(content));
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

unsafe extern "system" fn driver_device_function(
    _: vk::Device,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    // SAFETY: the loader gives a valid string.
    let name = unsafe { CStr::from_ptr(name) };
    table! { name,
        b"vkDestroyDevice\0" => destroy_device, vk::PFN_vkDestroyDevice;
        b"vkCreateImage\0" => create_image, vk::PFN_vkCreateImage;
        b"vkDestroyImage\0" => destroy_image, vk::PFN_vkDestroyImage;
        b"vkAllocateMemory\0" => allocate_memory, vk::PFN_vkAllocateMemory;
        b"vkFreeMemory\0" => free_memory, vk::PFN_vkFreeMemory;
        b"vkBindImageMemory\0" => bind_image_memory, vk::PFN_vkBindImageMemory;
        b"vkCreateSemaphore\0" => create_semaphore, vk::PFN_vkCreateSemaphore;
        b"vkDestroySemaphore\0" => destroy_semaphore, vk::PFN_vkDestroySemaphore;
        b"vkQueueSubmit\0" => queue_submit, vk::PFN_vkQueueSubmit;
        b"vkGetSemaphoreFdKHR\0" => get_semaphore_fd, vk::PFN_vkGetSemaphoreFdKHR;
        b"vkImportSemaphoreFdKHR\0" => import_semaphore_fd, vk::PFN_vkImportSemaphoreFdKHR;
        b"vkImportFenceFdKHR\0" => import_fence_fd, vk::PFN_vkImportFenceFdKHR;
        b"vkGetAndroidHardwareBufferPropertiesANDROID\0" => get_buffer_properties,
            vk::PFN_vkGetAndroidHardwareBufferPropertiesANDROID;
    }
}

unsafe extern "system" fn driver_function(
    _: vk::Instance,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    // SAFETY: the loader gives a valid string.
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
        b"vkCreateDevice\0" => create_device, vk::PFN_vkCreateDevice;
        b"vkGetDeviceProcAddr\0" => driver_device_function, vk::PFN_vkGetDeviceProcAddr;
    }
}

// The compositor

#[derive(Default)]
struct Recorder {
    frames: Vec<Frame<u8>>,
}

impl Presenter for Recorder {
    type Hardware = u8;

    fn import(&mut self, socket: OwnedFd, _: (i32, i32)) -> Option<u8> {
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

type Command = Box<dyn FnOnce(&mut Server<Recorder>) + Send>;

/// The compositor, running in its own thread until it is dropped.
struct Session {
    commands: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

impl Session {
    fn new(socket: PathBuf) -> Self {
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
            }
        });
        is_ready.recv().unwrap();
        Self {
            commands: Some(commands),
            thread: Some(thread),
        }
    }

    fn run<T: Send + 'static>(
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

    /// Waits for the next frame.
    fn frame(&self) -> Frame<u8> {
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

    fn stop(&mut self) {
        self.commands = None;
        if let Some(thread) = self.thread.take() {
            thread.join().unwrap();
        }
    }
}

// The window, as Wine creates it

struct App;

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

struct Window {
    connection: Connection,
    surface: wl_surface::WlSurface,
    _toplevel: xdg_toplevel::XdgToplevel,
    _queue: EventQueue<App>,
}

impl Window {
    fn new(socket: PathBuf) -> Self {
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

// The game

/// Calls a function of the loader by its name.
macro_rules! call {
    ($get:expr, $handle:expr, $name:literal as $type:ty, $($argument:expr),* $(,)?) => {{
        // SAFETY: the type is that of the name, and the tests give valid arguments.
        #[allow(clippy::macro_metavars_in_unsafe)]
        unsafe {
            let function = $get($handle, $name.as_ptr()).expect("a known function");
            std::mem::transmute::<unsafe extern "system" fn(), $type>(function)($($argument),*)
        }
    }};
}

static SERIAL: Mutex<()> = Mutex::new(());

struct Game {
    // Dropped in this order.
    session: Session,
    window: Window,
    instance: vk::Instance,
    physical: vk::PhysicalDevice,
    device: vk::Device,
    surface: vk::SurfaceKHR,
    _directory: tempfile::TempDir,
    _serial: MutexGuard<'static, ()>,
}

impl Game {
    fn new() -> Self {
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
        let info = vk::DeviceCreateInfo::default()
            .enabled_extension_names(&names)
            .push_next(&mut wait)
            .push_next(&mut kept)
            .push_next(&mut id);
        // SAFETY: the chain was just built.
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
        // SAFETY: as above.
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

    fn swapchain(&self, mode: vk::PresentModeKHR, old: vk::SwapchainKHR) -> vk::SwapchainKHR {
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface)
            .min_image_count(3)
            .image_format(vk::Format::R8G8B8A8_UNORM)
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

    fn acquire(&self, swapchain: vk::SwapchainKHR, timeout: u64) -> Result<u32, vk::Result> {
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

    fn present(&self, swapchain: vk::SwapchainKHR, index: u32, id: u64) -> vk::Result {
        let (swapchains, indices, ids) = ([swapchain], [index], [id]);
        let (waits, fences) = ([vk::Semaphore::from_raw(79)], [vk::Fence::from_raw(80)]);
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

    fn wait(&self, swapchain: vk::SwapchainKHR, id: u64, timeout: Duration) -> vk::Result {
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

    fn destroy_swapchain(&self, swapchain: vk::SwapchainKHR) {
        call!(
            vkGetDeviceProcAddr,
            self.device,
            c"vkDestroySwapchainKHR" as vk::PFN_vkDestroySwapchainKHR,
            self.device,
            swapchain,
            ptr::null()
        );
    }

    /// Destroys everything and checks that the driver holds nothing any more.
    fn finish(self) {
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

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn window_functions_are_added_without_the_driver_knowing() {
    let game = Game::new();
    assert!(calls(|calls| calls.instance_extensions.is_empty()));
    let mut names = calls(|calls| calls.device_extensions.clone());
    names.sort();
    assert_eq!(
        names,
        [
            "VK_ANDROID_external_memory_android_hardware_buffer",
            "VK_EXT_queue_family_foreign",
            "VK_KHR_external_fence_fd",
            "VK_KHR_external_semaphore_fd",
        ]
    );
    assert_eq!(
        calls(|calls| calls.device_chain.clone()),
        [vk::StructureType::PHYSICAL_DEVICE_VULKAN_1_3_FEATURES]
    );

    let mut wait = vk::PhysicalDevicePresentWaitFeaturesKHR::default();
    let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut wait);
    call!(
        vkGetInstanceProcAddr,
        game.instance,
        c"vkGetPhysicalDeviceFeatures2" as vk::PFN_vkGetPhysicalDeviceFeatures2,
        game.physical,
        &mut features
    );
    assert_eq!(wait.present_wait, vk::TRUE);

    let mut formats = [vk::SurfaceFormatKHR::default(); 8];
    let mut count = 8;
    let result = call!(
        vkGetInstanceProcAddr,
        game.instance,
        c"vkGetPhysicalDeviceSurfaceFormatsKHR" as vk::PFN_vkGetPhysicalDeviceSurfaceFormatsKHR,
        game.physical,
        game.surface,
        &mut count,
        formats.as_mut_ptr()
    );
    assert_eq!(result, vk::Result::SUCCESS);
    // Android refuses two of them and the driver another one.
    let formats: Vec<_> = formats[..count as usize].iter().map(|f| f.format).collect();
    assert_eq!(
        formats,
        [vk::Format::R8G8B8A8_UNORM, vk::Format::R8G8B8A8_SRGB]
    );
    // SAFETY: valid instance and name.
    let unknown = unsafe { vkGetInstanceProcAddr(game.instance, c"vkCmdDraw".as_ptr()) };
    assert!(unknown.is_none());
    game.finish();
}

#[test]
fn frames_go_to_the_display_and_come_back() {
    let game = Game::new();
    let swapchain = game.swapchain(vk::PresentModeKHR::FIFO, vk::SwapchainKHR::null());
    let mut surface = 0;
    let mut times = Vec::new();
    for id in 1..=3 {
        let index = game.acquire(swapchain, u64::MAX).unwrap();
        assert_eq!(u64::from(index), id - 1);
        assert_eq!(game.present(swapchain, index, id), vk::Result::SUCCESS);
        let frame = game.session.frame();
        assert_eq!(u64::from(frame.commit), id);
        assert_eq!(read(frame.acquire.unwrap()), "rendered");
        times.push(frame.target_time.unwrap());
        surface = frame.surface;
    }
    // Each frame gets its own refresh period, of about 6.9 ms.
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] > 6_000_000));
    assert_eq!(
        calls(|calls| std::mem::take(&mut calls.semaphores)),
        ["signalled"; 3]
    );
    assert_eq!(calls(|calls| calls.submissions.clone()), [(1, 80); 3]);

    // Every image is held by the display.
    assert_eq!(game.acquire(swapchain, 0), Err(vk::Result::NOT_READY));
    assert_eq!(game.acquire(swapchain, 5_000_000), Err(vk::Result::TIMEOUT));
    calls(|calls| calls.fences.clear());
    game.session
        .run(move |server| server.retired(surface, Some(fence("scan-out"))));
    assert_eq!(game.acquire(swapchain, u64::MAX), Ok(0));
    // Both objects of the game follow the fence of the display.
    assert_eq!(calls(|calls| calls.semaphores.clone()), ["scan-out"]);
    assert_eq!(calls(|calls| calls.fences.clone()), ["scan-out"]);

    assert_eq!(
        game.wait(swapchain, 2, Duration::from_millis(5)),
        vk::Result::TIMEOUT
    );
    game.session
        .run(move |server| server.presented(surface, 2, 123_456_789));
    assert_eq!(game.wait(swapchain, 2, SECOND), vk::Result::SUCCESS);
    assert_eq!(game.wait(swapchain, 3, Duration::ZERO), vk::Result::TIMEOUT);
    game.destroy_swapchain(swapchain);
    game.finish();
}

#[test]
fn a_resized_game_replaces_its_swapchain() {
    let game = Game::new();
    let old = game.swapchain(vk::PresentModeKHR::FIFO, vk::SwapchainKHR::null());
    let index = game.acquire(old, u64::MAX).unwrap();
    assert_eq!(game.present(old, index, 0), vk::Result::SUCCESS);
    let first = game.session.frame();

    let new = game.swapchain(vk::PresentModeKHR::MAILBOX, old);
    assert_eq!(
        game.acquire(old, u64::MAX),
        Err(vk::Result::ERROR_OUT_OF_DATE_KHR)
    );
    game.destroy_swapchain(old);
    let index = game.acquire(new, u64::MAX).unwrap();
    assert_eq!(game.present(new, index, 0), vk::Result::SUCCESS);
    let second = game.session.frame();
    assert_eq!((first.commit, second.commit), (1, 2));
    assert_ne!(first.image, second.image);
    // Without vertical synchronisation, images are shown as soon as possible.
    assert!(second.target_time.is_none());
    // The image of the destroyed swapchain comes back to nobody.
    let surface = second.surface;
    game.session
        .run(move |server| server.retired(surface, None));
    assert!(game.acquire(new, 0).is_ok());
    game.destroy_swapchain(new);
    game.finish();
}

#[test]
fn the_limit_of_the_player_wins_over_the_mode_of_the_game() {
    let game = Game::new();
    // Read when the window is first used; other tests wait for the end of this one.
    std::env::set_var("DIRECTEC_FPS_CAP", "72");
    let swapchain = game.swapchain(vk::PresentModeKHR::IMMEDIATE, vk::SwapchainKHR::null());
    std::env::remove_var("DIRECTEC_FPS_CAP");
    let times: Vec<_> = (0..3)
        .map(|_| {
            let index = game.acquire(swapchain, u64::MAX).unwrap();
            assert_eq!(game.present(swapchain, index, 0), vk::Result::SUCCESS);
            game.session.frame().target_time.unwrap()
        })
        .collect();
    // Two refresh periods at 144 Hz last about 13.9 ms.
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] > 13_000_000));
    game.destroy_swapchain(swapchain);
    game.finish();
}

#[test]
fn the_limit_can_change_during_the_game() {
    let game = Game::new();
    let swapchain = game.swapchain(vk::PresentModeKHR::IMMEDIATE, vk::SwapchainKHR::null());
    let next = || {
        let index = game.acquire(swapchain, u64::MAX).unwrap();
        assert_eq!(game.present(swapchain, index, 0), vk::Result::SUCCESS);
        let frame = game.session.frame();
        let surface = frame.surface;
        game.session
            .run(move |server| server.retired(surface, None));
        frame.target_time
    };
    // The message crosses two threads: a few frames may still leave without it.
    let becomes = |is_limited: bool| (0..1000).any(|_| next().is_some() == is_limited);
    assert_eq!(next(), None);
    game.session.run(|server| server.limit_frame_rate(72));
    assert!(becomes(true));
    let times: Vec<_> = (0..3).map(|_| next().unwrap()).collect();
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] > 13_000_000));
    game.session.run(|server| server.limit_frame_rate(0));
    assert!(becomes(false));
    game.destroy_swapchain(swapchain);
    game.finish();
}

#[test]
fn a_dead_compositor_does_not_freeze_the_game() {
    let mut game = Game::new();
    let swapchain = game.swapchain(vk::PresentModeKHR::FIFO, vk::SwapchainKHR::null());
    for _ in 0..3 {
        let index = game.acquire(swapchain, u64::MAX).unwrap();
        assert_eq!(game.present(swapchain, index, 9), vk::Result::SUCCESS);
    }
    game.session.stop();
    assert_eq!(
        game.acquire(swapchain, u64::MAX),
        Err(vk::Result::ERROR_SURFACE_LOST_KHR)
    );
    assert_eq!(
        game.wait(swapchain, 9, Duration::from_secs(60)),
        vk::Result::ERROR_SURFACE_LOST_KHR
    );
    game.destroy_swapchain(swapchain);
    game.finish();
}

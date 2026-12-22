// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Opens the graphics driver.

use ash::vk;
use std::sync::OnceLock;

/// Entry points of a driver.
#[derive(Clone, Copy)]
pub struct Driver {
    pub get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr,
    pub create_instance: vk::PFN_vkCreateInstance,
    pub enumerate_instance_extension_properties: vk::PFN_vkEnumerateInstanceExtensionProperties,
}

static DRIVER: OnceLock<Option<Driver>> = OnceLock::new();

/// Uses `driver` instead of the one named by the environment. Only has an
/// effect before the first Vulkan call.
pub fn install(driver: Driver) {
    let _ = DRIVER.set(Some(driver));
}

/// The driver of this process, opened by the first call.
pub fn current() -> Option<&'static Driver> {
    DRIVER
        .get_or_init(|| match open() {
            Ok(driver) => Some(driver),
            Err(error) => {
                eprintln!("directec-vulkan: {error}");
                None
            }
        })
        .as_ref()
}

#[cfg(not(target_os = "android"))]
fn open() -> Result<Driver, String> {
    Err("graphics drivers are only opened on Android".into())
}

#[cfg(target_os = "android")]
fn open() -> Result<Driver, String> {
    match std::env::var("DIRECTEC_ICD") {
        Ok(path) if path != "system" => android::open(&path),
        _ => android::open("/system/lib64/libvulkan.so"),
    }
}

/// Interface of Android drivers. Declarations follow `hardware/hardware.h` and
/// `hardware/hwvulkan.h` of the Android Open Source Project.
#[cfg(target_os = "android")]
mod android {
    use super::Driver;
    use ash::vk;
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    use std::ptr;

    const MODULE_TAG: u32 = u32::from_be_bytes(*b"HWMT");
    const DEVICE_TAG: u32 = u32::from_be_bytes(*b"HWDT");

    #[repr(C)]
    struct Module {
        tag: u32,
        module_api_version: u16,
        hal_api_version: u16,
        id: *const c_char,
        name: *const c_char,
        author: *const c_char,
        methods: *const Methods,
        dso: *mut c_void,
        reserved: [u64; 25],
    }

    #[repr(C)]
    struct Methods {
        open: Option<
            unsafe extern "C" fn(*const Module, *const c_char, *mut *mut VulkanDevice) -> c_int,
        >,
    }

    /// `hwvulkan_device_t`, which starts with a `hw_device_t`.
    #[repr(C)]
    struct VulkanDevice {
        tag: u32,
        version: u32,
        module: *const Module,
        reserved: [u64; 12],
        close: Option<unsafe extern "C" fn(*mut VulkanDevice) -> c_int>,
        enumerate_instance_extension_properties:
            Option<vk::PFN_vkEnumerateInstanceExtensionProperties>,
        create_instance: Option<vk::PFN_vkCreateInstance>,
        get_instance_proc_addr: Option<vk::PFN_vkGetInstanceProcAddr>,
    }

    fn last_error() -> String {
        // SAFETY: the message is null or valid until the next `dl*` call of this
        // thread.
        let message = unsafe { libc::dlerror() };
        if message.is_null() {
            return "unknown error".into();
        }
        // SAFETY: not null, see above.
        unsafe { CStr::from_ptr(message) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn open(path: &str) -> Result<Driver, String> {
        let name = CString::new(path).map_err(|error| error.to_string())?;
        // SAFETY: the name is valid. The driver chosen by the player runs its
        // constructors, and stays loaded until the process ends.
        let library = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if library.is_null() {
            return Err(format!("cannot load {path}: {}", last_error()));
        }
        let symbol = |name: &CStr| {
            // SAFETY: the library is loaded and the name valid.
            unsafe { libc::dlsym(library, name.as_ptr()) }
        };
        let module = symbol(c"HMI").cast::<Module>().cast_const();
        if !module.is_null() {
            return open_module(module).map_err(|error| format!("{path}: {error}"));
        }
        // Drivers built like on Linux, then the loader of Android itself.
        for name in [c"vk_icdGetInstanceProcAddr", c"vkGetInstanceProcAddr"] {
            let address = symbol(name);
            if !address.is_null() {
                // SAFETY: both names designate a function of this type.
                let get = unsafe {
                    std::mem::transmute::<*mut c_void, vk::PFN_vkGetInstanceProcAddr>(address)
                };
                return from_proc_addr(get)
                    .ok_or_else(|| format!("{path} lacks the global Vulkan functions"));
            }
        }
        Err(format!("{path} is not a Vulkan driver"))
    }

    fn from_proc_addr(get: vk::PFN_vkGetInstanceProcAddr) -> Option<Driver> {
        // SAFETY: both functions may be queried without an instance, and have the
        // types given to them.
        unsafe {
            let create = get(vk::Instance::null(), c"vkCreateInstance".as_ptr())?;
            let enumerate = get(
                vk::Instance::null(),
                c"vkEnumerateInstanceExtensionProperties".as_ptr(),
            )?;
            Some(Driver {
                get_instance_proc_addr: get,
                create_instance: std::mem::transmute::<
                    unsafe extern "system" fn(),
                    vk::PFN_vkCreateInstance,
                >(create),
                enumerate_instance_extension_properties: std::mem::transmute::<
                    unsafe extern "system" fn(),
                    vk::PFN_vkEnumerateInstanceExtensionProperties,
                >(enumerate),
            })
        }
    }

    fn open_module(module: *const Module) -> Result<Driver, String> {
        // SAFETY: Android requires the symbol `HMI` to be this structure.
        let header = unsafe { &*module };
        if header.tag != MODULE_TAG || header.id.is_null() {
            return Err("not an Android hardware module".into());
        }
        // SAFETY: the tag was checked: the identifier is a valid string.
        if unsafe { CStr::from_ptr(header.id) } != c"vulkan" {
            return Err("not a graphics module".into());
        }
        // SAFETY: the tag was checked: the methods are null or valid.
        let open = unsafe { header.methods.as_ref() }.and_then(|methods| methods.open);
        let open = open.ok_or("the module cannot be opened")?;
        let mut device = ptr::null_mut();
        // SAFETY: called as documented by `hwvulkan.h`.
        let status = unsafe { open(module, c"vk0".as_ptr(), &mut device) };
        // SAFETY: on success, the driver returns a structure it never frees unless
        // it is closed, which this library does not do.
        let device = unsafe { device.as_ref() }
            .filter(|device| status == 0 && device.tag == DEVICE_TAG)
            .ok_or_else(|| format!("opening failed with status {status}"))?;
        match (
            device.get_instance_proc_addr,
            device.create_instance,
            device.enumerate_instance_extension_properties,
        ) {
            (
                Some(get_instance_proc_addr),
                Some(create_instance),
                Some(enumerate_instance_extension_properties),
            ) => Ok(Driver {
                get_instance_proc_addr,
                create_instance,
                enumerate_instance_extension_properties,
            }),
            _ => Err("the driver lacks entry points".into()),
        }
    }

    const _: () = {
        // Layouts of the 64-bit Android ABI.
        assert!(size_of::<Module>() == 248);
        assert!(std::mem::offset_of!(VulkanDevice, close) == 112);
        assert!(size_of::<VulkanDevice>() == 144);
    };
}

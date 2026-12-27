// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use ash::vk;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub struct Driver {
    pub get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr,
    pub create_instance: vk::PFN_vkCreateInstance,
    pub enumerate_instance_extension_properties: vk::PFN_vkEnumerateInstanceExtensionProperties,
}

static DRIVER: OnceLock<Option<Driver>> = OnceLock::new();

pub fn install(driver: Driver) {
    let _ = DRIVER.set(Some(driver));
}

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

#[cfg(not(any(target_os = "android", directec_guest)))]
fn open() -> Result<Driver, String> {
    Err("graphics drivers are only opened on Android".into())
}

#[cfg(any(target_os = "android", directec_guest))]
fn open() -> Result<Driver, String> {
    #[cfg(target_os = "android")]
    crate::caches::tell_the_driver();
    match std::env::var("DIRECTEC_ICD") {
        Ok(path) if path != "system" => android::open(&path),
        _ => android::open("/system/lib64/libvulkan.so"),
    }
}

#[cfg(any(target_os = "android", directec_guest))]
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

    #[cfg(not(target_os = "android"))]
    use super::guest::{open_library, reach, symbol_of, through};

    #[cfg(target_os = "android")]
    unsafe fn reach<T>(address: *mut T) -> *mut T {
        address
    }

    #[cfg(target_os = "android")]
    fn through(driver: Driver) -> Driver {
        driver
    }

    #[cfg(target_os = "android")]
    fn open_library(name: &CStr) -> Result<*mut c_void, String> {
        let library = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if library.is_null() {
            return Err(last_error());
        }
        Ok(library)
    }

    #[cfg(target_os = "android")]
    fn symbol_of(library: *mut c_void, name: &CStr) -> *mut c_void {
        unsafe { libc::dlsym(library, name.as_ptr()) }
    }

    #[cfg(target_os = "android")]
    fn last_error() -> String {
        let message = unsafe { libc::dlerror() };
        if message.is_null() {
            return "unknown error".into();
        }
        unsafe { CStr::from_ptr(message) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn open(path: &str) -> Result<Driver, String> {
        let name = CString::new(path).map_err(|error| error.to_string())?;
        let library =
            open_library(&name).map_err(|error| format!("cannot load {path}: {error}"))?;
        let symbol = |name: &CStr| symbol_of(library, name);
        let module = symbol(c"HMI").cast::<Module>().cast_const();
        if !module.is_null() {
            return open_module(module).map_err(|error| format!("{path}: {error}"));
        }
        for name in [c"vk_icdGetInstanceProcAddr", c"vkGetInstanceProcAddr"] {
            let address = symbol(name);
            if !address.is_null() {
                let get = unsafe {
                    std::mem::transmute::<*mut c_void, vk::PFN_vkGetInstanceProcAddr>(reach(
                        address,
                    ))
                };
                return from_proc_addr(get)
                    .map(through)
                    .ok_or_else(|| format!("{path} lacks the global Vulkan functions"));
            }
        }
        Err(format!("{path} is not a Vulkan driver"))
    }

    fn from_proc_addr(get: vk::PFN_vkGetInstanceProcAddr) -> Option<Driver> {
        unsafe {
            let create = get(vk::Instance::null(), c"vkCreateInstance".as_ptr())?;
            reach(create as *mut c_void);
            let enumerate = get(
                vk::Instance::null(),
                c"vkEnumerateInstanceExtensionProperties".as_ptr(),
            )?;
            reach(enumerate as *mut c_void);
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
        let header = unsafe { &*module };
        if header.tag != MODULE_TAG || header.id.is_null() {
            return Err("not an Android hardware module".into());
        }
        if unsafe { CStr::from_ptr(header.id) } != c"vulkan" {
            return Err("not a graphics module".into());
        }
        let open = unsafe { header.methods.as_ref() }.and_then(|methods| methods.open);
        let open = open.ok_or("the module cannot be opened")?;
        unsafe { reach(open as *mut c_void) };
        let mut device = ptr::null_mut();
        let status = unsafe { open(module, c"vk0".as_ptr(), &mut device) };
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
            ) => {
                for function in [
                    get_instance_proc_addr as *mut c_void,
                    create_instance as *mut c_void,
                    enumerate_instance_extension_properties as *mut c_void,
                ] {
                    unsafe { reach(function) };
                }
                Ok(through(Driver {
                    get_instance_proc_addr,
                    create_instance,
                    enumerate_instance_extension_properties,
                }))
            }
            _ => Err("the driver lacks entry points".into()),
        }
    }

    const _: () = {
        assert!(size_of::<Module>() == 248);
        assert!(std::mem::offset_of!(VulkanDevice, close) == 112);
        assert!(size_of::<VulkanDevice>() == 144);
    };
}

#[cfg(all(directec_guest, not(target_os = "android")))]
mod guest {
    use super::Driver;
    use ash::vk;
    pub use directec_passage::reach;
    use directec_passage::Library;
    use std::collections::HashSet;
    use std::ffi::{c_char, c_void, CStr};
    use std::sync::{Mutex, OnceLock, PoisonError};

    static INSTANCE: OnceLock<vk::PFN_vkGetInstanceProcAddr> = OnceLock::new();
    static DEVICE: OnceLock<vk::PFN_vkGetDeviceProcAddr> = OnceLock::new();
    static LIBRARY: OnceLock<Library> = OnceLock::new();

    pub fn open_library(name: &CStr) -> Result<*mut c_void, String> {
        let library = Library::open(name)?;
        let _ = LIBRARY.set(library);
        Ok(std::ptr::dangling_mut())
    }

    pub fn symbol_of(_: *mut c_void, name: &CStr) -> *mut c_void {
        LIBRARY
            .get()
            .map_or(std::ptr::null_mut(), |library| library.symbol(name))
    }

    fn made_callable(function: vk::PFN_vkVoidFunction) -> vk::PFN_vkVoidFunction {
        static DONE: Mutex<Option<HashSet<usize>>> = Mutex::new(None);
        let address = function? as *mut c_void;
        let mut done = DONE.lock().unwrap_or_else(PoisonError::into_inner);
        if done
            .get_or_insert_with(HashSet::new)
            .insert(address as usize)
        {
            unsafe { reach(address) };
        }
        function
    }

    unsafe extern "system" fn of_instance(
        instance: vk::Instance,
        name: *const c_char,
    ) -> vk::PFN_vkVoidFunction {
        let function = made_callable(unsafe { INSTANCE.get()?(instance, name) })?;
        if unsafe { CStr::from_ptr(name) } != c"vkGetDeviceProcAddr" {
            return Some(function);
        }
        let _ = DEVICE.set(unsafe {
            std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkGetDeviceProcAddr>(
                function,
            )
        });
        let ours: vk::PFN_vkGetDeviceProcAddr = of_device;
        Some(unsafe {
            std::mem::transmute::<vk::PFN_vkGetDeviceProcAddr, unsafe extern "system" fn()>(ours)
        })
    }

    unsafe extern "system" fn of_device(
        device: vk::Device,
        name: *const c_char,
    ) -> vk::PFN_vkVoidFunction {
        made_callable(unsafe { DEVICE.get()?(device, name) })
    }

    pub fn through(driver: Driver) -> Driver {
        let _ = INSTANCE.set(driver.get_instance_proc_addr);
        Driver {
            get_instance_proc_addr: of_instance,
            ..driver
        }
    }
}

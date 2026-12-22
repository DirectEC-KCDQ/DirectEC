// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the phone is made of, as far as Android does not tell.

use ash::vk;
use serde::Serialize;
use std::ffi::CStr;

#[derive(Debug, Default, Serialize)]
pub struct Probe {
    page_size: u32,
    cpu_features: Vec<String>,
    /// Vulkan device of the system driver, empty without one.
    gpu: String,
    vulkan: String,
    bc_textures: bool,
}

pub fn probe() -> Probe {
    // SAFETY: no memory is involved.
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    let mut probe = Probe {
        page_size: u32::try_from(page_size).unwrap_or(0),
        cpu_features: cpu_features(),
        ..Probe::default()
    };
    // SAFETY: the instance created there is destroyed there.
    if let Some((properties, features)) = unsafe { graphics() } {
        let name = properties.device_name_as_c_str().unwrap_or(c"");
        probe.gpu = CStr::to_string_lossy(name).into_owned();
        let version = properties.api_version;
        probe.vulkan = format!(
            "{}.{}.{}",
            vk::api_version_major(version),
            vk::api_version_minor(version),
            vk::api_version_patch(version)
        );
        probe.bc_textures = features.texture_compression_bc == vk::TRUE;
    }
    probe
}

fn cpu_features() -> Vec<String> {
    let text = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let line = text.lines().find(|line| line.starts_with("Features"));
    line.and_then(|line| line.split_once(':'))
        .map(|(_, features)| features.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// # Safety
/// The system driver is trusted to follow the Vulkan specification.
unsafe fn graphics() -> Option<(vk::PhysicalDeviceProperties, vk::PhysicalDeviceFeatures)> {
    // SAFETY: the library comes with Android, the structures are valid, and the
    // instance is not used after its destruction.
    unsafe {
        let entry = ash::Entry::load().ok()?;
        let application = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
        let info = vk::InstanceCreateInfo::default().application_info(&application);
        let instance = entry.create_instance(&info, None).ok()?;
        let devices = instance.enumerate_physical_devices().unwrap_or_default();
        let found = devices.first().map(|&device| {
            (
                instance.get_physical_device_properties(device),
                instance.get_physical_device_features(device),
            )
        });
        instance.destroy_instance(None);
        found
    }
}

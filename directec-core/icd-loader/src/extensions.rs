// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Which extensions are ours, the driver's, or hidden.

use ash::vk;
use std::ffi::CStr;

pub type Extension = (&'static CStr, u32);

/// Colours other than sRGB may only be named to programs that ask for it.
pub const COLOUR_SPACES: &CStr = c"VK_EXT_swapchain_colorspace";

/// Added to those of the instance.
pub const INSTANCE: [Extension; 7] = [
    (c"VK_KHR_surface", 25),
    (c"VK_KHR_wayland_surface", 6),
    (c"VK_EXT_headless_surface", 1),
    (c"VK_KHR_get_surface_capabilities2", 1),
    (c"VK_EXT_surface_maintenance1", 1),
    (c"VK_KHR_surface_maintenance1", 1),
    (COLOUR_SPACES, 5),
];

/// Added to those of the device.
pub const DEVICE: [Extension; 6] = [
    (c"VK_KHR_swapchain", 70),
    (c"VK_KHR_swapchain_mutable_format", 1),
    (c"VK_EXT_swapchain_maintenance1", 1),
    (c"VK_KHR_swapchain_maintenance1", 1),
    (c"VK_KHR_present_id", 1),
    (c"VK_KHR_present_wait", 1),
];

/// Needed from the driver to share images and fences with the compositor.
pub const REQUIRED: [&CStr; 4] = [
    c"VK_ANDROID_external_memory_android_hardware_buffer",
    c"VK_EXT_queue_family_foreign",
    c"VK_KHR_external_fence_fd",
    c"VK_KHR_external_semaphore_fd",
];

/// Reserved to the loader of Android.
const HIDDEN: [&CStr; 1] = [c"VK_ANDROID_native_buffer"];

fn name(properties: &vk::ExtensionProperties) -> &CStr {
    properties.extension_name_as_c_str().unwrap_or_default()
}

/// What the application is told: the driver's extensions, then ours. Ours win
/// over homonyms, whose functions are intercepted anyway.
pub fn advertise(
    driver: &[vk::ExtensionProperties],
    ours: &[Extension],
) -> Vec<vk::ExtensionProperties> {
    let is_ours = |candidate: &CStr| ours.iter().any(|&(name, _)| name == candidate);
    let mut list: Vec<_> = driver
        .iter()
        .filter(|properties| !is_ours(name(properties)) && !HIDDEN.contains(&name(properties)))
        .copied()
        .collect();
    list.extend(ours.iter().map(|&(name, version)| {
        let mut properties = vk::ExtensionProperties::default().spec_version(version);
        for (to, from) in properties.extension_name.iter_mut().zip(name.to_bytes()) {
            *to = *from as _;
        }
        properties
    }));
    list
}

/// What the driver is asked: the extensions requested by the application
/// without ours, and with those we need.
pub fn forward<'a>(
    requested: &[&'a CStr],
    ours: &[Extension],
    needed: &[&'a CStr],
) -> Vec<&'a CStr> {
    let mut list: Vec<&CStr> = requested
        .iter()
        .copied()
        .filter(|name| !ours.iter().any(|(ours, _)| ours == name))
        .collect();
    for name in needed {
        if !list.contains(name) {
            list.push(name);
        }
    }
    list
}

/// Implements the calling convention of `vkEnumerate*`: without `output`, tells
/// the number of items; otherwise fills as many as fit.
///
/// # Safety
/// `count` must be valid, and `output` null or valid for `*count` items.
pub unsafe fn enumerate<T: Copy>(items: &[T], count: *mut u32, output: *mut T) -> vk::Result {
    let available = items.len() as u32;
    // SAFETY: valid according to the caller.
    unsafe {
        if output.is_null() {
            *count = available;
            return vk::Result::SUCCESS;
        }
        let written = available.min(*count);
        std::ptr::copy_nonoverlapping(items.as_ptr(), output, written as usize);
        *count = written;
        if written < available {
            vk::Result::INCOMPLETE
        } else {
            vk::Result::SUCCESS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn driver(names: &[&'static CStr]) -> Vec<vk::ExtensionProperties> {
        let list: Vec<_> = names.iter().map(|&name| (name, 9)).collect();
        advertise(&[], &list)
    }

    #[test]
    fn window_extensions_are_added_and_android_ones_hidden() {
        let list = advertise(
            &driver(&[
                c"VK_KHR_maintenance1",
                c"VK_ANDROID_native_buffer",
                c"VK_KHR_swapchain",
            ]),
            &DEVICE,
        );
        let names: Vec<_> = list.iter().map(name).collect();
        assert_eq!(names[0], c"VK_KHR_maintenance1");
        assert!(!names.contains(&c"VK_ANDROID_native_buffer"));
        let swapchains: Vec<_> = list
            .iter()
            .filter(|properties| name(properties) == c"VK_KHR_swapchain")
            .collect();
        assert_eq!(swapchains.len(), 1);
        assert_eq!(swapchains[0].spec_version, 70);
    }

    #[test]
    fn the_driver_never_hears_of_windows() {
        let list = forward(
            &[
                c"VK_KHR_swapchain",
                c"VK_KHR_external_fence_fd",
                c"VK_EXT_robustness2",
            ],
            &DEVICE,
            &REQUIRED,
        );
        assert_eq!(
            list,
            [
                c"VK_KHR_external_fence_fd",
                c"VK_EXT_robustness2",
                c"VK_ANDROID_external_memory_android_hardware_buffer",
                c"VK_EXT_queue_family_foreign",
                c"VK_KHR_external_semaphore_fd",
            ]
        );
    }

    #[test]
    fn enumeration_follows_the_two_calls_idiom() {
        let items = [1, 2, 3];
        let mut count = 0;
        let mut output = [0; 3];
        // SAFETY: every pointer is valid for the given count.
        unsafe {
            assert_eq!(
                enumerate(&items, &mut count, std::ptr::null_mut()),
                vk::Result::SUCCESS
            );
            assert_eq!(count, 3);
            count = 2;
            assert_eq!(
                enumerate(&items, &mut count, output.as_mut_ptr()),
                vk::Result::INCOMPLETE
            );
            assert_eq!((count, output), (2, [1, 2, 0]));
            count = 3;
            assert_eq!(
                enumerate(&items, &mut count, output.as_mut_ptr()),
                vk::Result::SUCCESS
            );
            assert_eq!((count, output), (3, [1, 2, 3]));
        }
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! "GPU Turbo": asks the driver of Qualcomm to stay at its highest frequency.
//!
//! `VK_QCOM_queue_perf_hint` is newer than `ash`. A hint lasts as long as its queue, so
//! nothing has to be undone after a game, even one that crashed.

use ash::vk::{self, Handle};
use std::ffi::{c_void, CStr};
use std::ptr;

pub const EXTENSION: &CStr = c"VK_QCOM_queue_perf_hint";
pub const SET_HINT: &CStr = c"vkQueueSetPerfHintQCOM";
const INFO: vk::StructureType = vk::StructureType::from_raw(1_000_302_000);
const FEATURES: vk::StructureType = vk::StructureType::from_raw(1_000_302_001);
const PROPERTIES: vk::StructureType = vk::StructureType::from_raw(1_000_302_002);
const FREQUENCY_MAX: i32 = 2;

/// `VkPerfHintInfoQCOM`.
#[repr(C)]
struct Hint {
    kind: vk::StructureType,
    next: *const c_void,
    hint: i32,
    scale: u32,
}

/// `VkPhysicalDeviceQueuePerfHintFeaturesQCOM`.
#[repr(C)]
pub struct Features {
    kind: vk::StructureType,
    next: *const c_void,
    enabled: vk::Bool32,
}

impl Features {
    pub fn before(next: *const c_void) -> Self {
        Self {
            kind: FEATURES,
            next,
            enabled: vk::TRUE,
        }
    }
}

/// `VkPhysicalDeviceQueuePerfHintPropertiesQCOM`.
#[repr(C)]
struct Properties {
    kind: vk::StructureType,
    next: *mut c_void,
    supported: vk::QueueFlags,
}

type SetHint = unsafe extern "system" fn(vk::Queue, *const Hint) -> vk::Result;

pub fn is_wanted() -> bool {
    std::env::var_os("DIRECTEC_GPU_TURBO").is_some_and(|value| value == "1")
}

/// Which kinds of queues take a hint.
///
/// # Safety
/// `physical` must be alive, `query` its function, and its driver have [`EXTENSION`].
pub unsafe fn supported_queues(
    query: vk::PFN_vkGetPhysicalDeviceProperties2,
    physical: vk::PhysicalDevice,
) -> vk::QueueFlags {
    let mut ours = Properties {
        kind: PROPERTIES,
        next: ptr::null_mut(),
        supported: vk::QueueFlags::empty(),
    };
    let mut properties = vk::PhysicalDeviceProperties2 {
        p_next: ptr::from_mut(&mut ours).cast(),
        ..Default::default()
    };
    // SAFETY: according to the caller; the chain is valid.
    unsafe { query(physical, &mut properties) };
    ours.supported
}

/// Families and indices of the queues to ask, among those an application creates.
fn queues(
    families: &[vk::QueueFamilyProperties],
    supported: vk::QueueFlags,
    created: &[vk::DeviceQueueCreateInfo<'_>],
) -> Vec<(u32, u32)> {
    created
        .iter()
        // The others are only found by another function, with their flags.
        .filter(|info| info.flags.is_empty())
        .filter(|info| {
            families
                .get(info.queue_family_index as usize)
                .is_some_and(|family| family.queue_flags.intersects(supported))
        })
        .flat_map(|info| (0..info.queue_count).map(|index| (info.queue_family_index, index)))
        .collect()
}

/// Asks for the highest frequency on every queue. Returns how many accepted.
///
/// # Safety
/// `device` must have just been created with [`Features`] and the queues of `created`,
/// and `function` be its [`SET_HINT`].
pub unsafe fn start(
    device: &ash::Device,
    function: vk::PFN_vkVoidFunction,
    families: &[vk::QueueFamilyProperties],
    supported: vk::QueueFlags,
    created: &[vk::DeviceQueueCreateInfo<'_>],
) -> usize {
    // SAFETY: the type is that of the function, according to the caller.
    let Some(set) =
        (unsafe { std::mem::transmute::<vk::PFN_vkVoidFunction, Option<SetHint>>(function) })
    else {
        return 0;
    };
    let hint = Hint {
        kind: INFO,
        next: ptr::null(),
        hint: FREQUENCY_MAX,
        scale: 0,
    };
    queues(families, supported, created)
        .into_iter()
        .filter(|&(family, index)| {
            // SAFETY: the queue was created with the device, and nobody else has it yet.
            unsafe {
                let queue = device.get_device_queue(family, index);
                !queue.is_null() && set(queue, &hint) == vk::Result::SUCCESS
            }
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_queues_that_take_a_hint_are_asked() {
        let family = |flags| vk::QueueFamilyProperties {
            queue_flags: flags,
            ..Default::default()
        };
        let families = [
            family(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE),
            family(vk::QueueFlags::SPARSE_BINDING),
        ];
        let priorities = [1.0; 2];
        let create = |family| {
            vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priorities)
        };
        let hidden = create(0).flags(vk::DeviceQueueCreateFlags::PROTECTED);
        let created = [create(0), create(1), hidden, create(7)];
        let found = queues(&families, vk::QueueFlags::GRAPHICS, &created);
        assert_eq!(found, [(0, 0), (0, 1)]);
    }

    /// Sizes of `vulkan_core.h` on 64 bits.
    #[test]
    fn structures_are_those_of_vulkan() {
        assert_eq!(size_of::<Hint>(), 24);
        assert_eq!(size_of::<Features>(), 24);
        assert_eq!(size_of::<Properties>(), 24);
    }
}

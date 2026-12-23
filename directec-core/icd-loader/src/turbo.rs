// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use ash::vk::{self, Handle};
use std::ffi::{c_void, CStr};
use std::ptr;

pub const EXTENSION: &CStr = c"VK_QCOM_queue_perf_hint";
pub const SET_HINT: &CStr = c"vkQueueSetPerfHintQCOM";
const INFO: vk::StructureType = vk::StructureType::from_raw(1_000_302_000);
const FEATURES: vk::StructureType = vk::StructureType::from_raw(1_000_302_001);
const PROPERTIES: vk::StructureType = vk::StructureType::from_raw(1_000_302_002);
const FREQUENCY_MAX: i32 = 2;

#[repr(C)]
struct Hint {
    kind: vk::StructureType,
    next: *const c_void,
    hint: i32,
    scale: u32,
}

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
    unsafe { query(physical, &mut properties) };
    ours.supported
}

fn queues(
    families: &[vk::QueueFamilyProperties],
    supported: vk::QueueFlags,
    created: &[vk::DeviceQueueCreateInfo<'_>],
) -> Vec<(u32, u32)> {
    created
        .iter()
        .filter(|info| info.flags.is_empty())
        .filter(|info| {
            families
                .get(info.queue_family_index as usize)
                .is_some_and(|family| family.queue_flags.intersects(supported))
        })
        .flat_map(|info| (0..info.queue_count).map(|index| (info.queue_family_index, index)))
        .collect()
}

pub unsafe fn start(
    device: &ash::Device,
    function: vk::PFN_vkVoidFunction,
    families: &[vk::QueueFamilyProperties],
    supported: vk::QueueFlags,
    created: &[vk::DeviceQueueCreateInfo<'_>],
) -> usize {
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
        .filter(|&(family, index)| unsafe {
            let queue = device.get_device_queue(family, index);
            !queue.is_null() && set(queue, &hint) == vk::Result::SUCCESS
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

    #[test]
    fn structures_are_those_of_vulkan() {
        assert_eq!(size_of::<Hint>(), 24);
        assert_eq!(size_of::<Features>(), 24);
        assert_eq!(size_of::<Properties>(), 24);
    }
}

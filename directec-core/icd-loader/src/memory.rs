// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The amount of video memory announced to games.

use ash::vk;

/// Reads the limit chosen by the player, in mebibytes.
pub fn limit_from(value: Option<&str>) -> Option<u64> {
    let mebibytes: u64 = value?.trim().parse().ok()?;
    (mebibytes > 0)
        .then(|| mebibytes.checked_mul(1 << 20))
        .flatten()
}

/// Lowers the size of the heaps local to the device. Never raises them: a game
/// believing in memory that does not exist would crash.
pub fn clamp_heaps(properties: &mut vk::PhysicalDeviceMemoryProperties, limit: Option<u64>) {
    let Some(limit) = limit else { return };
    let count = (properties.memory_heap_count as usize).min(properties.memory_heaps.len());
    for heap in &mut properties.memory_heaps[..count] {
        if heap.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL) {
            heap.size = heap.size.min(limit);
        }
    }
}

/// Same for the budget reported by `VK_EXT_memory_budget`.
pub fn clamp_budget(
    budget: &mut vk::PhysicalDeviceMemoryBudgetPropertiesEXT<'_>,
    properties: &vk::PhysicalDeviceMemoryProperties,
    limit: Option<u64>,
) {
    let Some(limit) = limit else { return };
    let count = (properties.memory_heap_count as usize).min(properties.memory_heaps.len());
    for (heap, available) in properties.memory_heaps[..count]
        .iter()
        .zip(&mut budget.heap_budget)
    {
        if heap.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL) {
            *available = (*available).min(limit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    fn properties() -> vk::PhysicalDeviceMemoryProperties {
        let mut properties = vk::PhysicalDeviceMemoryProperties {
            memory_heap_count: 2,
            ..Default::default()
        };
        properties.memory_heaps[0] = vk::MemoryHeap {
            size: 18 * GIB,
            flags: vk::MemoryHeapFlags::DEVICE_LOCAL,
        };
        properties.memory_heaps[1].size = 20 * GIB;
        properties
    }

    #[test]
    fn only_video_memory_is_limited() {
        let mut memory = properties();
        clamp_heaps(&mut memory, limit_from(Some("8192")));
        assert_eq!(memory.memory_heaps[0].size, 8 * GIB);
        assert_eq!(memory.memory_heaps[1].size, 20 * GIB);

        let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        budget.heap_budget[0] = 15 * GIB;
        budget.heap_budget[1] = 15 * GIB;
        clamp_budget(&mut budget, &memory, Some(8 * GIB));
        assert_eq!(budget.heap_budget[..2], [8 * GIB, 15 * GIB]);
    }

    #[test]
    fn memory_is_never_invented() {
        let mut memory = properties();
        clamp_heaps(&mut memory, Some(64 * GIB));
        assert_eq!(memory.memory_heaps[0].size, 18 * GIB);
        clamp_heaps(&mut memory, None);
        assert_eq!(memory.memory_heaps[0].size, 18 * GIB);
    }

    #[test]
    fn nonsense_means_no_limit() {
        for value in [
            None,
            Some(""),
            Some("0"),
            Some("-4"),
            Some("99999999999999999"),
        ] {
            assert_eq!(limit_from(value), None);
        }
        assert_eq!(limit_from(Some(" 2048 ")), Some(2 * GIB));
    }
}

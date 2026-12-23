// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The video memory announced to games.

use ash::vk;

/// Reads the limit chosen by the player, in mebibytes.
pub fn limit_from(value: Option<&str>) -> Option<u64> {
    let mebibytes: u64 = value?.trim().parse().ok()?;
    (mebibytes > 0)
        .then(|| mebibytes.checked_mul(1 << 20))
        .flatten()
}

/// Half of the memory of the phone, when the player chose nothing.
///
/// Video memory and memory are the same on a phone. A driver announces nearly all of it as
/// video memory: a game then counts it twice, fills both, and Android ends it.
pub fn automatic(meminfo: &str) -> Option<u64> {
    const PAIR: u64 = 2 << 30;
    let line = (meminfo.lines()).find_map(|line| line.strip_prefix("MemTotal:"))?;
    let kibibytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    // The kernel keeps a part for itself: 24 GB are shown as 23 and a bit.
    let sold = kibibytes
        .checked_mul(1024)?
        .div_ceil(PAIR)
        .checked_mul(PAIR)?;
    (sold > 0).then_some(sold / 2)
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

/// Only announces the access of the processor for the cached types, wherever a
/// type has a cached equivalent.
///
/// The other types are made for processors that gather their writes before sending
/// them. The writes of an x86 program must stay in order: each one would travel
/// alone. The memory keeps its place, so that the numbers of the types stay right.
pub fn prefer_cached(properties: &mut vk::PhysicalDeviceMemoryProperties) {
    use vk::MemoryPropertyFlags as Flags;
    let host = Flags::HOST_VISIBLE | Flags::HOST_COHERENT;
    let count = (properties.memory_type_count as usize).min(properties.memory_types.len());
    let types = &mut properties.memory_types[..count];
    for index in 0..count {
        let vk::MemoryType {
            property_flags: flags,
            heap_index: heap,
        } = types[index];
        let has_equivalent = types.iter().any(|other| {
            other.heap_index == heap && other.property_flags == flags | Flags::HOST_CACHED
        });
        if flags.contains(host) && !flags.contains(Flags::HOST_CACHED) && has_equivalent {
            types[index].property_flags = flags & !host;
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

    /// Types with these flags, all in the heap 0 but the last one.
    fn types(flags: &[vk::MemoryPropertyFlags]) -> vk::PhysicalDeviceMemoryProperties {
        let mut memory = vk::PhysicalDeviceMemoryProperties {
            memory_type_count: flags.len() as u32,
            ..Default::default()
        };
        for (kind, &flags) in memory.memory_types.iter_mut().zip(flags) {
            kind.property_flags = flags;
        }
        memory.memory_types[flags.len() - 1].heap_index = 1;
        memory
    }

    #[test]
    fn the_processor_only_sees_cached_memory_where_there_is_some() {
        use vk::MemoryPropertyFlags as Flags;
        let local = Flags::DEVICE_LOCAL;
        let cached = local | Flags::HOST_VISIBLE | Flags::HOST_CACHED;
        let uncached = local | Flags::HOST_VISIBLE | Flags::HOST_COHERENT;
        let both = uncached | Flags::HOST_CACHED;
        // Those of an Adreno 840, then one alone in its heap.
        let mut memory = types(&[local, cached, uncached, uncached, both, both, uncached]);
        prefer_cached(&mut memory);
        let flags: Vec<_> = memory.memory_types[..7]
            .iter()
            .map(|kind| kind.property_flags)
            .collect();
        assert_eq!(flags, [local, cached, local, local, both, both, uncached]);
    }

    #[test]
    fn uncached_memory_stays_when_it_is_the_only_one() {
        use vk::MemoryPropertyFlags as Flags;
        let uncached = Flags::HOST_VISIBLE | Flags::HOST_COHERENT;
        // Cached memory that must be synchronised by hand does not replace it.
        let by_hand = Flags::HOST_VISIBLE | Flags::HOST_CACHED;
        let mut memory = types(&[uncached, by_hand, Flags::empty()]);
        prefer_cached(&mut memory);
        assert_eq!(memory.memory_types[0].property_flags, uncached);
        assert_eq!(memory.memory_types[1].property_flags, by_hand);
    }

    #[test]
    fn half_of_the_phone_is_for_images() {
        for (kibibytes, gibibytes) in [
            (24_300_000, 12),
            (15_600_000, 8),
            (7_600_000, 4),
            (5_600_000, 3),
        ] {
            let meminfo = format!("MemTotal:       {kibibytes} kB\nMemFree:          100000 kB\n");
            assert_eq!(automatic(&meminfo), Some(gibibytes * GIB), "{kibibytes}");
        }
        for nonsense in ["", "MemTotal: 0 kB", "MemTotal: 12", "MemFree: 24300000 kB"] {
            assert_eq!(automatic(nonsense), None, "{nonsense}");
        }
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

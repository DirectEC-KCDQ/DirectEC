// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Graphics {
    pub is_mesa: bool,
    pub is_turnip: bool,
    pub has_one_queue: bool,
}

type Group = &'static [(&'static str, &'static str)];

const WAITING: Group = &[("WINEFSYNC", "1"), ("WINEESYNC", "1")];

const PRESENTATION: Group = &[("MESA_VK_WSI_PRESENT_MODE", "mailbox")];

const MESA_CACHE: Group = &[
    ("MESA_SHADER_CACHE_DISABLE", "false"),
    ("MESA_DISK_CACHE_SINGLE_FILE", "1"),
];

const MESA_VULKAN: Group = &[("MESA_VK_ENABLE_SUBMIT_THREAD", "true")];

const ZINK: Group = &[
    ("MESA_LOADER_DRIVER_OVERRIDE", "zink"),
    ("mesa_glthread", "true"),
    ("ZINK_DEBUG", "compact"),
    ("ZINK_DESCRIPTORS", "lazy"),
];

const TURNIP: Group = &[("DXVK_CONFIG", "dxvk.tilerMode = False")];

const AHEAD: Group = &[("VKD3D_SWAPCHAIN_LATENCY_FRAMES", "2")];

const ONE_QUEUE: Group = &[("VKD3D_CONFIG", "no_staggered_submit")];

pub fn for_phone(graphics: Graphics) -> impl Iterator<Item = (&'static str, &'static str)> {
    let Graphics {
        is_mesa,
        is_turnip,
        has_one_queue,
    } = graphics;
    let groups = [
        (WAITING, true),
        (PRESENTATION, true),
        (MESA_CACHE, is_mesa),
        (MESA_VULKAN, is_mesa),
        (ZINK, true),
        (TURNIP, is_turnip),
        (AHEAD, true),
        (ONE_QUEUE, has_one_queue),
    ];
    groups
        .into_iter()
        .filter(|&(_, suits)| suits)
        .flat_map(|(group, _)| group.iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn variables(is_mesa: bool, has_one_queue: bool) -> BTreeMap<&'static str, &'static str> {
        for_phone(Graphics {
            is_mesa,
            is_turnip: is_mesa && has_one_queue,
            has_one_queue,
        })
        .collect()
    }

    #[test]
    fn a_driver_only_gets_what_it_reads() {
        let (turnip, own) = (variables(true, true), variables(false, true));
        assert_eq!(turnip["MESA_DISK_CACHE_SINGLE_FILE"], "1");
        assert_eq!(turnip["MESA_VK_ENABLE_SUBMIT_THREAD"], "true");
        assert!(!own.keys().any(|name| name.contains("CACHE")));
        assert!(!own.contains_key("MESA_VK_ENABLE_SUBMIT_THREAD"));
        assert_eq!(turnip["DXVK_CONFIG"], "dxvk.tilerMode = False");
        assert!(!own.contains_key("DXVK_CONFIG"));
    }

    #[test]
    fn submissions_are_only_held_back_for_several_queues() {
        assert_eq!(variables(true, true)["VKD3D_CONFIG"], "no_staggered_submit");
        assert!(!variables(true, false).contains_key("VKD3D_CONFIG"));
    }

    #[test]
    fn every_phone_waits_and_shows_images_the_same_way() {
        for phone in [variables(true, true), variables(false, false)] {
            assert_eq!((phone["WINEFSYNC"], phone["WINEESYNC"]), ("1", "1"));
            assert_eq!(phone["MESA_VK_WSI_PRESENT_MODE"], "mailbox");
            assert_eq!(phone["MESA_LOADER_DRIVER_OVERRIDE"], "zink");
        }
    }
}

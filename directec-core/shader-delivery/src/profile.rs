// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The graphics processor and the driver recipes were compiled with.

use serde::{Deserialize, Serialize};

/// What the Vulkan loader writes next to the recipes, one `name=value` per line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Device {
    pub gpu: String,
    vendor: u32,
    driver_id: u32,
    driver_info: String,
    driver_version: u32,
    /// Changes with every version of the driver: what it compiled is only for itself.
    pub cache: String,
    /// Name of the process of the game, after which the loader names its cache.
    pub program: String,
}

/// Recipes are shared between phones of the same profile.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Profile {
    /// As `adreno-8xx`.
    pub family: String,
    /// As `turnip-26.3.3`.
    pub driver: String,
}

impl std::fmt::Display for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.family, self.driver)
    }
}

const QUALCOMM: u32 = 0x5143;
/// From `VkDriverId`.
const DRIVERS: [(u32, &str); 9] = [
    (3, "radv"),
    (7, "imagination"),
    (8, "qualcomm"),
    (9, "arm"),
    (13, "llvmpipe"),
    (18, "turnip"),
    (20, "panvk"),
    (21, "samsung"),
    (25, "imagination-mesa"),
];

/// Lowercase words separated by single dashes.
fn slug(text: &str, longest: usize) -> String {
    let mut result = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '.' {
            result.push(c.to_ascii_lowercase());
        } else if !result.is_empty() && !result.ends_with('-') {
            result.push('-');
        }
        if result.len() == longest {
            break;
        }
    }
    let result = result.trim_end_matches(['-', '.']).trim_start_matches('.');
    if result.is_empty() {
        "unknown".into()
    } else {
        result.into()
    }
}

impl Device {
    pub fn parse(text: &str) -> Self {
        let mut device = Self::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let number = || value.parse().unwrap_or_default();
            match name {
                "gpu" => device.gpu = value.into(),
                "vendor" => device.vendor = number(),
                "driver_id" => device.driver_id = number(),
                "driver_info" => device.driver_info = value.into(),
                "driver_version" => device.driver_version = number(),
                "cache" => device.cache = slug(value, 32),
                "program" => device.program = value.into(),
                _ => {}
            }
        }
        device
    }

    /// What the name alone tells, before the driver was ever used.
    pub fn named(gpu: &str) -> Self {
        Self {
            gpu: gpu.into(),
            vendor: if gpu.contains("Adreno") { QUALCOMM } else { 0 },
            ..Self::default()
        }
    }

    pub fn profile(&self) -> Profile {
        Profile {
            family: self.family(),
            driver: format!("{}-{}", self.driver_name(), self.version()),
        }
    }

    /// Chips of a generation share their compiler.
    fn family(&self) -> String {
        let number = self
            .gpu
            .split(|c: char| !c.is_ascii_digit())
            .find(|digits| digits.len() == 3);
        match number {
            Some(number) if self.vendor == QUALCOMM => format!("adreno-{}xx", &number[..1]),
            _ => slug(&self.gpu.replace("(TM)", ""), 40),
        }
    }

    fn driver_name(&self) -> String {
        let known = DRIVERS.iter().find(|(id, _)| *id == self.driver_id);
        known.map_or_else(
            || format!("driver{}", self.driver_id),
            |(_, name)| (*name).into(),
        )
    }

    /// Mesa says its version in words, which also tells the builds of others apart.
    fn version(&self) -> String {
        match self.driver_info.strip_prefix("Mesa ") {
            Some(version) => slug(version.split(" (LLVM").next().unwrap_or(version), 40),
            None => {
                let version = self.driver_version;
                let (major, minor) = (version >> 22, version >> 12 & 0x3ff);
                format!("{major}.{minor}.{}", version & 0xfff)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(lines: &str) -> String {
        Device::parse(lines).profile().to_string()
    }

    #[test]
    fn phones_are_grouped_by_generation_and_driver() {
        assert_eq!(
            profile("gpu=Adreno (TM) 840\nvendor=20803\ndriver_id=8\ndriver_version=2150932480"),
            "adreno-8xx/qualcomm-512.842.0"
        );
        assert_eq!(
            profile(
                "gpu=Turnip Adreno (TM) 750\nvendor=20803\ndriver_id=18\n\
                 driver_info=Mesa 26.0.0-devel (git-1a2b3c4)"
            ),
            "adreno-7xx/turnip-26.0.0-devel-git-1a2b3c4"
        );
        assert_eq!(
            profile(
                "gpu=Mali-G715-Immortalis MC11\nvendor=5045\ndriver_id=9\ndriver_version=155189248"
            ),
            "mali-g715-immortalis-mc11/arm-37.0.0"
        );
        assert_eq!(
            profile("gpu=llvmpipe (LLVM 21.1.8, 128 bits)\nvendor=65541\ndriver_id=13\ndriver_info=Mesa 26.3.3 (LLVM 21.1.8)"),
            "llvmpipe-llvm-21.1.8-128-bits/llvmpipe-26.3.3"
        );
    }

    #[test]
    fn what_a_driver_says_never_leads_out_of_a_folder() {
        for lines in [
            "",
            "gpu=../../x\ndriver_info=Mesa ../..\ncache=../..",
            "gpu=/\\:*",
        ] {
            let device = Device::parse(lines);
            let profile = device.profile();
            assert!(crate::is_plain(&profile.family), "{profile}");
            assert!(crate::is_plain(&profile.driver), "{profile}");
            assert!(device.cache.is_empty() || crate::is_plain(&device.cache));
        }
    }
}

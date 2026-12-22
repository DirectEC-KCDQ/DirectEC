// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Chooses the components of a launch among those installed.

use crate::plan::Stack;
use directec_auto_profiler::{GpuFamily, Settings};
use directec_components::{Component, Kind};
use std::cmp::Ordering;

/// Value of `Settings::gpu_driver` for the driver of the phone.
pub const SYSTEM_DRIVER: &str = "system";

/// A component needed by the launch is not installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub kind: Kind,
    /// Empty when any version would do.
    pub id: String,
}

impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "missing component: {} {}", self.kind.slug(), self.id)
    }
}

impl std::error::Error for Missing {}

/// Compares versions the way people do: `3.10` is newer than `3.9`.
fn compare_versions(left: &str, right: &str) -> Ordering {
    let numbers = |text: &str| -> Vec<u64> {
        text.split(|c: char| !c.is_ascii_digit())
            .filter_map(|part| part.parse().ok())
            .collect()
    };
    numbers(left)
        .cmp(&numbers(right))
        .then_with(|| left.cmp(right))
}

/// Mesa names its libraries after the hardware they drive. Packages for AdrenoTools
/// say `ad07xx`; those for the Adreno 8xx are experiments, which the player has to ask for.
fn suits(driver: &Component, gpu: GpuFamily) -> bool {
    let names: &[&str] = match gpu {
        GpuFamily::Adreno6xx | GpuFamily::Adreno7xx => &["freedreno", "ad07xx"],
        GpuFamily::Adreno8xx => &["freedreno"],
        GpuFamily::Mali => &["panfrost"],
        GpuFamily::Xclipse => &["radeon"],
        GpuFamily::Powervr | GpuFamily::Other => &[],
    };
    let library = driver.info.library.as_deref().unwrap_or_default();
    names.iter().any(|name| library.contains(name))
}

impl Stack {
    /// An explicit choice is never replaced by something else: the player would
    /// not understand why nothing changes.
    pub fn select(
        installed: &[Component],
        settings: &Settings,
        gpu: GpuFamily,
    ) -> Result<Self, Missing> {
        let of_kind = |kind| installed.iter().filter(move |c| c.info.kind == kind);
        // Versions tested with DirectEC first, then the most recent one.
        let default = |kind, is_usable: &dyn Fn(&Component) -> bool| {
            of_kind(kind)
                .filter(|component| is_usable(component))
                .max_by(|a, b| {
                    let order = b.imported.cmp(&a.imported);
                    order.then_with(|| compare_versions(&a.id, &b.id))
                })
                .cloned()
        };
        let choose = |kind, id: &str| {
            if id.is_empty() {
                return Ok(default(kind, &|_| true));
            }
            let chosen = of_kind(kind).find(|component| component.id == id);
            chosen.cloned().map(Some).ok_or_else(|| Missing {
                kind,
                id: id.to_owned(),
            })
        };
        let gpu_driver = match settings.gpu_driver.as_str() {
            SYSTEM_DRIVER => None,
            "" => default(Kind::GpuDriver, &|driver| suits(driver, gpu)),
            id => choose(Kind::GpuDriver, id)?,
        };
        Ok(Self {
            wine: choose(Kind::Wine, &settings.wine)?.ok_or(Missing {
                kind: Kind::Wine,
                id: String::new(),
            })?,
            dxvk: choose(Kind::Dxvk, &settings.dxvk)?,
            vkd3d: choose(Kind::Vkd3d, &settings.vkd3d)?,
            d7vk: choose(Kind::D7vk, &settings.d7vk)?,
            fex: choose(Kind::Fex, &settings.fex)?,
            wowbox64: choose(Kind::Wowbox64, &settings.wowbox64)?,
            box64ec: choose(Kind::Box64ec, &settings.box64ec)?,
            gpu_driver,
            runtime_libs: default(Kind::RuntimeLibs, &|_| true),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use directec_components::PackageInfo;

    fn component(kind: Kind, id: &str, imported: bool) -> Component {
        Component {
            id: id.into(),
            info: PackageInfo {
                kind,
                version: id.into(),
                description: String::new(),
                files: Vec::new(),
                wine: None,
                library: None,
                min_api: None,
            },
            sha256: String::new(),
            unpacked_bytes: 0,
            imported,
            path: id.into(),
        }
    }

    fn driver(id: &str, library: &str) -> Component {
        let mut driver = component(Kind::GpuDriver, id, false);
        driver.info.library = Some(library.into());
        driver
    }

    fn select(installed: &[Component], settings: &Settings) -> Result<Stack, Missing> {
        Stack::select(installed, settings, GpuFamily::Adreno8xx)
    }

    #[test]
    fn versions_are_compared_by_number() {
        assert_eq!(compare_versions("3.10", "3.9"), Ordering::Greater);
        assert_eq!(
            compare_versions("dxvk-3.2.1", "dxvk-3.2"),
            Ordering::Greater
        );
        assert_eq!(compare_versions("2612", "2612"), Ordering::Equal);
        assert_ne!(compare_versions("3.2-async", "3.2"), Ordering::Equal);
    }

    #[test]
    fn tested_versions_win_over_newer_imported_ones() {
        let installed = [
            component(Kind::Wine, "11.0-2", false),
            component(Kind::Wine, "11.0-10", false),
            component(Kind::Wine, "12.0", true),
            component(Kind::Dxvk, "4.0", true),
        ];
        let stack = select(&installed, &Settings::default()).unwrap();
        assert_eq!(stack.wine.id, "11.0-10");
        // The only one there is.
        assert_eq!(stack.dxvk.unwrap().id, "4.0");
        assert!(stack.vkd3d.is_none());
    }

    #[test]
    fn native_versions_are_preferred_to_the_others_of_the_catalogue() {
        let catalogue = include_str!("../../../third_party/manifests/catalog.json");
        let ids = |kind: &str| -> Vec<Component> {
            let catalogue: serde_json::Value = serde_json::from_str(catalogue).unwrap();
            let entries = catalogue["components"].as_array().unwrap();
            let same = entries.iter().filter(|entry| entry["kind"] == kind);
            let kind = Kind::from_slug(kind).unwrap();
            same.map(|entry| component(kind, entry["id"].as_str().unwrap(), false))
                .collect()
        };
        let mut installed = vec![component(Kind::Wine, "11", false)];
        installed.extend(["dxvk", "vkd3d", "fex"].into_iter().flat_map(ids));
        let stack = select(&installed, &Settings::default()).unwrap();
        assert_eq!(stack.dxvk.unwrap().id, "dxvk-3.2.1-arm64ec");
        assert_eq!(stack.vkd3d.unwrap().id, "vkd3d-proton-3.2-arm64ec");
        assert_eq!(stack.fex.unwrap().id, "fex-2612-directec1");
    }

    #[test]
    fn experimental_drivers_are_never_chosen_for_the_player() {
        let installed = [
            component(Kind::Wine, "11", false),
            driver("a7xx", "vulkan.ad07xx.so"),
            driver("a8xx", "vulkan.ad08xx.so"),
        ];
        let chosen = |gpu, id: &str| {
            let settings = Settings {
                gpu_driver: id.into(),
                ..Default::default()
            };
            let stack = Stack::select(&installed, &settings, gpu).unwrap();
            stack.gpu_driver.map(|driver| driver.id)
        };
        assert_eq!(chosen(GpuFamily::Adreno7xx, "").unwrap(), "a7xx");
        assert_eq!(chosen(GpuFamily::Adreno8xx, ""), None);
        assert_eq!(chosen(GpuFamily::Adreno8xx, "a8xx").unwrap(), "a8xx");
    }

    #[test]
    fn explicit_choices_are_respected_or_reported() {
        let installed = [
            component(Kind::Wine, "11", false),
            component(Kind::Fex, "2612", false),
            component(Kind::Fex, "2505", true),
        ];
        let mut settings = Settings {
            fex: "2505".into(),
            ..Default::default()
        };
        let stack = select(&installed, &settings).unwrap();
        assert_eq!(stack.fex.unwrap().id, "2505");
        settings.dxvk = "3.2.1".into();
        let missing = select(&installed, &settings).unwrap_err();
        assert_eq!(missing.to_string(), "missing component: dxvk 3.2.1");
        assert_eq!(
            select(&[], &Settings::default()).unwrap_err().kind,
            Kind::Wine
        );
    }

    #[test]
    fn drivers_are_only_proposed_to_the_hardware_they_drive() {
        let installed = [
            component(Kind::Wine, "11", false),
            driver("turnip", "libvulkan_freedreno.so"),
            driver("panvk", "libvulkan_panfrost.so"),
        ];
        let chosen = |gpu, id: &str| {
            let settings = Settings {
                gpu_driver: id.into(),
                ..Default::default()
            };
            let stack = Stack::select(&installed, &settings, gpu).unwrap();
            stack.gpu_driver.map(|driver| driver.id)
        };
        assert_eq!(chosen(GpuFamily::Adreno8xx, "").unwrap(), "turnip");
        assert_eq!(chosen(GpuFamily::Mali, "").unwrap(), "panvk");
        assert_eq!(chosen(GpuFamily::Xclipse, ""), None);
        assert_eq!(chosen(GpuFamily::Other, ""), None);
        assert_eq!(chosen(GpuFamily::Adreno8xx, SYSTEM_DRIVER), None);
        assert_eq!(chosen(GpuFamily::Adreno8xx, "panvk").unwrap(), "panvk");
    }
}

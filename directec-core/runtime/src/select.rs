// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::plan::Stack;
use crate::second;
use directec_auto_profiler::{Dlss, GpuFamily, Settings};
use directec_components::{modules, Component, Kind, Module};
use std::cmp::Ordering;

pub const SYSTEM_DRIVER: &str = "system";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub kind: Kind,
    pub id: String,
}

impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "missing component: {} {}", self.kind.slug(), self.id)
    }
}

impl std::error::Error for Missing {}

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

fn is_ours(id: &str) -> bool {
    id.rsplit_once("direct-ec").is_some_and(|(_, revision)| {
        let revision = revision.strip_prefix("-v").unwrap_or(revision);
        revision.chars().all(|c| c.is_ascii_digit())
    })
}

pub(crate) fn newest<'a>(components: impl Iterator<Item = &'a Component>) -> Option<&'a Component> {
    components.max_by(|a, b| {
        let order = b.imported.cmp(&a.imported);
        order
            .then_with(|| is_ours(&a.id).cmp(&is_ours(&b.id)))
            .then_with(|| compare_versions(&a.id, &b.id))
    })
}

fn chosen_modules(settings: &Settings) -> impl Iterator<Item = &'static Module> + '_ {
    let is_chosen = |module: &&Module| settings.modules.get(&module.id) == Some(&true);
    modules().iter().filter(is_chosen)
}

fn select_modules(installed: &[Component], settings: &Settings) -> Vec<Component> {
    let packages = installed
        .iter()
        .filter(|component| component.info.kind == Kind::WindowsModules);
    let mut packages: Vec<_> = packages.cloned().collect();
    for package in &mut packages {
        package
            .info
            .files
            .retain(|file| chosen_modules(settings).any(|module| module.holds(file)));
    }
    packages.retain(|package| !package.info.files.is_empty());
    packages.sort_by_key(|package| package.imported);
    packages
}

impl Stack {
    pub fn missing_modules(&self, settings: &Settings) -> Vec<&'static str> {
        let is_missing = |module: &&Module| {
            let mut files = self.modules.iter().flat_map(|package| &package.info.files);
            !files.any(|file| module.holds(file))
        };
        chosen_modules(settings)
            .filter(is_missing)
            .map(|module| module.name.as_str())
            .collect()
    }

    pub fn select(
        installed: &[Component],
        settings: &Settings,
        gpu: GpuFamily,
    ) -> Result<Self, Missing> {
        let of_kind = |kind| installed.iter().filter(move |c| c.info.kind == kind);
        let default = |kind, is_usable: &dyn Fn(&Component) -> bool| {
            newest(of_kind(kind).filter(|component| is_usable(component))).cloned()
        };
        let choose = |kind, id: &str| {
            if id.is_empty() {
                return Ok(default(kind, &|found| second::linux_of(found).is_none()));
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
        let wine = choose(Kind::Wine, &settings.wine)?.ok_or(Missing {
            kind: Kind::Wine,
            id: String::new(),
        })?;
        let is_first = second::linux_of(&wine).is_none();
        let of_first = |kind, id: &str| match is_first {
            true => choose(kind, id),
            false => Ok(None),
        };
        Ok(Self {
            wine,
            dxvk: of_first(Kind::Dxvk, &settings.dxvk)?,
            vkd3d: of_first(Kind::Vkd3d, &settings.vkd3d)?,
            d7vk: of_first(Kind::D7vk, &settings.d7vk)?,
            fex: of_first(Kind::Fex, &settings.fex)?,
            wowbox64: of_first(Kind::Wowbox64, &settings.wowbox64)?,
            box64ec: of_first(Kind::Box64ec, &settings.box64ec)?,
            gpu_driver,
            gpu,
            runtime_libs: of_first(Kind::RuntimeLibs, "")?,
            modules: select_modules(installed, settings),
            mono: default(Kind::Mono, &|_| true),
            upscaler: None,
            dlss: Dlss::Off,
            identity: None,
            opengl: of_first(Kind::Opengl, "")?,
            compilers: None,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use directec_components::{FileMapping, PackageInfo, Target};
    use std::path::Path;

    pub(crate) fn component(kind: Kind, id: &str, imported: bool) -> Component {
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
            traits: None,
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
    fn only_the_files_of_the_chosen_modules_are_used() {
        let mut package = component(Kind::WindowsModules, "directx-june-2010", false);
        let files = ["d3dx9_43.dll", "xaudio2_7.dll"];
        package.info.files = files
            .map(|name| FileMapping {
                source: format!("system32/{name}"),
                target: Target::System32,
                name: name.into(),
            })
            .into();
        let wine = component(Kind::Wine, "11", false);
        let installed = [package, wine];
        let mut settings = Settings::default();
        assert!(select(&installed, &settings).unwrap().modules.is_empty());

        for (module, is_chosen) in [("d3dx9", true), ("xaudio2", false), ("vcrun6", true)] {
            settings.modules.insert(module.into(), is_chosen);
        }
        settings.modules.insert("from the future".into(), true);
        let stack = select(&installed, &settings).unwrap();
        assert_eq!(stack.modules.len(), 1);
        assert_eq!(stack.modules[0].info.files.len(), 1);
        assert_eq!(stack.modules[0].info.files[0].name, "d3dx9_43.dll");
        assert_eq!(stack.missing_modules(&settings), ["Visual C++ 6"]);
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
        assert_eq!(stack.dxvk.unwrap().id, "4.0");
        assert!(stack.vkd3d.is_none());
    }

    #[test]
    fn what_directec_built_comes_first() {
        let installed = [
            component(Kind::Wine, "proton-11.0-3-directec8", false),
            component(Kind::Wine, "proton-11.0-3_direct-ec-v8", false),
            component(Kind::Dxvk, "dxvk-3.2.1-direct-ec-v22", false),
            component(Kind::Dxvk, "dxvk-3.2.1-direct-ec-v2", false),
            component(Kind::Dxvk, "dxvk-3.3-arm64ec", false),
            component(Kind::Fex, "fex-2612-direct-ec", true),
            component(Kind::Fex, "fex-2611", false),
        ];
        let stack = select(&installed, &Settings::default()).unwrap();
        assert_eq!(stack.wine.id, "proton-11.0-3_direct-ec-v8");
        assert_eq!(stack.dxvk.unwrap().id, "dxvk-3.2.1-direct-ec-v22");
        assert_eq!(stack.fex.unwrap().id, "fex-2611");
        assert!(!is_ours("proton-11.0-3-directec8") && !is_ours("my-decoder"));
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
        assert_eq!(stack.dxvk.unwrap().id, "dxvk-3.2.1-direct-ec-v2");
        assert_eq!(stack.vkd3d.unwrap().id, "vkd3d-proton-3.2-arm64ec");
        assert_eq!(stack.fex.unwrap().id, "fex-2612-direct-ec");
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

    pub(crate) fn second_wine(id: &str) -> Component {
        let mut wine = component(Kind::Wine, id, false);
        wine.path = Path::new("/data/c/wine").join(id);
        wine.info.wine = Some(directec_components::WineLayout {
            bin: "bin".into(),
            lib: "lib".into(),
            prefix_pack: None,
            shares_files: false,
            linux: Some("linux".into()),
        });
        wine
    }

    #[test]
    fn the_second_engine_is_only_for_those_who_ask() {
        let mut installed = vec![second_wine("12-x64")];
        let mut settings = Settings::default();
        assert!(select(&installed, &settings).is_err());
        installed.extend(
            [
                (Kind::Wine, "11"),
                (Kind::Fex, "2612"),
                (Kind::Dxvk, "3.2.1"),
                (Kind::Vkd3d, "3.2"),
                (Kind::RuntimeLibs, "1.0"),
                (Kind::Opengl, "zink"),
                (Kind::Mono, "10"),
            ]
            .map(|(kind, id)| component(kind, id, false)),
        );
        installed.push(driver("turnip", "libvulkan_freedreno.so"));
        let first = select(&installed, &settings).unwrap();
        assert_eq!(first.wine.id, "11");
        assert!(first.fex.is_some() && first.dxvk.is_some());

        settings.wine = "12-x64".into();
        settings.dxvk = "gone".into();
        let second = select(&installed, &settings).unwrap();
        assert_eq!(second.wine.id, "12-x64");
        let used: Vec<_> = second.used(&settings).iter().map(|c| c.info.kind).collect();
        assert_eq!(used, [Kind::Wine, Kind::GpuDriver, Kind::Mono]);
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

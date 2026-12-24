// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Wine,
    Dxvk,
    Vkd3d,
    D7vk,
    Fex,
    Wowbox64,
    Box64ec,
    GpuDriver,
    RuntimeLibs,
    WindowsModules,
    Mono,
    Upscaler,
    Opengl,
}

impl Kind {
    pub const ALL: [Kind; 13] = [
        Kind::Wine,
        Kind::Dxvk,
        Kind::Vkd3d,
        Kind::D7vk,
        Kind::Fex,
        Kind::Wowbox64,
        Kind::Box64ec,
        Kind::GpuDriver,
        Kind::RuntimeLibs,
        Kind::WindowsModules,
        Kind::Mono,
        Kind::Upscaler,
        Kind::Opengl,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Kind::Wine => "wine",
            Kind::Dxvk => "dxvk",
            Kind::Vkd3d => "vkd3d",
            Kind::D7vk => "d7vk",
            Kind::Fex => "fex",
            Kind::Wowbox64 => "wowbox64",
            Kind::Box64ec => "box64ec",
            Kind::GpuDriver => "gpu-driver",
            Kind::RuntimeLibs => "runtime-libs",
            Kind::WindowsModules => "windows-modules",
            Kind::Mono => "mono",
            Kind::Upscaler => "upscaler",
            Kind::Opengl => "opengl",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.slug() == slug)
    }

    pub fn from_package_type(name: &str) -> Option<Self> {
        Some(match name.trim().to_ascii_lowercase().as_str() {
            "wine" | "proton" => Kind::Wine,
            "dxvk" => Kind::Dxvk,
            "vkd3d" | "vkd3d-proton" => Kind::Vkd3d,
            "d7vk" => Kind::D7vk,
            "fexcore" | "fex" => Kind::Fex,
            "wowbox64" => Kind::Wowbox64,
            "box64ec" => Kind::Box64ec,
            "turnip" | "driver" | "gpu-driver" | "adrenotools" => Kind::GpuDriver,
            "runtime-libs" => Kind::RuntimeLibs,
            "opengl" => Kind::Opengl,
            _ => return None,
        })
    }
}

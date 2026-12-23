// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use serde::{Deserialize, Serialize};

/// Role of a component in the stack. The names used by WCP packages in the wild
/// are inconsistent, [`Kind::from_package_type`] accepts all known spellings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Wine or Proton: the ARM64 Windows layer.
    Wine,
    /// Direct3D 8 to 11.
    Dxvk,
    /// Direct3D 12.
    Vkd3d,
    /// DirectDraw and Direct3D up to 7.
    D7vk,
    /// x86-64 and x86 translators from FEX.
    Fex,
    /// x86 translator from Box64 for 32-bit programs.
    Wowbox64,
    /// x86-64 translator from Box64 (experimental upstream).
    Box64ec,
    /// Vulkan driver (Turnip, PanVK, RADV).
    GpuDriver,
    /// Shared libraries Wine loads at run time (FreeType, FFmpeg…).
    RuntimeLibs,
    /// Libraries of Microsoft that Wine lacks, or that some games prefer to its own.
    WindowsModules,
    /// Runs the programs made for .NET Framework, which Wine leaves to Mono.
    Mono,
    /// Answers the games that ask for DLSS with the upscaler of another maker.
    Upscaler,
}

impl Kind {
    pub const ALL: [Kind; 12] = [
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
    ];

    /// Directory name, also used as the stable identifier in JSON.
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
            _ => return None,
        })
    }
}

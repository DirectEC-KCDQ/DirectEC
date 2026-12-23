// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The formats, and those that replace them.

use ash::vk::{self, Format};

/// How the blocks are written, whatever the pixels mean. The shader has the same numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Kind {
    Bc1Opaque,
    Bc1,
    Bc2,
    Bc3,
    Bc4,
    Bc4Signed,
    Bc5,
    Bc5Signed,
    Bc6,
    Bc6Signed,
    Bc7,
}

impl Kind {
    /// The sixteen formats that computers have and that phones may lack.
    pub const FORMATS: [Format; 16] = [
        Format::BC1_RGB_UNORM_BLOCK,
        Format::BC1_RGB_SRGB_BLOCK,
        Format::BC1_RGBA_UNORM_BLOCK,
        Format::BC1_RGBA_SRGB_BLOCK,
        Format::BC2_UNORM_BLOCK,
        Format::BC2_SRGB_BLOCK,
        Format::BC3_UNORM_BLOCK,
        Format::BC3_SRGB_BLOCK,
        Format::BC4_UNORM_BLOCK,
        Format::BC4_SNORM_BLOCK,
        Format::BC5_UNORM_BLOCK,
        Format::BC5_SNORM_BLOCK,
        Format::BC6H_UFLOAT_BLOCK,
        Format::BC6H_SFLOAT_BLOCK,
        Format::BC7_UNORM_BLOCK,
        Format::BC7_SRGB_BLOCK,
    ];

    /// `None` for all the other formats.
    pub fn of(format: Format) -> Option<Self> {
        Some(match format {
            Format::BC1_RGB_UNORM_BLOCK | Format::BC1_RGB_SRGB_BLOCK => Self::Bc1Opaque,
            Format::BC1_RGBA_UNORM_BLOCK | Format::BC1_RGBA_SRGB_BLOCK => Self::Bc1,
            Format::BC2_UNORM_BLOCK | Format::BC2_SRGB_BLOCK => Self::Bc2,
            Format::BC3_UNORM_BLOCK | Format::BC3_SRGB_BLOCK => Self::Bc3,
            Format::BC4_UNORM_BLOCK => Self::Bc4,
            Format::BC4_SNORM_BLOCK => Self::Bc4Signed,
            Format::BC5_UNORM_BLOCK => Self::Bc5,
            Format::BC5_SNORM_BLOCK => Self::Bc5Signed,
            Format::BC6H_UFLOAT_BLOCK => Self::Bc6,
            Format::BC6H_SFLOAT_BLOCK => Self::Bc6Signed,
            Format::BC7_UNORM_BLOCK | Format::BC7_SRGB_BLOCK => Self::Bc7,
            _ => return None,
        })
    }

    /// The format of the pixels, or the same one if it is none of these.
    pub fn decoded(format: Format) -> Format {
        let Some(kind) = Self::of(format) else {
            return format;
        };
        match kind {
            Self::Bc4 => Format::R8_UNORM,
            Self::Bc4Signed => Format::R8_SNORM,
            Self::Bc5 => Format::R8G8_UNORM,
            Self::Bc5Signed => Format::R8G8_SNORM,
            Self::Bc6 | Self::Bc6Signed => Format::R16G16B16A16_SFLOAT,
            _ if matches!(
                format,
                Format::BC1_RGB_SRGB_BLOCK
                    | Format::BC1_RGBA_SRGB_BLOCK
                    | Format::BC2_SRGB_BLOCK
                    | Format::BC3_SRGB_BLOCK
                    | Format::BC7_SRGB_BLOCK
            ) =>
            {
                Format::R8G8B8A8_SRGB
            }
            _ => Format::R8G8B8A8_UNORM,
        }
    }

    /// Size of a block, in bytes.
    pub const fn block(self) -> vk::DeviceSize {
        match self {
            Self::Bc1Opaque | Self::Bc1 | Self::Bc4 | Self::Bc4Signed => 8,
            _ => 16,
        }
    }

    /// Size of a decoded pixel, in bytes.
    pub const fn texel(self) -> vk::DeviceSize {
        match self {
            Self::Bc4 | Self::Bc4Signed => 1,
            Self::Bc5 | Self::Bc5Signed => 2,
            Self::Bc6 | Self::Bc6Signed => 8,
            _ => 4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_has_the_same_numbers() {
        let source = include_str!("../shaders/decode.wgsl");
        for (name, kind) in [
            ("BC1_OPAQUE", Kind::Bc1Opaque),
            ("BC1", Kind::Bc1),
            ("BC2", Kind::Bc2),
            ("BC3", Kind::Bc3),
            ("BC4", Kind::Bc4),
            ("BC4_SIGNED", Kind::Bc4Signed),
            ("BC5", Kind::Bc5),
            ("BC5_SIGNED", Kind::Bc5Signed),
            ("BC6", Kind::Bc6),
            ("BC6_SIGNED", Kind::Bc6Signed),
            ("BC7", Kind::Bc7),
        ] {
            let line = format!("const {name} = {}u;", kind as u32);
            assert!(source.contains(&line), "{line}");
        }
    }

    #[test]
    fn colors_stay_in_their_space() {
        for format in Kind::FORMATS {
            let decoded = Kind::decoded(format);
            assert!(Kind::of(format).is_some() && Kind::of(decoded).is_none());
            let is_srgb = format!("{format:?}").contains("SRGB");
            assert_eq!(decoded == Format::R8G8B8A8_SRGB, is_srgb, "{format:?}");
        }
        assert_eq!(Kind::decoded(Format::D32_SFLOAT), Format::D32_SFLOAT);
        assert_eq!(Kind::of(Format::ASTC_4X4_UNORM_BLOCK), None);
    }
}

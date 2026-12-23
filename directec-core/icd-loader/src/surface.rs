// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::link::Link;
use crate::platform::Buffer;
use ash::vk;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, PoisonError};

pub const MIN_IMAGES: u32 = 3;
const MAX_IMAGES: u32 = 8;

pub const PRESENT_MODES: [vk::PresentModeKHR; 3] = [
    vk::PresentModeKHR::FIFO,
    vk::PresentModeKHR::MAILBOX,
    vk::PresentModeKHR::IMMEDIATE,
];

const FORMATS: [vk::Format; 3] = [
    vk::Format::R8G8B8A8_UNORM,
    vk::Format::R8G8B8A8_SRGB,
    vk::Format::A2B10G10R10_UNORM_PACK32,
];

const HDR10: vk::Format = vk::Format::A2B10G10R10_UNORM_PACK32;

pub struct Surface {
    window: Option<(*mut c_void, *mut c_void)>,
    link: Mutex<Option<Arc<Link>>>,
}

unsafe impl Send for Surface {}
unsafe impl Sync for Surface {}

impl Surface {
    pub unsafe fn new(display: *mut c_void, window: *mut c_void) -> Self {
        Self {
            window: Some((display, window)),
            link: Mutex::new(None),
        }
    }

    pub fn hidden() -> Self {
        Self {
            window: None,
            link: Mutex::new(None),
        }
    }

    pub fn link(&self) -> Result<Option<Arc<Link>>, String> {
        let Some((display, window)) = self.window else {
            return Ok(None);
        };
        let mut link = self.link.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(link) = link.as_ref() {
            return Ok(Some(link.clone()));
        }
        let new = Arc::new(unsafe { Link::new(display, window) }?);
        Ok(Some(link.insert(new).clone()))
    }
}

pub fn capabilities() -> vk::SurfaceCapabilitiesKHR {
    vk::SurfaceCapabilitiesKHR {
        min_image_count: MIN_IMAGES,
        max_image_count: MAX_IMAGES,
        current_extent: vk::Extent2D {
            width: u32::MAX,
            height: u32::MAX,
        },
        min_image_extent: vk::Extent2D {
            width: 1,
            height: 1,
        },
        max_image_extent: vk::Extent2D {
            width: 16384,
            height: 16384,
        },
        max_image_array_layers: 1,
        supported_transforms: vk::SurfaceTransformFlagsKHR::IDENTITY,
        current_transform: vk::SurfaceTransformFlagsKHR::IDENTITY,
        supported_composite_alpha: vk::CompositeAlphaFlagsKHR::OPAQUE,
        supported_usage_flags: vk::ImageUsageFlags::TRANSFER_SRC
            | vk::ImageUsageFlags::TRANSFER_DST
            | vk::ImageUsageFlags::SAMPLED
            | vk::ImageUsageFlags::STORAGE
            | vk::ImageUsageFlags::COLOR_ATTACHMENT
            | vk::ImageUsageFlags::INPUT_ATTACHMENT,
    }
}

pub fn formats(
    is_importable: impl Fn(vk::Format) -> bool,
    has_hdr10: bool,
) -> Vec<vk::SurfaceFormatKHR> {
    let hdr10 = has_hdr10.then_some((HDR10, vk::ColorSpaceKHR::HDR10_ST2084_EXT));
    FORMATS
        .into_iter()
        .map(|format| (format, vk::ColorSpaceKHR::SRGB_NONLINEAR))
        .chain(hdr10)
        .filter(|&(format, _)| Buffer::is_supported(format) && is_importable(format))
        .map(|(format, color_space)| vk::SurfaceFormatKHR {
            format,
            color_space,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_with_blue_first_are_never_offered() {
        let formats = formats(|_| true, true);
        assert_eq!(formats[0].format, vk::Format::R8G8B8A8_UNORM);
        let stops_android = [vk::Format::B8G8R8A8_UNORM, vk::Format::B8G8R8A8_SRGB];
        assert!(!formats.iter().any(|f| stops_android.contains(&f.format)));
    }

    #[test]
    fn hdr10_is_only_offered_to_those_who_want_it() {
        let colours = |has_hdr10, is_importable: fn(vk::Format) -> bool| {
            let formats = formats(is_importable, has_hdr10);
            let count = formats.len();
            let hdr10: Vec<_> = (formats.into_iter().enumerate())
                .filter(|(_, f)| f.color_space != vk::ColorSpaceKHR::SRGB_NONLINEAR)
                .map(|(index, f)| (count - index, f.format))
                .collect();
            hdr10
        };
        assert_eq!(colours(false, |_| true), []);
        assert_eq!(colours(true, |_| true), [(1, HDR10)]);
        assert_eq!(colours(true, |format| format != HDR10), []);
    }
}

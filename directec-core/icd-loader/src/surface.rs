// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What `VkSurfaceKHR` stands for, and what can be done with it.

use crate::link::Link;
use crate::platform::Buffer;
use ash::vk;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, PoisonError};

/// One image on screen, one waiting for its turn and one being drawn.
pub const MIN_IMAGES: u32 = 3;
const MAX_IMAGES: u32 = 8;

/// The compositor never tears: `IMMEDIATE` only means not waiting.
pub const PRESENT_MODES: [vk::PresentModeKHR; 3] = [
    vk::PresentModeKHR::FIFO,
    vk::PresentModeKHR::MAILBOX,
    vk::PresentModeKHR::IMMEDIATE,
];

/// Never those with blue first, which Android cannot mix with something else: DXVK and
/// VKD3D-Proton take the first of these instead.
const FORMATS: [vk::Format; 3] = [
    vk::Format::R8G8B8A8_UNORM,
    vk::Format::R8G8B8A8_SRGB,
    vk::Format::A2B10G10R10_UNORM_PACK32,
];

/// The only one with enough shades for HDR10 that every display reads.
const HDR10: vk::Format = vk::Format::A2B10G10R10_UNORM_PACK32;

pub struct Surface {
    /// The `wl_display` and the `wl_surface`. Programs without a desktop, as the services
    /// of Windows, have none: Wine asks for a surface that nobody sees.
    window: Option<(*mut c_void, *mut c_void)>,
    /// Created with the first swapchain, and shared by its successors.
    link: Mutex<Option<Arc<Link>>>,
}

// SAFETY: libwayland allows using its objects from any thread.
unsafe impl Send for Surface {}
// SAFETY: as above.
unsafe impl Sync for Surface {}

impl Surface {
    /// # Safety
    /// `display` and `window` must be a `wl_display` and one of its
    /// `wl_surface`, and outlive the result and its swapchains.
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

    /// `None` if nobody sees the surface.
    pub fn link(&self) -> Result<Option<Arc<Link>>, String> {
        let Some((display, window)) = self.window else {
            return Ok(None);
        };
        let mut link = self.link.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(link) = link.as_ref() {
            return Ok(Some(link.clone()));
        }
        // SAFETY: valid according to the caller of `new`.
        let new = Arc::new(unsafe { Link::new(display, window) }?);
        Ok(Some(link.insert(new).clone()))
    }
}

pub fn capabilities() -> vk::SurfaceCapabilitiesKHR {
    vk::SurfaceCapabilitiesKHR {
        min_image_count: MIN_IMAGES,
        max_image_count: MAX_IMAGES,
        // The size of the window is that of its images.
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

/// Formats both Android and the driver can share, according to `is_importable`. Those of
/// HDR10 come last: programs that do not look at the colours take the first ones.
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

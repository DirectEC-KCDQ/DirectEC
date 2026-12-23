// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Takes the place of `libvulkan.so.1` for Wine.
//!
//! It opens an Android graphics driver, which knows nothing of windows, and
//! adds what is missing: surfaces and swapchains whose images travel to the
//! compositor without a copy. Every other function is the driver's own, so that
//! recording and submitting commands costs nothing more.

pub mod chain;
pub mod extensions;
pub mod images;
pub mod memory;
pub mod pipelines;

#[cfg(unix)]
mod driver;
#[cfg(unix)]
mod entry;
#[cfg(unix)]
mod finishing;
#[cfg(unix)]
mod hints;
#[cfg(unix)]
mod link;
#[cfg(unix)]
mod platform;
#[cfg(unix)]
mod recording;
#[cfg(unix)]
mod repairs;
#[cfg(unix)]
mod surface;
#[cfg(unix)]
mod swapchain;
#[cfg(unix)]
mod textures;
#[cfg(unix)]
mod turbo;

#[cfg(unix)]
pub use driver::{install, Driver};
#[cfg(unix)]
pub use entry::{vkGetDeviceProcAddr, vkGetInstanceProcAddr};

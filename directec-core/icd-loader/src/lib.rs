// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

pub mod chain;
pub mod extensions;
pub mod images;
pub mod memory;
pub mod pipelines;

#[cfg(unix)]
mod caches;
#[cfg(unix)]
mod calls;
#[cfg(unix)]
mod driver;
#[cfg(unix)]
mod entry;
#[cfg(unix)]
mod finishing;
#[cfg(unix)]
mod follower;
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

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Shows the layers of the compositor through SurfaceFlinger.
//!
//! Every Wayland surface gets its own `ASurfaceControl`, so that the image of a
//! game goes from the graphics processor to the screen without a copy.

pub mod pixels;
pub mod placement;
pub mod pool;

#[cfg(target_os = "android")]
mod ndk;
#[cfg(target_os = "android")]
mod presenter;

#[cfg(target_os = "android")]
pub use ndk::{signal_time, HardwareBuffer, Window};
#[cfg(target_os = "android")]
pub use presenter::{Event, SurfacePresenter};

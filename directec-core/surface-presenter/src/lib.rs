// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

pub mod pixels;
pub mod placement;
pub mod pool;

#[cfg(target_os = "android")]
mod ndk;
#[cfg(target_os = "android")]
mod presenter;

#[cfg(target_os = "android")]
pub use ndk::{signal_time, Window};
#[cfg(target_os = "android")]
pub use presenter::{Event, SurfacePresenter};

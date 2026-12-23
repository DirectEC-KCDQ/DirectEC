// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the Android application calls.
//!
//! Everything that is not urgent goes through [`Core::call`], with JSON both
//! ways. Only the inputs and the window have functions of their own.

mod core;
#[cfg(any(target_os = "android", test))]
mod direct3d;
mod doctor;
#[cfg(any(target_os = "android", test))]
mod graphics;
#[cfg(target_os = "android")]
mod hardware;
#[cfg(target_os = "android")]
mod jni_exports;
#[cfg(target_os = "android")]
mod session;
mod shaders;

pub use crate::core::{monitor_size, Core, Failure, Phone, SessionRequest};

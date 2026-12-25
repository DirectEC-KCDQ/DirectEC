// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod big_picture;
mod core;
#[cfg(any(target_os = "android", test))]
mod direct3d;
mod doctor;
mod epic;
#[cfg(any(target_os = "android", test))]
mod graphics;
#[cfg(target_os = "android")]
mod hardware;
#[cfg(target_os = "android")]
mod jni_exports;
#[cfg(target_os = "android")]
mod preparation;
#[cfg(target_os = "android")]
mod session;
mod shaders;
mod steam;

pub use crate::core::{monitor_size, Core, Failure, Phone, SessionRequest};
pub use crate::epic::Player;

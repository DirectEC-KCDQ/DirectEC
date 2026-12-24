// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[cfg(unix)]
mod big_picture;
#[cfg(any(target_os = "android", test))]
mod copies;
#[cfg(target_os = "android")]
pub mod display;
#[cfg(unix)]
pub mod launch;
#[cfg(target_os = "android")]
mod looper;
#[cfg(unix)]
mod power;
#[cfg(unix)]
pub mod process;
#[cfg(unix)]
mod shaders;
pub mod stats;
#[cfg(unix)]
pub mod steam;
#[cfg(unix)]
pub mod tasks;

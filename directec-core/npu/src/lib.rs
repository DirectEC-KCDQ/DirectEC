// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

pub mod follow;
#[cfg(any(target_os = "android", test))]
mod qnn;
pub mod search;

pub use follow::{follow, predict, searches, size_for, Engine, Motion, FLOWS};
#[cfg(target_os = "android")]
pub use qnn::Processor;
pub use search::{Search, Size};

pub fn is_there() -> bool {
    #[cfg(target_os = "android")]
    return qnn::is_there();
    #[cfg(not(target_os = "android"))]
    false
}

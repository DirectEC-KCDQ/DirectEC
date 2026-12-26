// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod rewrite;

pub use rewrite::{decide, program_from_cmdline, search_candidate, through_linker, Action};

#[cfg(target_os = "android")]
mod hooks;
#[cfg(any(target_os = "android", all(test, target_os = "linux")))]
mod refused;
#[cfg(any(target_os = "android", all(test, target_os = "linux")))]
mod signals;

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Preloaded library letting Wine start its own processes on current Android.
//!
//! Since target SDK 29 an application may map code from its private storage but
//! no longer `execve` it. `/system/bin/linker64 <program>` remains allowed, with
//! two consequences hidden here:
//!
//! - every `exec` of a private program has to go through the linker;
//! - `/proc/self/exe` names the linker, while Wine derives its own directory
//!   from that link.
//!
//! It also makes the system calls refused by Android fail, instead of ending the
//! process: see `refused`.
//!
//! Only the functions imported by the shipped Wine binaries are interposed.
//! Scripts are not handled: nothing in the stack runs any from private storage.

mod rewrite;

pub use rewrite::{decide, program_from_cmdline, search_candidate, through_linker, Action};

#[cfg(target_os = "android")]
mod hooks;
#[cfg(any(target_os = "android", all(test, target_os = "linux")))]
mod refused;
#[cfg(any(target_os = "android", all(test, target_os = "linux")))]
mod speculation;

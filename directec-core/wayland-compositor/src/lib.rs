// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Wayland compositor for one Windows session.
//!
//! - [`scene`] holds the windows and decides what is visible where;
//! - [`input`] turns key presses into the modifier state clients expect;
//! - `server` speaks Wayland and hands images to a `Presenter`.
//!
//! Clients are Windows programs, hence untrusted: their files are read with
//! `pread`, never mapped, so that truncating one cannot raise `SIGBUS` here.

#![forbid(unsafe_code)]

pub mod input;
pub mod scene;
#[cfg(unix)]
pub mod server;

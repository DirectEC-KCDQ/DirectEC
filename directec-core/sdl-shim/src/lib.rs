// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The functions of SDL 2 `winebus.sys` loads, and nothing else of SDL.
//!
//! Written from the public headers of SDL. Controllers come from the
//! application through `directec-gamepad-hub`.
#![cfg(unix)]

mod devices;
mod event;
pub mod exports;

pub use event::RawEvent;

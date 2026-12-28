// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

#![cfg_attr(all(windows, panic = "abort"), no_std, no_main)]

#[cfg(all(windows, panic = "abort"))]
extern crate alloc;

#[cfg(all(windows, panic = "abort"))]
mod windows;

#[cfg(not(all(windows, panic = "abort")))]
fn main() {}

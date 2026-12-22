// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Wayland compositor for one Windows session.
//!
//! [`scene`] holds the windows and decides what is visible where. It knows
//! nothing about Wayland nor Android.

#![forbid(unsafe_code)]

pub mod scene;

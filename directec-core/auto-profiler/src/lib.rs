// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Automatic configuration: `hardware x game fingerprint -> settings`.
//!
//! 1. [`inspect`] reads the executable and its folder, without running anything.
//! 2. [`ProfileDb::resolve`] applies declarative rules, then the player's own
//!    choices, and explains every decision in plain French for the UI.

#![forbid(unsafe_code)]

mod artwork;
mod game;
mod library;
mod pe;
mod profile;
mod resources;
mod settings;

pub use artwork::find_cover;
pub use game::{anti_cheats_in, inspect, AntiCheat, Engine, GameReport, GraphicsApi};
pub use library::{find_executables, Executable};
pub use pe::{is_arm64ec, Arch, PeError, PeInfo};
pub use profile::{Decision, GpuFamily, Hardware, ProfileDb, ProfileError, Resolved};
pub use resources::{icon, product_name};
pub use settings::{
    AudioBackend, BcnMode, Dlss, FrameGen, PowerMode, ResourceType, Settings, TranslationPreset,
    Translator, Tristate, Upscaler, VRAM_CHOICES_MB,
};

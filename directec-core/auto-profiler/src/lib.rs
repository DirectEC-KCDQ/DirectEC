// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![forbid(unsafe_code)]

mod artwork;
mod game;
mod library;
mod pe;
mod profile;
mod resources;
mod settings;

pub use artwork::{find_background, find_cover};
pub use game::{anti_cheats_in, inspect, AntiCheat, Engine, GameReport, GraphicsApi};
pub use library::{find_executables, find_installed, Executable};
pub use pe::{is_arm64ec, Arch, PeError, PeInfo};
pub use profile::{Decision, GpuFamily, Hardware, ProfileDb, ProfileError, Resolved};
pub use resources::{icon, product_name};
pub use settings::{
    AudioBackend, BcnMode, Dlss, FrameGen, FramePreset, PowerMode, ResourceType, Settings,
    TranslationPreset, Translator, Tristate, VRAM_CHOICES_MB,
};

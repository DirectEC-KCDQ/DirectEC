// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! From settings to a running Windows program.
//!
//! - [`Layout`]: where everything lives in the application's private storage;
//! - [`Prefix`]: one lightweight Windows environment per game;
//! - [`plan`]: pure function producing the command line and environment.
//!
//! `plan` performs no I/O, so what a game is launched with can be inspected,
//! tested and shown to the player before anything runs.

#![forbid(unsafe_code)]

mod dlss;
mod environment;
mod layout;
mod plan;
mod prefix;
mod registry;
mod select;
mod shaders;
mod windows;

pub use dlss::{take_back, Refusal, Replacement};
pub use environment::power;
pub use layout::Layout;
pub use plan::{plan, split_arguments, EpicGame, LaunchPlan, Stack, SteamPage, Target};
pub use prefix::{Prefix, PrefixError, PrefixUpdate};
pub use registry::{RegistryFile, Value};
pub use select::{Missing, SYSTEM_DRIVER};
pub use shaders::process_name;

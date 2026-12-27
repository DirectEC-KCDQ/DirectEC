// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![forbid(unsafe_code)]

mod caches;
mod clients;
mod code_cache;
mod dlss;
mod environment;
mod identity;
mod layout;
mod plan;
mod prefix;
mod registry;
mod second;
mod select;
mod shaders;
mod translation_cache;
mod windows;

pub use caches::trim_shaders;
pub use clients::ClientOptions;
pub use code_cache::CodeCache;
pub use dlss::{answered, choose, take_back, Answered, Refusal, Replacement};
pub use environment::{power, Tuning};
pub use identity::{Identity, Lesson};
pub use layout::Layout;
pub use plan::{
    plan, play_safe_if_asked, split_arguments, steam_request, steam_words, LaunchPlan, Stack,
    SteamPage, Target,
};
pub use prefix::{base_of, Prefix, PrefixError, PrefixUpdate};
pub use registry::{RegistryFile, Value};
pub use select::{Missing, SYSTEM_DRIVER};
pub use shaders::process_name;
pub use translation_cache::TranslationCache;

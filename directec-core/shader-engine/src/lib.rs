// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Records how a game creates its pipelines, and compiles them again ahead of time.
//!
//! What is kept is the shaders in the common language of Vulkan and the state of the
//! pipelines, as archives of Fossilize: any driver can compile them, unlike the content of
//! a pipeline cache.
#![cfg(any(target_os = "android", target_os = "linux"))]

mod native;
mod recorder;
mod replay;
mod sandbox;

pub use native::{Object, Pipelines};
pub use recorder::Recorder;
pub use replay::{replay, Outcome, Pipeline, Replay, ReplayError, Watcher};
pub use sandbox::enter as enter_sandbox;

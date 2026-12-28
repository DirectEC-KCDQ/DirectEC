// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

mod decoder;
mod kind;
mod tables;

pub use decoder::{Decoder, Origin, Used};
pub use kind::Kind;

mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

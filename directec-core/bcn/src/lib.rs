// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The textures of PC games, for the drivers that cannot read them: a compute shader turns
//! the blocks of BC1 to BC7 into plain pixels, while the game copies them to an image.
//!
//! They take more memory then: 4 times as much, or 8 for BC1.

mod decoder;
mod kind;
mod tables;

pub use decoder::{Decoder, Origin, Used};
pub use kind::Kind;

mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

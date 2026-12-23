// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod decoder;
mod kind;
mod tables;

pub use decoder::{Decoder, Origin, Used};
pub use kind::Kind;

mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

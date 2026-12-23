// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The engine the player chose.

use crate::aaudio::AAudio;
use crate::opensl::OpenSl;
use crate::params::Config;
use crate::pcm::{End, Engine};

pub enum Output {
    AAudio(AAudio),
    OpenSl(OpenSl),
}

impl Engine for Output {
    fn open(config: &Config, end: End) -> Result<Self, i32> {
        // OpenSL ES only plays here: AAudio records in both cases.
        let is_opensl = matches!(end, End::Playback(_))
            && std::env::var_os("DIRECTEC_AUDIO").is_some_and(|value| value == "opensl");
        if is_opensl {
            OpenSl::open(config, end).map(Self::OpenSl)
        } else {
            AAudio::open(config, end).map(Self::AAudio)
        }
    }

    fn start(&mut self) -> Result<(), i32> {
        match self {
            Self::AAudio(engine) => engine.start(),
            Self::OpenSl(engine) => engine.start(),
        }
    }

    fn is_disconnected(&self) -> bool {
        match self {
            Self::AAudio(engine) => engine.is_disconnected(),
            Self::OpenSl(engine) => engine.is_disconnected(),
        }
    }

    fn maintain(&mut self) {
        match self {
            Self::AAudio(engine) => engine.maintain(),
            Self::OpenSl(engine) => engine.maintain(),
        }
    }
}

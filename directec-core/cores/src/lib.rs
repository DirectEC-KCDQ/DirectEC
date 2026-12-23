// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! DirectEC Cores, the heart of DirectEC: gives the running game the processors it needs.
//! It has no switch, see `docs/adr/0010-directec-cores.md`.
//!
//! It comes from the GHLP Cores of Spetnaz971, and keeps their two halves:
//! - the Nano Engine ([`nano`]) runs in the game. It gives the threads that make images and
//!   sound their place, and tells Android how long the images take;
//! - the Pico Engine ([`pico`]) runs in the session. It holds the graphics processor at its
//!   highest frequency when an image depends on it.
//!
//! In every program of Windows, [`speculation`] also lets the processor read memory ahead.
//!
//! Both work without network and without root. What a phone refuses is left as it was.

#[cfg(unix)]
mod adpf;
#[cfg(unix)]
mod kgsl;
#[cfg(unix)]
pub mod nano;
#[cfg(unix)]
pub mod pico;
#[cfg(any(target_os = "android", target_os = "linux"))]
pub mod speculation;
#[cfg(unix)]
mod thermal;
pub mod threads;

/// What the player prefers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Power {
    Battery,
    #[default]
    Balanced,
    Performance,
}

impl Power {
    /// Tells it to the programs of the session.
    pub const VARIABLE: &'static str = "DIRECTEC_POWER";

    pub fn name(self) -> &'static str {
        match self {
            Self::Battery => "battery",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }

    pub fn from_name(name: &str) -> Self {
        [Self::Battery, Self::Performance]
            .into_iter()
            .find(|power| power.name() == name)
            .unwrap_or_default()
    }

    pub fn from_environment() -> Self {
        std::env::var(Self::VARIABLE)
            .map_or_else(|_| Self::default(), |name| Self::from_name(&name))
    }
}

#[cfg(test)]
mod tests {
    use super::Power;

    #[test]
    fn a_choice_that_nobody_knows_is_the_usual_one() {
        for power in [Power::Battery, Power::Balanced, Power::Performance] {
            assert_eq!(Power::from_name(power.name()), power);
        }
        assert_eq!(Power::from_name("other"), Power::Balanced);
    }
}

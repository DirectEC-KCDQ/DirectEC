// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[cfg(unix)]
mod adpf;
#[cfg(unix)]
mod kgsl;
#[cfg(unix)]
pub mod nano;
#[cfg(unix)]
pub mod pico;
#[cfg(unix)]
mod places;
#[cfg(unix)]
mod processors;
#[cfg(any(target_os = "android", target_os = "linux"))]
pub mod speculation;
#[cfg(unix)]
mod thermal;
pub mod threads;
pub mod variables;

#[cfg(unix)]
pub fn compilers() -> Option<usize> {
    processors::compilers(&processors::speeds(std::path::Path::new(
        processors::FOLDER,
    )))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Power {
    Battery,
    #[default]
    Balanced,
    Performance,
}

impl Power {
    pub const PERFORMANCE_NICE: i32 = -8;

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

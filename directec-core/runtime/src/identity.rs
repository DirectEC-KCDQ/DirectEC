// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::environment::{tell_dxvk, Env};
use directec_auto_profiler::GpuFamily;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Identity {
    Nvidia,
    Amd,
    Intel,
}

impl Identity {
    pub fn instead_of(gpu: GpuFamily) -> Option<Self> {
        match gpu {
            GpuFamily::Adreno6xx | GpuFamily::Adreno7xx | GpuFamily::Adreno8xx => Some(Self::Amd),
            GpuFamily::Mali | GpuFamily::Xclipse | GpuFamily::Powervr => Some(Self::Intel),
            GpuFamily::Other => None,
        }
    }

    pub fn tell(self, env: &mut Env) {
        tell_dxvk(&self.config(), env);
    }

    fn config(self) -> String {
        let (vendor, device, name) = match self {
            Self::Nvidia => ("10de", "1f08", "NVIDIA GeForce RTX 2060"),
            Self::Amd => ("1002", "163f", "AMD Custom GPU 0405:163F"),
            Self::Intel => ("8086", "9a49", "Intel(R) Iris(R) Xe Graphics"),
        };
        format!(
            "dxgi.customVendorId = {vendor};dxgi.customDeviceId = {device};\
             dxgi.customDeviceDesc = \"{name}\""
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lesson {
    pub identity: Option<Identity>,
    is_settled: bool,
}

const LESSON: &str = "identity.json";

impl Lesson {
    pub fn load(cache: &Path) -> Self {
        let bytes = fs::read(cache.join(LESSON)).unwrap_or_default();
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub fn save(&self, cache: &Path) -> io::Result<()> {
        fs::create_dir_all(cache)?;
        fs::write(cache.join(LESSON), serde_json::to_vec(self)?)
    }

    pub fn is_settled(&self) -> bool {
        self.is_settled
    }

    pub fn learn(&mut self, has_started: bool, gpu: GpuFamily) -> bool {
        if self.is_settled {
            return false;
        }
        let next = Identity::instead_of(gpu).filter(|_| self.identity.is_none() && !has_started);
        if !has_started {
            self.identity = next;
        }
        self.is_settled = next.is_none();
        next.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_takes_the_name_of_a_card_with_its_abilities() {
        let instead = Identity::instead_of(GpuFamily::Adreno8xx).unwrap();
        assert_eq!(
            instead.config(),
            "dxgi.customVendorId = 1002;dxgi.customDeviceId = 163f;\
             dxgi.customDeviceDesc = \"AMD Custom GPU 0405:163F\""
        );
        for gpu in [GpuFamily::Mali, GpuFamily::Xclipse, GpuFamily::Powervr] {
            assert_eq!(Identity::instead_of(gpu), Some(Identity::Intel));
        }
        assert_eq!(Identity::instead_of(GpuFamily::Other), None);
    }

    #[test]
    fn a_game_that_falls_is_tried_once_as_another_card() {
        let gpu = GpuFamily::Adreno8xx;
        let mut lesson = Lesson::default();
        assert!(lesson.learn(false, gpu));
        assert_eq!(lesson.identity, Some(Identity::Amd));
        assert!(!lesson.learn(true, gpu));
        assert!(!lesson.learn(false, gpu));
        assert_eq!(lesson.identity, Some(Identity::Amd));

        let mut lesson = Lesson::default();
        assert!(lesson.learn(false, gpu));
        assert!(!lesson.learn(false, gpu));
        assert_eq!(lesson.identity, None);
        assert!(!lesson.learn(false, gpu));

        let mut lesson = Lesson::default();
        assert!(!lesson.learn(true, gpu));
        assert!(!lesson.learn(false, gpu));
        assert_eq!(lesson.identity, None);
        assert!(!Lesson::default().learn(false, GpuFamily::Other));
    }

    #[test]
    fn what_was_learned_is_kept_with_the_game() {
        let folder = tempfile::tempdir().unwrap();
        let cache = folder.path().join("cache");
        assert_eq!(Lesson::load(&cache), Lesson::default());
        let mut lesson = Lesson::default();
        lesson.learn(false, GpuFamily::Mali);
        lesson.save(&cache).unwrap();
        assert_eq!(Lesson::load(&cache), lesson);
        assert_eq!(lesson.identity, Some(Identity::Intel));
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Which threads of a game make its images and its sound, after their names.
//!
//! The names were gathered by GHLP Cores on running games. Linux only keeps the first fifteen
//! bytes of a name.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Late sound crackles, and mixing it takes very little.
    Sound,
    /// Each image waits for it.
    Image,
    Input,
    /// Helps with the current image, with others like it.
    Helper,
}

const SOUND: &[&str] = &["audiomixer", "fmod mixer", "faudio_audio", "audio_client"];

const IMAGE: &[&str] = &[
    // Unreal Engine.
    "gamethread",
    "renderthread",
    "rhithread",
    "rhisubmission",
    "rhiinterrupt",
    // Unity.
    "unity main",
    "unitymain",
    "unitygfx",
    // The translation of Direct3D.
    "dxvk-submit",
    "dxvk-queue",
    "dxvk-cs",
    "vkd3d_queue",
    "vkd3d_fence",
    "vkd3d-swap",
    "submitthread",
    // Ours, which hands the images back to the game.
    "directec-presen",
];

const INPUT: &[&str] = &[
    "rawinput",
    "xinput",
    "wginput",
    "dinput",
    "hidinput",
    "input pol",
];

const HELPER: &[&str] = &["foreground wor", "job.worker"];

/// `None` for those that can wait, as most do: loading, compiling shaders ahead, network.
pub fn role(name: &str) -> Option<Role> {
    let name = name.to_ascii_lowercase();
    [
        (SOUND, Role::Sound),
        (IMAGE, Role::Image),
        (INPUT, Role::Input),
        (HELPER, Role::Helper),
    ]
    .into_iter()
    .find(|(names, _)| names.iter().any(|known| name.contains(known)))
    .map(|(_, role)| role)
}

impl Role {
    /// Never before the sound of Android itself (-16), nor long before its own images (-10).
    pub fn nice(self) -> i32 {
        match self {
            Self::Sound => -12,
            Self::Image | Self::Input => -10,
            Self::Helper => -4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engines_and_translators_are_recognised() {
        for (name, expected) in [
            ("GameThread", Some(Role::Image)),
            ("RenderThread 1", Some(Role::Image)),
            ("UnityGfxDeviceW", Some(Role::Image)),
            ("dxvk-submit", Some(Role::Image)),
            ("vkd3d_queue", Some(Role::Image)),
            ("AudioMixerRende", Some(Role::Sound)),
            ("Foreground Work", Some(Role::Helper)),
            ("Job.Worker 3", Some(Role::Helper)),
            ("Background Work", None),
            ("dxvk-shader-l", None),
            ("DevilMayCry4Spe", None),
        ] {
            assert_eq!(role(name), expected, "{name}");
        }
    }

    #[test]
    fn names_are_those_linux_can_show() {
        let known = [SOUND, IMAGE, INPUT, HELPER].concat();
        assert!(known.iter().all(|name| name.len() <= 15));
        assert!(known.iter().all(|name| *name == name.to_ascii_lowercase()));
    }

    #[test]
    fn sound_goes_first() {
        assert!(Role::Sound.nice() < Role::Image.nice());
        assert!(Role::Image.nice() < Role::Helper.nice());
        assert!(Role::Sound.nice() > -16);
    }
}

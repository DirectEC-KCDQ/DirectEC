// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Sound,
    Image,
    Input,
    Helper,
}

const SOUND: &[&str] = &["audiomixer", "fmod mixer", "faudio_audio", "audio_client"];

const IMAGE: &[&str] = &[
    "gamethread",
    "renderthread",
    "rhithread",
    "rhisubmission",
    "rhiinterrupt",
    "unity main",
    "unitymain",
    "unitygfx",
    "dxvk-submit",
    "dxvk-queue",
    "dxvk-cs",
    "vkd3d_queue",
    "vkd3d_fence",
    "vkd3d-swap",
    "submitthread",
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

pub fn parallel(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if background(&name) || matches!(role(&name), Some(Role::Sound | Role::Input | Role::Image)) {
        return false;
    }
    let protected = [
        "audio",
        "sound",
        "input",
        "present",
        "mixer",
        "display",
        "renderthread",
        "render thread",
        "swapchain",
        "compositor",
        "controller",
        "gamepad",
    ];
    !protected.iter().any(|part| name.contains(*part))
        && [
            "dispatcher",
            "job.worker",
            "jobworker",
            "job worker",
            "worker",
            "taskgraph",
            "task graph",
            "threadpool",
            "thread pool",
            "parallel",
            "poolthread",
            "foreground wor",
        ]
        .iter()
        .any(|part| name.contains(*part))
}

pub fn background(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "cache",
        "background",
        "backgr",
        "lowprio",
        "low prio",
        "bgworker",
        "bg worker",
        "bg_",
        "shader",
        "compil",
        "stream",
        "loading",
        "loader",
        "disk",
        "network",
        "telemetry",
        "logging",
        "garbage",
        "asyncio",
        "io worker",
        "ioworker",
        "fileworker",
        "fex:",
        "directec-",
        "winepool",
    ]
    .iter()
    .any(|part| name.contains(*part))
}

impl Role {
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

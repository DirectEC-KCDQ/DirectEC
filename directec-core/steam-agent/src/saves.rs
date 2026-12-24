// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use alloc::string::String;

pub const QUESTION: &str = ".saves";
pub const ANSWER: &str = ".keep";
pub const STOP: &str = ".stop";

const SAME: i32 = 2;
const IN_PROGRESS: i32 = 3;
const CHANGED_HERE: i32 = 5;
pub const DIFFERING: i32 = 7;

pub fn may_be_sent(state: i32) -> bool {
    matches!(state, SAME | CHANGED_HERE)
}

#[derive(Debug, Default)]
pub struct Calm {
    since: Option<u64>,
}

impl Calm {
    const KNOWN: u64 = 500;
    const UNKNOWN: u64 = 5_000;

    pub fn is_over(&mut self, now: u64, is_syncing: bool, state: i32) -> bool {
        if is_syncing || state == IN_PROGRESS {
            self.since = None;
            return false;
        }
        let is_known = may_be_sent(state) || state == DIFFERING;
        let enough = if is_known { Self::KNOWN } else { Self::UNKNOWN };
        now - *self.since.get_or_insert(now) >= enough
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Differing {
    pub here: u32,
    pub cloud: u32,
}

impl Differing {
    pub fn write(self) -> String {
        alloc::format!("{} {}\n", self.here, self.cloud)
    }

    pub fn read(bytes: &[u8]) -> Option<Self> {
        let line = core::str::from_utf8(bytes).ok()?.strip_suffix('\n')?;
        let (here, cloud) = line.split_once(' ')?;
        Some(Self {
            here: here.parse().ok()?,
            cloud: cloud.parse().ok()?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    Here,
    Cloud,
}

impl Keep {
    pub fn write(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Cloud => "cloud",
        }
    }

    pub fn read(bytes: &[u8]) -> Option<Self> {
        match bytes {
            b"here" => Some(Self::Here),
            b"cloud" => Some(Self::Cloud),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_read_once_it_is_whole() {
        let differing = Differing {
            here: 0,
            cloud: 1_798_131_798,
        };
        let text = differing.write();
        assert_eq!(Differing::read(text.as_bytes()), Some(differing));
        for size in 0..text.len() {
            assert_eq!(Differing::read(&text.as_bytes()[..size]), None);
        }
        assert_eq!(Differing::read(b"1 2 3\n"), None);
        assert_eq!(Differing::read(b"1 -2\n"), None);
    }

    #[test]
    fn newer_saves_of_the_cloud_are_never_replaced() {
        let sent: Vec<i32> = (-1..=9).filter(|&state| may_be_sent(state)).collect();
        assert_eq!(sent, [SAME, CHANGED_HERE]);
    }

    #[test]
    fn the_client_is_done_once_it_stays_calm() {
        let mut calm = Calm::default();
        assert!(!calm.is_over(0, false, SAME));
        assert!(!calm.is_over(100, true, IN_PROGRESS));
        assert!(!calm.is_over(9_000, false, IN_PROGRESS));
        assert!(!calm.is_over(9_050, false, SAME));
        assert!(!calm.is_over(9_500, false, SAME));
        assert!(calm.is_over(9_550, false, SAME));

        let mut calm = Calm::default();
        assert!(!calm.is_over(0, false, 4));
        assert!(!calm.is_over(4_999, false, 4));
        assert!(calm.is_over(5_000, false, 4));
    }

    #[test]
    fn nothing_but_an_answer_is_one() {
        for keep in [Keep::Here, Keep::Cloud] {
            assert_eq!(Keep::read(keep.write().as_bytes()), Some(keep));
        }
        assert_eq!(Keep::read(b""), None);
        assert_eq!(Keep::read(b"clou"), None);
    }
}

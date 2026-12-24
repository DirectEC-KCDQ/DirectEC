// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use alloc::string::String;

pub const QUESTION: &str = ".saves";
pub const ANSWER: &str = ".keep";
pub const STOP: &str = ".stop";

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
    fn nothing_but_an_answer_is_one() {
        for keep in [Keep::Here, Keep::Cloud] {
            assert_eq!(Keep::read(keep.write().as_bytes()), Some(keep));
        }
        assert_eq!(Keep::read(b""), None);
        assert_eq!(Keep::read(b"clou"), None);
    }
}

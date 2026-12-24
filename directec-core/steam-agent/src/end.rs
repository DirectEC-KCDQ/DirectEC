// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

const START: i32 = 16;
const SIGN_IN: i32 = 80;
const LAST: i32 = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Good,
    Broken,
    Client,
    Offline,
    SignIn(i32),
    Start(i32),
}

impl End {
    pub fn code(self) -> i32 {
        match self {
            Self::Good => 0,
            Self::Broken => 1,
            Self::Client => 3,
            Self::Offline => 4,
            Self::Start(error) => START + error.clamp(0, SIGN_IN - START - 1),
            Self::SignIn(reason) => SIGN_IN + reason.clamp(0, LAST - SIGN_IN),
        }
    }

    pub fn read(code: i32) -> Self {
        match code {
            0 => Self::Good,
            3 => Self::Client,
            4 => Self::Offline,
            START..SIGN_IN => Self::Start(code - START),
            SIGN_IN..=LAST => Self::SignIn(code - SIGN_IN),
            _ => Self::Broken,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_says_how_it_ended() {
        for end in [
            End::Good,
            End::Broken,
            End::Client,
            End::Offline,
            End::SignIn(0),
            End::SignIn(84),
            End::Start(0),
            End::Start(50),
        ] {
            assert_eq!(End::read(end.code()), end);
        }
        assert_eq!(End::read(End::Start(1_000).code()), End::Start(63));
        assert_eq!(End::read(End::SignIn(-1).code()), End::SignIn(0));
        assert_eq!(End::read(137 - 256), End::Broken);
    }
}

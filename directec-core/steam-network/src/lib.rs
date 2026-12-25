// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![forbid(unsafe_code)]

mod account;
mod client;
mod content;
mod interface;
mod library;
mod live;
mod manifest;
mod messages;
mod official;
mod socket;

pub use account::{Guard, GuardKind, Session, SignIn, Step};
pub use client::Client;
pub use content::{Choice, Depots, Installation};
pub use directec_content::{Progress, Web};
pub use interface::{Interface, Place};
pub use library::{Game, GameDepot, Library, LogoPlace, Look};
pub use live::{Event, Letter, Live, PlayTime, WebSession};
pub use official::Official;

use directec_content as pieces;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code(pub i32);

impl Code {
    const OK: Self = Self(1);
    const NO_CONNECTION: Self = Self(3);
    const INVALID_PASSWORD: Self = Self(5);
    const LOGGED_ELSEWHERE: Self = Self(6);
    const FILE_NOT_FOUND: Self = Self(9);
    const ACCESS_DENIED: Self = Self(15);
    const TIMEOUT: Self = Self(16);
    const SERVICE_UNAVAILABLE: Self = Self(20);
    const EXPIRED: Self = Self(27);
    const TRY_ANOTHER_SERVER: Self = Self(48);
    const DUPLICATE_REQUEST: Self = Self(29);
    const INVALID_CODE: Self = Self(65);
    const RATE_LIMIT: Self = Self(84);
    const TWO_FACTOR_MISMATCH: Self = Self(88);

    fn check(code: Option<i32>, what: &'static str) -> Result<()> {
        match Self(code.unwrap_or(2)) {
            Self::OK => Ok(()),
            code => Err(Error::Steam(code, what)),
        }
    }
}

#[derive(Debug)]
pub enum Error {
    Network(String),
    Steam(Code, &'static str),
    Unexpected(String),
    Content(pieces::Error),
}

impl Error {
    fn is_passing(&self) -> bool {
        match self {
            Self::Network(_) => true,
            Self::Steam(code, _) => [
                Code::NO_CONNECTION,
                Code::TIMEOUT,
                Code::SERVICE_UNAVAILABLE,
                Code::TRY_ANOTHER_SERVER,
            ]
            .contains(code),
            _ => false,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Network(_) | Self::Content(pieces::Error::Network(_)) => "offline",
            Self::Steam(code, _) => match *code {
                Code::INVALID_PASSWORD => "wrong-password",
                Code::INVALID_CODE | Code::TWO_FACTOR_MISMATCH => "wrong-code",
                Code::ACCESS_DENIED => "steam-refused",
                Code::EXPIRED | Code::FILE_NOT_FOUND => "sign-in-expired",
                Code::RATE_LIMIT => "too-many-tries",
                Code::LOGGED_ELSEWHERE => "signed-in-elsewhere",
                _ => "steam-refused",
            },
            Self::Unexpected(_) => "store-changed",
            Self::Content(error) => match error {
                pieces::Error::NoRoom(_) => "storage-full",
                pieces::Error::Io(error) if error.kind() == std::io::ErrorKind::FileTooLarge => {
                    "file-too-large"
                }
                pieces::Error::Cancelled => "cancelled",
                pieces::Error::Refused(_) => "steam-refused",
                pieces::Error::Io(_) => "io",
                _ => "damaged-download",
            },
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Network(text) => write!(f, "network: {text}"),
            Self::Steam(Code(code), what) => write!(f, "{what}: Steam answers {code}"),
            Self::Unexpected(text) => write!(f, "unexpected: {text}"),
            Self::Content(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<pieces::Error> for Error {
    fn from(error: pieces::Error) -> Self {
        Self::Content(error)
    }
}

impl From<prost::DecodeError> for Error {
    fn from(error: prost::DecodeError) -> Self {
        Self::Unexpected(error.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

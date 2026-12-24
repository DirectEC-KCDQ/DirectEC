// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![forbid(unsafe_code)]

mod account;
mod client;
mod content;
mod library;
mod manifest;
mod messages;
mod official;
mod servers;
mod socket;
mod web;

pub use account::{Guard, GuardKind, Session, SignIn, Step};
pub use client::Client;
pub use content::{Choice, Depots, Installation};
pub use library::{Game, GameDepot, Library};
pub use official::Official;
pub use web::Web;

use directec_content as pieces;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code(pub i32);

impl Code {
    const OK: Self = Self(1);
    const INVALID_PASSWORD: Self = Self(5);
    const LOGGED_ELSEWHERE: Self = Self(6);
    const FILE_NOT_FOUND: Self = Self(9);
    const ACCESS_DENIED: Self = Self(15);
    const EXPIRED: Self = Self(27);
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

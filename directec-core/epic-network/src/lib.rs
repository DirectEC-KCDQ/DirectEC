// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![forbid(unsafe_code)]

mod account;
mod content;
mod library;
mod manifest;
mod service;

pub use account::Session;
pub use content::{Build, Installed, Place};
pub use library::{Extension, Game};
pub use service::{Epic, Hosts};

use directec_content as pieces;

#[derive(Debug)]
pub enum Error {
    Refused(String),
    Unexpected(String),
    Content(pieces::Error),
}

impl Error {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Refused(code) => {
                let last = code.rsplit('.').next().unwrap_or_default();
                match last {
                    "authorization_code_not_found" => "wrong-code",
                    "invalid_refresh_token"
                    | "token_verification_failed"
                    | "invalid_token"
                    | "missing_access_token" => "sign-in-expired",
                    "corrective_action_required" => "epic-asks",
                    _ => "epic-refused",
                }
            }
            Self::Unexpected(_) => "store-changed",
            Self::Content(error) => match error {
                pieces::Error::Network(_) => "offline",
                pieces::Error::NoRoom(_) => "storage-full",
                pieces::Error::Io(error) if error.kind() == std::io::ErrorKind::FileTooLarge => {
                    "file-too-large"
                }
                pieces::Error::Cancelled => "cancelled",
                pieces::Error::Refused(_) => "epic-refused",
                pieces::Error::Io(_) => "io",
                pieces::Error::Damaged(_) | pieces::Error::UnsafeName(_) => "damaged-download",
            },
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Refused(code) => write!(f, "refused by Epic: {code}"),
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

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Content(error.into())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

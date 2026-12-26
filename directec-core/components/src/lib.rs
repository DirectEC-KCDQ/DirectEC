// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![forbid(unsafe_code)]

pub mod archive;
mod authors;
mod cabinet;
mod compound;
mod kind;
mod modules;
mod opening;
mod profile;
mod registrations;
mod store;
mod traits;

pub use archive::{sha256_file, Format, Limits};
pub use kind::Kind;
pub use modules::{modules, Category, Module};
pub use profile::{FileMapping, PackageInfo, Target, WineLayout};
pub use registrations::{registrations, Data, Registration};
pub use store::{Component, InstallRequest, Progress, Store};
pub use traits::Trait;

use std::path::PathBuf;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    UnknownFormat,
    UnsafePath(String),
    TooLarge(&'static str),
    HashMismatch { expected: String, actual: String },
    BadMetadata(String),
    UnsupportedKind(String),
    MissingFile(PathBuf),
    NoWayland,
    NotInstalled(String),
    Cancelled,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::UnknownFormat => f.write_str("unrecognised archive format"),
            Self::UnsafePath(p) => write!(f, "archive entry escapes its directory: {p}"),
            Self::TooLarge(what) => write!(f, "archive exceeds the {what} limit"),
            Self::HashMismatch { expected, actual } => {
                write!(f, "SHA-256 mismatch: expected {expected}, got {actual}")
            }
            Self::BadMetadata(why) => write!(f, "invalid package metadata: {why}"),
            Self::UnsupportedKind(kind) => write!(f, "unsupported component type: {kind}"),
            Self::MissingFile(p) => write!(f, "file listed but absent: {}", p.display()),
            Self::NoWayland => f.write_str("this Wine has no Wayland driver"),
            Self::NotInstalled(id) => write!(f, "component not installed: {id}"),
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

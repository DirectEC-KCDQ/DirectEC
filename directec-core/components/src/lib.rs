// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Runtime component store.
//!
//! Every component (Proton, DXVK, VKD3D-Proton, FEX, GPU drivers…) is an
//! immutable directory under `<root>/<kind>/<id>/`. Installing is atomic: files
//! are unpacked in a staging directory which is renamed into place once the
//! whole archive has been validated, so a crash never leaves half a component.
//!
//! Archives come from the network or from the player's storage and are treated
//! as hostile: see [`archive`] for the checks.

#![forbid(unsafe_code)]

pub mod archive;
mod authors;
mod cabinet;
mod kind;
mod modules;
mod profile;
mod store;

pub use archive::{sha256_file, Format, Limits};
pub use kind::Kind;
pub use modules::{modules, Module};
pub use profile::{FileMapping, PackageInfo, Target, WineLayout};
pub use store::{Component, InstallRequest, Progress, Store};

use std::path::PathBuf;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// The file is not a WCP, a ZIP or a tarball.
    UnknownFormat,
    /// An entry tries to leave the component directory.
    UnsafePath(String),
    /// Entry count or unpacked size above the configured limits.
    TooLarge(&'static str),
    HashMismatch {
        expected: String,
        actual: String,
    },
    /// No `profile.json` / `meta.json`, or an unusable one.
    BadMetadata(String),
    /// The package type is not one DirectEC knows how to use.
    UnsupportedKind(String),
    MissingFile(PathBuf),
    /// A Wine that can only draw on an X server, which DirectEC does not have.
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

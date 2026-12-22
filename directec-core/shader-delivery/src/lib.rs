// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Direct Shader Delivery.
//!
//! Games compile their shaders while they are being played, which freezes the image. What
//! the driver of a phone compiles is useless to another one, so DirectEC keeps the
//! *recipes*: the shaders in the common language of Vulkan and the state of the pipelines,
//! as Fossilize does for Steam. Each phone compiles them itself, before the game starts.
//!
//! - [`library`]: the recipes of a game on this phone, recorded or received;
//! - [`runner`]: compiles them, in a process of its own which the driver may crash;
//! - [`contribution`]: the `.zip` a player shares;
//! - [`packs`]: recipes cut in small files, those used first in the first ones;
//! - [`pool`]: what the community shared, checked by the workflow of the repository;
//! - [`manifest`]: what is published, signed.
//!
//! Everything that comes from someone else is treated as hostile. See docs/adr/0005.

#![forbid(unsafe_code)]

pub mod contribution;
pub mod foz;
pub mod library;
pub mod manifest;
pub mod packs;
pub mod pool;
pub mod profile;
pub mod recipes;
pub mod runner;
pub mod spirv;

use std::path::PathBuf;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// Not an archive of Fossilize, or one of another version.
    UnknownFormat,
    /// The recipe with this key is not what it claims to be.
    Damaged(String),
    /// A pipeline needs something that is not there.
    Missing(String),
    /// A size, or a number, above the limits.
    TooLarge(&'static str),
    BadManifest(String),
    /// Not signed by the keeper of the library.
    BadSignature,
    BadArchive(String),
    /// The driver cannot be used, or the program that compiles is missing.
    NoDriver(String),
    NothingToShare,
    File(PathBuf),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O error: {error}"),
            Self::UnknownFormat => f.write_str("not an archive of recipes"),
            Self::Damaged(what) => write!(f, "damaged recipe: {what}"),
            Self::Missing(what) => write!(f, "incomplete recipe: {what}"),
            Self::TooLarge(what) => write!(f, "above the limit: {what}"),
            Self::BadManifest(reason) => write!(f, "invalid manifest: {reason}"),
            Self::BadSignature => f.write_str("invalid signature"),
            Self::BadArchive(reason) => write!(f, "invalid contribution: {reason}"),
            Self::NoDriver(reason) => write!(f, "nothing can be compiled: {reason}"),
            Self::NothingToShare => f.write_str("nothing to share"),
            Self::File(path) => write!(f, "missing file: {}", path.display()),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<zip::result::ZipError> for Error {
    fn from(error: zip::result::ZipError) -> Self {
        match error {
            zip::result::ZipError::Io(error) => Self::Io(error),
            error => Self::BadArchive(error.to_string()),
        }
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(bytes))
}

/// Names become folders, files and parts of URLs.
pub(crate) fn is_plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || ".-_".contains(c))
}

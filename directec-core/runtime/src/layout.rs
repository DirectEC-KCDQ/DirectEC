// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub files: PathBuf,
    pub native_libs: PathBuf,
}

impl Layout {
    pub fn new(files: impl Into<PathBuf>, native_libs: impl Into<PathBuf>) -> Self {
        Self {
            files: files.into(),
            native_libs: native_libs.into(),
        }
    }

    pub fn components(&self) -> PathBuf {
        self.files.join("components")
    }

    pub fn anti_cheats(&self) -> PathBuf {
        self.files.join("anticheat")
    }

    pub fn prefixes(&self) -> PathBuf {
        self.files.join("prefixes")
    }

    pub fn base(&self, wine: &str, mono: &str) -> PathBuf {
        let name = match mono {
            "" => wine.to_owned(),
            mono => format!("{wine}+{mono}"),
        };
        self.bases().join(name)
    }

    pub fn bases(&self) -> PathBuf {
        self.files.join("windows")
    }

    pub fn workshop(&self) -> PathBuf {
        self.bases().join(".first")
    }

    pub fn run(&self) -> PathBuf {
        self.files.join("run")
    }

    pub fn tmp(&self) -> PathBuf {
        self.files.join("tmp")
    }

    pub fn logs(&self) -> PathBuf {
        self.files.join("logs")
    }

    pub fn shims(&self) -> PathBuf {
        self.files.join("shims")
    }

    pub fn cache(&self, fingerprint: &str) -> PathBuf {
        self.caches().join(fingerprint)
    }

    pub fn caches(&self) -> PathBuf {
        self.files.join("cache")
    }

    pub const SHIMS: [(&'static str, &'static str); 4] = [
        ("libvulkan.so.1", "libdirectec_vulkan.so"),
        ("libasound.so", "libdirectec_alsa.so"),
        ("libSDL2-2.0.so", "libdirectec_sdl.so"),
        ("libSDL2-2.0.so.0", "libdirectec_sdl.so"),
    ];

    pub fn prepare(&self) -> std::io::Result<()> {
        for directory in [
            self.components(),
            self.prefixes(),
            self.run(),
            self.tmp(),
            self.logs(),
            self.shims(),
        ] {
            std::fs::create_dir_all(directory)?;
        }
        for (name, library) in Self::SHIMS {
            replace_link(&self.native_libs.join(library), &self.shims().join(name))?;
        }
        Ok(())
    }
}

#[cfg(unix)]
pub(crate) fn replace_link(target: &Path, link: &Path) -> std::io::Result<()> {
    if std::fs::read_link(link).is_ok_and(|current| current == target) {
        return Ok(());
    }
    match std::fs::remove_file(link) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    std::os::unix::fs::symlink(target, link)
}

#[cfg(not(unix))]
pub(crate) fn replace_link(target: &Path, link: &Path) -> std::io::Result<()> {
    std::fs::write(link, target.to_string_lossy().as_bytes())
}

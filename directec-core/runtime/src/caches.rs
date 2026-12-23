// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use std::path::Path;
use std::{fs, io};

const LARGEST_MESA_CACHE: u64 = 512 << 20;

pub fn trim_shaders(gpu: &Path) -> io::Result<()> {
    trim_to(gpu, LARGEST_MESA_CACHE)
}

fn trim_to(gpu: &Path, limit: u64) -> io::Result<()> {
    let single = gpu.join("mesa_shader_cache_sf");
    if !single.is_dir() {
        return Ok(());
    }
    let mut size = 0;
    for entry in fs::read_dir(&single)? {
        size += entry?.metadata()?.len();
    }
    if size > limit {
        fs::remove_dir_all(&single)?;
    }
    let former = gpu.join("mesa_shader_cache");
    if former.is_dir() {
        fs::remove_dir_all(former)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shaders_of_mesa_start_again_once_they_are_too_large() {
        let folder = tempfile::tempdir().unwrap();
        let single = folder.path().join("mesa_shader_cache_sf");
        let former = folder.path().join("mesa_shader_cache/ab");
        fs::create_dir_all(&former).unwrap();
        trim_to(folder.path(), 10).unwrap();
        assert!(former.is_dir());
        fs::create_dir_all(&single).unwrap();
        fs::write(single.join("foz_cache.foz"), [0; 10]).unwrap();
        trim_to(folder.path(), 10).unwrap();
        assert!(single.is_dir() && !former.exists());
        fs::write(single.join("foz_cache_idx.foz"), [0; 1]).unwrap();
        trim_to(folder.path(), 10).unwrap();
        assert!(!single.exists());
    }
}

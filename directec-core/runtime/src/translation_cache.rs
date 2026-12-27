// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::environment::Env;
use std::cmp::Reverse;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const SWITCH: &str = "FEX_DISKCACHE";
const LOCATION: &str = "FEX_DISKCACHEPATH";
const LIMIT: &str = "FEX_DISKCACHEMAXFILESIZE";

const CHOICE: &str = "options-";

const STAMP: &str = "used";

const INDEX: &str = "_idx";

const KEPT_FOR_OTHERS: u64 = 1 << 30;

const USUAL_LIMIT: u64 = 1 << 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationCache {
    folder: PathBuf,
    limit: u64,
}

impl TranslationCache {
    pub(crate) fn choose(fex: Option<&str>, all: &Path, env: &mut Env) -> Option<Self> {
        let is_ours = env.get(LOCATION).is_some_and(|path| Path::new(path) == all);
        if !is_ours || env.get(SWITCH).is_none_or(|on| on != "1") {
            return None;
        }
        let mut hasher = DefaultHasher::new();
        fex?.hash(&mut hasher);
        let options = env.iter().filter(|(name, _)| name.starts_with("FEX_"));
        for option in options.filter(|(name, _)| !name.starts_with(SWITCH)) {
            option.hash(&mut hasher);
        }
        let folder = all.join(format!("{CHOICE}{:016x}", hasher.finish()));
        env.insert(LOCATION.into(), format!("{}/", folder.to_string_lossy()));
        let limit = env.get(LIMIT).and_then(|limit| limit.trim().parse().ok());
        let limit = limit.unwrap_or(USUAL_LIMIT);
        Some(Self { folder, limit })
    }

    pub fn prepare(&self) -> io::Result<()> {
        let all = self.folder.parent().unwrap_or(&self.folder);
        fs::create_dir_all(&self.folder)?;
        fs::write(self.folder.join(STAMP), "1")?;
        let mut others = Vec::new();
        for entry in fs::read_dir(all)? {
            let entry = entry?;
            let path = entry.path();
            if path == self.folder {
                continue;
            }
            if entry.file_name().to_string_lossy().starts_with(CHOICE) {
                let stamp = fs::metadata(path.join(STAMP)).or_else(|_| entry.metadata())?;
                others.push((stamp.modified()?, path));
            } else {
                self.adopt(&path)?;
            }
        }
        for path in beyond(KEPT_FOR_OTHERS, others) {
            fs::remove_dir_all(path)?;
        }
        self.restrain()
    }

    fn restrain(&self) -> io::Result<()> {
        for bucket in fs::read_dir(&self.folder)?.flatten() {
            let Ok(files) = fs::read_dir(bucket.path()) else {
                continue;
            };
            let files: Vec<_> = files.flatten().map(|file| file.path()).collect();
            for path in files {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let Some(stem) = name.strip_suffix(".foz") else {
                    continue;
                };
                let is_index = stem.ends_with(INDEX);
                if is_index || fs::metadata(&path)?.len() / 2 < self.limit {
                    continue;
                }
                let index = path.with_file_name(format!("{stem}{INDEX}.foz"));
                fs::remove_file(&path)?;
                match fs::remove_file(index) {
                    Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn adopt(&self, old: &Path) -> io::Result<()> {
        let mine = self.folder.join(old.file_name().unwrap_or_default());
        if !old.is_dir() || mine.exists() {
            return if old.is_dir() {
                fs::remove_dir_all(old)
            } else {
                fs::remove_file(old)
            };
        }
        let mut files = Vec::new();
        for entry in fs::read_dir(old)? {
            let entry = entry?;
            files.push((entry.metadata()?.modified()?, entry.path()));
        }
        for path in beyond(KEPT_FOR_OTHERS, files) {
            fs::remove_file(path)?;
        }
        fs::rename(old, mine)
    }
}

fn beyond(limit: u64, mut dated: Vec<(SystemTime, PathBuf)>) -> impl Iterator<Item = PathBuf> {
    dated.sort_by_key(|(date, _)| Reverse(*date));
    let mut kept = 0;
    dated.into_iter().filter_map(move |(_, path)| {
        kept += size_of(&path);
        (kept > limit).then_some(path)
    })
}

fn size_of(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return fs::metadata(path).map_or(0, |file| file.len());
    };
    entries.flatten().map(|entry| size_of(&entry.path())).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::time::Duration;

    fn choose(all: &Path, version: &str, order: &str) -> Option<TranslationCache> {
        let mut env: Env = [
            (SWITCH.into(), "1".into()),
            (LOCATION.into(), format!("{}/", all.to_string_lossy())),
            ("FEX_TSOENABLED".into(), order.into()),
            ("DXVK_HUD".into(), order.into()),
        ]
        .into();
        let cache = TranslationCache::choose(Some(version), all, &mut env)?;
        assert_eq!(
            env[LOCATION],
            format!("{}/", cache.folder.to_string_lossy())
        );
        Some(cache)
    }

    fn write(path: &Path, mb: u64, age: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let file = File::create(path).unwrap();
        file.set_len(mb << 20).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(age))
            .unwrap();
    }

    #[test]
    fn each_choice_has_its_folder() {
        let all = Path::new("/cache/cpu/fex");
        assert_eq!(choose(all, "fex-1", "1"), choose(all, "fex-1", "1"));
        assert_ne!(choose(all, "fex-1", "1"), choose(all, "fex-1", "0"));
        assert_ne!(choose(all, "fex-1", "1"), choose(all, "fex-2", "1"));
        for (name, value) in [(LOCATION, "/elsewhere/"), (SWITCH, "0")] {
            let mut env: Env = [
                (SWITCH.into(), "1".into()),
                (LOCATION.into(), "/cache/cpu/fex/".into()),
            ]
            .into();
            env.insert(name.into(), value.into());
            let before = env.clone();
            assert_eq!(TranslationCache::choose(Some("fex-1"), all, &mut env), None);
            assert_eq!(env, before);
        }
    }

    #[test]
    fn the_choices_that_no_longer_serve_go_first() {
        let root = tempfile::tempdir().unwrap();
        let caches = ["1", "2", "3", "4"].map(|order| choose(root.path(), "fex-1", order).unwrap());
        for (cache, age) in caches.iter().zip([10, 30, 20, 40]) {
            write(&cache.folder.join("0123/RWCacheDB_1.foz"), 600, age);
            write(&cache.folder.join(STAMP), 0, age);
        }
        caches[1].prepare().unwrap();
        let left = caches.each_ref().map(|cache| cache.folder.exists());
        assert_eq!(left, [true, true, false, false]);
        assert!(caches[1].folder.join("0123/RWCacheDB_1.foz").exists());
    }

    #[test]
    fn a_cache_far_beyond_its_limit_starts_again() {
        let root = tempfile::tempdir().unwrap();
        let cache = choose(root.path(), "fex-1", "1").unwrap();
        let file = |name: &str| cache.folder.join("0123").join(name);
        write(&file("RWCacheDB_1.foz"), 9_000, 1);
        write(&file("RWCacheDB_1_idx.foz"), 1_200, 1);
        write(&file("RWCacheDB_2.foz"), 1_100, 1);
        write(&file("RWCacheDB_2_idx.foz"), 140, 1);
        write(&file("RWCacheDB_3.foz"), 1_000, 1);
        write(&file("RWCacheDB_3_idx.foz"), 3_000, 1);
        cache.prepare().unwrap();
        assert!(file("RWCacheDB_3.foz").exists());
        assert!(file("RWCacheDB_3_idx.foz").exists());
        assert!(!file("RWCacheDB_1.foz").exists());
        assert!(!file("RWCacheDB_1_idx.foz").exists());
        assert!(file("RWCacheDB_2.foz").exists());
        assert!(file("RWCacheDB_2_idx.foz").exists());
    }

    #[test]
    fn the_limit_of_the_player_is_the_one_that_counts() {
        let root = tempfile::tempdir().unwrap();
        let mut env: Env = [
            (SWITCH.into(), "1".into()),
            (LOCATION.into(), root.path().to_string_lossy().into_owned()),
            (LIMIT.into(), (4_u64 << 30).to_string()),
        ]
        .into();
        let cache = TranslationCache::choose(Some("fex-1"), root.path(), &mut env).unwrap();
        let file = cache.folder.join("0123/RWCacheDB_1.foz");
        write(&file, 5_000, 1);
        cache.prepare().unwrap();
        assert!(file.exists());
        write(&file, 9_000, 1);
        cache.prepare().unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn the_former_folder_is_taken_over_without_its_oldest_files() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("159dbdfc099a68b2");
        for (name, age) in [("a.foz", 30), ("b.foz", 20), ("c.foz", 10)] {
            write(&old.join(name), 500, age);
        }
        let cache = choose(root.path(), "fex-1", "1").unwrap();
        cache.prepare().unwrap();
        assert!(!old.exists());
        let mine = cache.folder.join("159dbdfc099a68b2");
        let left = ["a.foz", "b.foz", "c.foz"].map(|name| mine.join(name).exists());
        assert_eq!(left, [false, true, true]);
        cache.prepare().unwrap();
        assert!(mine.join("c.foz").exists());
    }
}

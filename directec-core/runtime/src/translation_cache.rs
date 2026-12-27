// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::environment::Env;
use std::borrow::Cow;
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

const WRITTEN: &str = "RWCacheDB_";

const INDEX: &str = "_idx";

const KEPT_FOR_OTHERS: u64 = 1 << 30;

const USUAL_LIMIT: u64 = 16 << 30;

const CAUTIOUS_LIMIT: u64 = 1 << 30;

const SPARE_ROOM: u64 = 6 << 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationCache {
    folder: PathBuf,
    limit: u64,
    effective: u64,
    available: Option<u64>,
}

impl TranslationCache {
    pub(crate) fn choose(fex: Option<&str>, all: &Path, env: &mut Env) -> Option<Self> {
        Self::choose_with_room(fex, all, env, free_room(all))
    }

    fn choose_with_room(
        fex: Option<&str>,
        all: &Path,
        env: &mut Env,
        available: Option<u64>,
    ) -> Option<Self> {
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
        let told = fitting(limit, available);
        env.insert(LIMIT.into(), told.to_string());
        Some(Self {
            folder,
            limit,
            effective: told,
            available,
        })
    }

    pub fn prepare(&self) -> io::Result<()> {
        self.prepare_with(|line| eprintln!("{line}"))
    }

    pub fn prepare_with(&self, mut note: impl FnMut(&str)) -> io::Result<()> {
        let all = self.folder.parent().unwrap_or(&self.folder);
        fs::create_dir_all(&self.folder)?;
        if fs::symlink_metadata(&self.folder)?.file_type().is_symlink() {
            return Err(io::Error::other("linked cache folder"));
        }
        let stamp = self.folder.join(STAMP);
        if stamp.is_symlink() {
            return Err(io::Error::other("linked cache stamp"));
        }
        fs::write(stamp, "1")?;
        let available = self
            .available
            .map_or_else(|| "unknown".into(), |n| n.to_string());
        note(&format!("translation-cache requested_bytes={} effective_bytes={} available_bytes={} reserve_bytes={SPARE_ROOM}",
            self.limit, self.effective, available));
        let own = self
            .folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let mut others = Vec::new();
        for entry in fs::read_dir(all)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let path = entry.path();
            let name = entry.file_name();
            if name.to_string_lossy().starts_with(&*own) {
                continue;
            }
            if name.to_string_lossy().starts_with(CHOICE) {
                let stamp = fs::metadata(path.join(STAMP)).or_else(|_| entry.metadata())?;
                others.push((stamp.modified()?, path));
            } else {
                self.adopt(&path, &mut note)?;
            }
        }
        for path in beyond(KEPT_FOR_OTHERS, others) {
            let bytes = size_of(&path);
            fs::remove_dir_all(&path)?;
            note(&format!(
                "translation-cache removed={} bytes={bytes} reason=inactive-budget",
                path.display()
            ));
        }
        self.inventory(&self.folder, "game", self.effective, &mut note)?;
        let client = self.folder.with_file_name(format!("{own}-client"));
        if client.is_dir() && !client.is_symlink() {
            self.inventory(&client, "client", self.effective.min(1 << 30), &mut note)?;
        }
        Ok(())
    }

    fn inventory(
        &self,
        dir: &Path,
        owner: &str,
        cap: u64,
        note: &mut impl FnMut(&str),
    ) -> io::Result<()> {
        let mut code = 0_u64;
        let mut indexes = 0_u64;
        let requested = if owner == "client" {
            self.limit.min(1 << 30)
        } else {
            self.limit
        };
        for bucket in fs::read_dir(dir)? {
            let bucket = bucket?;
            if !bucket.file_type()?.is_dir() {
                continue;
            }
            let mut files = Vec::new();
            for entry in fs::read_dir(bucket.path())? {
                let entry = entry?;
                if entry.file_type()?.is_file()
                    && entry.path().extension().is_some_and(|ext| ext == "foz")
                {
                    files.push(entry.path());
                }
            }
            for path in files.iter().filter(|p| !is_index(p)) {
                let bytes = fs::metadata(path)?.len();
                let writable = stem_of(path).starts_with(WRITTEN);
                if writable && requested != 0 && bytes / 2 >= requested {
                    let index = index_of(path);
                    let index_bytes = size_of(&index);
                    forget(path)?;
                    note(&format!("translation-cache owner={owner} removed={} bytes={bytes} index_bytes={index_bytes} reason=requested-limit", path.display()));
                    continue;
                }
                let decision = if !writable {
                    "read-only"
                } else if bytes >= cap {
                    "keep-no-growth"
                } else {
                    "keep-can-grow"
                };
                code = code.saturating_add(bytes);
                note(&format!("translation-cache owner={owner} file={} bytes={bytes} effective_bytes={cap} decision={decision}", path.display()));
            }
            for path in files.iter().filter(|p| is_index(p)) {
                match fs::metadata(path) {
                    Ok(meta) => {
                        indexes = indexes.saturating_add(meta.len());
                        note(&format!(
                            "translation-cache owner={owner} index={} bytes={}",
                            path.display(),
                            meta.len()
                        ));
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
            }
        }
        note(&format!("translation-cache owner={owner} requested_bytes={requested} effective_bytes={cap} code_bytes={code} index_bytes={indexes} used_bytes={}", code.saturating_add(indexes)));
        Ok(())
    }

    fn adopt(&self, old: &Path, note: &mut impl FnMut(&str)) -> io::Result<()> {
        let mine = self.folder.join(old.file_name().unwrap_or_default());
        if mine.exists() || mine.is_symlink() {
            note(&format!(
                "translation-cache kept={} reason=legacy-collision",
                old.display()
            ));
            return Ok(());
        }
        let mut files = Vec::new();
        for entry in fs::read_dir(old)? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && entry.path().extension().is_some_and(|ext| ext == "foz")
                && !is_index(&entry.path())
                && !stem_of(&entry.path()).starts_with(WRITTEN)
            {
                files.push((entry.metadata()?.modified()?, entry.path()));
            }
        }
        for path in beyond(KEPT_FOR_OTHERS, files) {
            let bytes = size_of(&path);
            let index_bytes = size_of(&index_of(&path));
            forget(&path)?;
            note(&format!("translation-cache removed={} bytes={bytes} index_bytes={index_bytes} reason=legacy-budget", path.display()));
        }
        fs::rename(old, mine)
    }
}

fn fitting(asked: u64, free: Option<u64>) -> u64 {
    let Some(free) = free else {
        return asked.min(CAUTIOUS_LIMIT);
    };
    asked.min(free.saturating_sub(SPARE_ROOM) / 16 * 7)
}

#[cfg(unix)]
fn free_room(folder: &Path) -> Option<u64> {
    let disk = folder.ancestors().find(|folder| folder.exists())?;
    let room = rustix::fs::statvfs(disk).ok()?;
    Some(room.f_bavail.saturating_mul(room.f_frsize))
}

#[cfg(not(unix))]
fn free_room(_: &Path) -> Option<u64> {
    None
}

fn stem_of(path: &Path) -> Cow<'_, str> {
    path.file_stem().unwrap_or_default().to_string_lossy()
}

fn is_index(path: &Path) -> bool {
    stem_of(path).ends_with(INDEX)
}

fn index_of(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}{INDEX}.foz", stem_of(path)))
}

fn forget(path: &Path) -> io::Result<()> {
    let index = index_of(path);
    for file in [path, &index] {
        match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn beyond(limit: u64, mut dated: Vec<(SystemTime, PathBuf)>) -> impl Iterator<Item = PathBuf> {
    dated.sort_by_key(|(date, _)| Reverse(*date));
    let mut kept = 0_u64;
    dated.into_iter().filter_map(move |(_, path)| {
        kept = kept.saturating_add(size_of(&path));
        (kept > limit).then_some(path)
    })
}

fn size_of(path: &Path) -> u64 {
    if path.is_symlink() {
        return 0;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return fs::metadata(path).map_or(0, |file| file.len());
    };
    entries
        .flatten()
        .map(|entry| size_of(&entry.path()))
        .fold(0, u64::saturating_add)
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

    fn choose_within(limit: Option<u64>, all: &Path) -> (TranslationCache, Env) {
        let mut env: Env = [
            (SWITCH.into(), "1".into()),
            (LOCATION.into(), all.to_string_lossy().into_owned()),
        ]
        .into();
        env.extend(limit.map(|limit| (LIMIT.into(), limit.to_string())));
        let cache = TranslationCache::choose(Some("fex-1"), all, &mut env).unwrap();
        (cache, env)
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
        let folder = |version, order| choose(all, version, order).unwrap().folder;
        assert_eq!(folder("fex-1", "1"), folder("fex-1", "1"));
        assert_ne!(folder("fex-1", "1"), folder("fex-1", "0"));
        assert_ne!(folder("fex-1", "1"), folder("fex-2", "1"));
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
    fn the_client_of_this_choice_keeps_its_code() {
        let root = tempfile::tempdir().unwrap();
        let (cache, _) = choose_within(None, root.path());
        let folder = cache.folder.to_string_lossy().into_owned();
        let pages = PathBuf::from(format!("{folder}-client/0123/RWCacheDB_1.foz"));
        write(&pages, 1_100, 1);
        let former = root
            .path()
            .join("options-0123456789abcdef-client/0123/a.foz");
        write(&former, 1_100, 1);
        cache.prepare().unwrap();
        assert!(pages.exists());
        assert!(!former.exists());
    }

    #[test]
    fn a_large_game_keeps_all_its_code() {
        let root = tempfile::tempdir().unwrap();
        let (cache, env) = choose_within(None, root.path());
        let told: u64 = env[LIMIT].parse().unwrap();
        assert!(told <= USUAL_LIMIT);
        let wukong = cache.folder.join("0123/RWCacheDB_1.foz");
        write(&wukong, 9_700, 1);
        cache.prepare().unwrap();
        assert!(wukong.exists());
        assert_eq!(fitting(USUAL_LIMIT, Some(200 << 30)), 16 << 30);
    }

    #[test]
    fn the_phone_is_never_filled() {
        for free in [1_u64, 6, 7, 16, 26, 36, 46, 200].map(|gb| gb << 30) {
            let both = fitting(64 << 30, Some(free)) * 2;
            assert!(both / 7 * 8 <= free.saturating_sub(6 << 30), "{free}");
        }
        assert_eq!(fitting(16 << 30, Some(1 << 30)), 0);
        assert_eq!(fitting(16 << 30, Some(6 << 30)), 0);
        assert_eq!(fitting(16 << 30, Some(22 << 30)), 7 << 30);
        assert_eq!(fitting(16 << 30, Some(200 << 30)), 16 << 30);
        assert_eq!(fitting(1 << 30, Some(200 << 30)), 1 << 30);
        assert_eq!(fitting(16 << 30, None), 1 << 30);
        assert_eq!(fitting(1 << 20, None), 1 << 20);
    }

    #[test]
    fn the_free_room_is_known_before_the_folder_exists() {
        let root = tempfile::tempdir().unwrap();
        let room = free_room(&root.path().join("not/there/yet"));
        assert_eq!(room.is_some(), cfg!(unix));
    }

    #[test]
    fn only_what_fex_writes_is_removed() {
        let root = tempfile::tempdir().unwrap();
        let (cache, _) = choose_within(Some(1 << 30), root.path());
        let given = cache.folder.join("0123/ROCacheDB_1.foz");
        write(&given, 9_000, 1);
        cache.prepare().unwrap();
        assert!(given.exists());
    }

    #[test]
    fn legacy_cleanup_never_unlinks_a_non_database_or_its_namesake_index() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("159dbdfc099a68b2");
        write(&old.join("a.backup"), 1200, 40);
        write(&old.join("a.foz"), 1, 20);
        write(&old.join("a_idx.foz"), 1, 20);
        let (cache, _) = choose_within(None, root.path());
        cache.prepare().unwrap();
        let mine = cache.folder.join(old.file_name().unwrap());
        for name in ["a.backup", "a.foz", "a_idx.foz"] {
            assert!(mine.join(name).is_file());
        }
    }

    #[test]
    fn a_file_and_its_index_are_taken_over_together() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("159dbdfc099a68b2");
        for (name, mb, age) in [
            ("a.foz", 600, 40),
            ("a_idx.foz", 60, 5),
            ("b.foz", 600, 20),
            ("b_idx.foz", 60, 30),
        ] {
            write(&old.join(name), mb, age);
        }
        let (cache, _) = choose_within(None, root.path());
        cache.prepare().unwrap();
        let mine = cache.folder.join("159dbdfc099a68b2");
        let left =
            ["a.foz", "a_idx.foz", "b.foz", "b_idx.foz"].map(|name| mine.join(name).exists());
        assert_eq!(left, [false, false, true, true]);
    }

    #[test]
    fn a_cache_far_beyond_its_limit_starts_again() {
        let root = tempfile::tempdir().unwrap();
        let (cache, _) = choose_within(Some(1 << 30), root.path());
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

    fn sparse_pair(path: &Path, size: u64) {
        use std::io::{Seek, SeekFrom, Write};
        let magic = b"\x81FOSSILIZEDB\0\0\0\x06";
        let record = |f: &mut File, key: &[u8; 40], n: u32| {
            f.write_all(key).unwrap();
            for value in [n, 1, 0, n] {
                f.write_all(&value.to_le_bytes()).unwrap();
            }
        };
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut data = File::create(path).unwrap();
        let mut idx = File::create(index_of(path)).unwrap();
        data.write_all(magic).unwrap();
        idx.write_all(magic).unwrap();
        let mut remaining = size - 16 - 3 * 56;
        for i in 1_u64..=3 {
            let bytes = u32::try_from(remaining / (4 - i)).unwrap();
            remaining -= u64::from(bytes);
            let mut key = [b'0'; 40];
            key[39] = b'0' + i as u8;
            record(&mut data, &key, bytes);
            let offset = data.stream_position().unwrap();
            data.seek(SeekFrom::Current(i64::from(bytes) - 1)).unwrap();
            data.write_all(&[i as u8]).unwrap();
            record(&mut idx, &key, 60);
            idx.write_all(&i.to_le_bytes()).unwrap();
            idx.write_all(&bytes.to_le_bytes()).unwrap();
            idx.write_all(&0_u64.to_le_bytes()).unwrap();
            idx.write_all(&offset.to_le_bytes()).unwrap();
            idx.write_all(&[0; 32]).unwrap();
        }
        assert_eq!(remaining, 0);
    }

    fn verify_pair(path: &Path, size: u64) {
        use std::io::{Read, Seek, SeekFrom};
        let mut data = File::open(path).unwrap();
        let idx = fs::read(index_of(path)).unwrap();
        let mut header = [0; 16];
        data.read_exact(&mut header).unwrap();
        assert_eq!(&header, b"\x81FOSSILIZEDB\0\0\0\x06");
        assert_eq!(idx[..16], header);
        assert_eq!(idx.len(), 16 + 3 * 116);
        for (i, row) in idx[16..].chunks_exact(116).enumerate() {
            let n = u32::from_le_bytes(row[64..68].try_into().unwrap());
            let offset = u64::from_le_bytes(row[76..84].try_into().unwrap());
            let mut record = [0; 56];
            data.read_exact(&mut record).unwrap();
            assert_eq!(record[..40], row[..40]);
            assert_eq!(record[40..44], n.to_le_bytes());
            assert_eq!(data.stream_position().unwrap(), offset);
            data.seek(SeekFrom::Current(i64::from(n) - 1)).unwrap();
            let mut last = [0];
            data.read_exact(&mut last).unwrap();
            assert_eq!(last, [(i + 1) as u8]);
        }
        assert_eq!(data.stream_position().unwrap(), size);
    }

    #[test]
    fn two_cold_starts_keep_a_warm_database_under_storage_pressure() {
        let root = tempfile::tempdir().unwrap();
        let data = 97 * (1_u64 << 30) / 10;
        let index = 16 + 3 * 116;
        let mut first = None;
        for free in [64_u64, 12, 5] {
            let mut env =
                crate::environment::Tuning::of(directec_auto_profiler::TranslationPreset::Stable)
                    .fex;
            env.insert(SWITCH.into(), "1".into());
            env.insert(LOCATION.into(), root.path().display().to_string());
            let cache = TranslationCache::choose_with_room(
                Some("fex"),
                root.path(),
                &mut env,
                Some(free << 30),
            )
            .unwrap();
            let path = cache.folder.join("0123/RWCacheDB_1.foz");
            if free == 64 {
                sparse_pair(&path, data);
                first = Some(path.clone());
            }
            assert_eq!(first.as_ref(), Some(&path));
            assert_eq!(
                env[LIMIT],
                fitting(USUAL_LIMIT, Some(free << 30)).to_string()
            );
            let expected = fitting(USUAL_LIMIT, Some(free << 30));
            let mut linux = env.clone();
            assert!(crate::clients::ClientOptions::split(&mut env, root.path()).is_some());
            assert!(crate::clients::ClientOptions::linux_cache(&mut linux, root.path()).is_some());
            let mut log = Vec::new();
            cache
                .prepare_with(|line| log.push(line.to_owned()))
                .unwrap();
            assert!(log.iter().any(|line| line.contains(&format!(
                "requested_bytes={USUAL_LIMIT} effective_bytes={expected} "
            ))));
            verify_pair(&path, data);
            assert_eq!(size_of(&path), data);
            assert_eq!(size_of(&index_of(&path)), index);
            assert!(log
                .iter()
                .any(|line| line.contains(&format!("used_bytes={}", data + index))));
            assert!(log
                .iter()
                .any(|line| line.contains(&format!("available_bytes={}", free << 30))));
            assert_eq!(
                log.iter().any(|line| line.contains("keep-no-growth")),
                free != 64
            );
            assert!(!log.iter().any(|line| line.contains("removed=")));
        }
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::environment::Env;
use directec_components::Component;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

const SWITCH: &str = "FEX_ENABLECODECACHINGWIP";
const USUAL_CACHE: &str = "FEX_DISKCACHE";
const LOCATION: &str = "FEX_APP_CACHE_LOCATION";
const COMPILERS: [&str; 2] = ["FEXOfflineCompiler64.exe", "FEXOfflineCompiler32.exe"];

const BROKEN: &str = "broken";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeCache {
    folder: PathBuf,
}

impl CodeCache {
    pub(crate) fn choose(fex: Option<&Component>, all: &Path, env: &mut Env) -> Option<Self> {
        if env.get(SWITCH)? != "1" {
            return None;
        }
        let has =
            |name: &&str| fex.is_some_and(|fex| fex.info.files.iter().any(|f| f.name == *name));
        if !COMPILERS.iter().all(has) {
            env.remove(SWITCH);
            return None;
        }
        let usual = env.insert(USUAL_CACHE.into(), "0".into());
        let mut hasher = DefaultHasher::new();
        fex?.id.hash(&mut hasher);
        for (name, value) in env.iter().filter(|(name, _)| name.starts_with("FEX_")) {
            (name, value).hash(&mut hasher);
        }
        let folder = all.join(format!("{:016x}", hasher.finish()));
        if folder.join(BROKEN).exists() {
            env.remove(SWITCH);
            env.remove(USUAL_CACHE);
            env.extend(usual.map(|value| (USUAL_CACHE.into(), value)));
            return None;
        }
        let windows = folder.to_string_lossy().replace('/', "\\");
        env.insert(LOCATION.into(), format!("Z:{windows}\\"));
        Some(Self { folder })
    }

    pub(crate) fn command() -> [String; 2] {
        [COMPILERS[0].into(), "process-all".into()]
    }

    pub(crate) fn quieten(env: &mut Env) {
        env.insert(SWITCH.into(), "0".into());
    }

    pub fn prepare(&self) -> io::Result<()> {
        fs::create_dir_all(self.met())?;
        let all = self.folder.parent().unwrap_or(&self.folder);
        for entry in fs::read_dir(all)? {
            let path = entry?.path();
            if path != self.folder {
                fs::remove_dir_all(path)?;
            }
        }
        Ok(())
    }

    pub fn give_up(&self) -> io::Result<()> {
        fs::remove_dir_all(&self.folder)?;
        fs::create_dir_all(&self.folder)?;
        fs::write(self.folder.join(BROKEN), "")
    }

    pub fn is_filled(&self) -> bool {
        fs::read_dir(self.folder.join("cache")).is_ok_and(|mut entries| entries.next().is_some())
    }

    pub fn has_news(&self) -> bool {
        fs::read_dir(self.met()).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|e| e.metadata().is_ok_and(|m| m.len() > 0))
        })
    }

    fn met(&self) -> PathBuf {
        self.folder.join("codemap/new")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use directec_components::{FileMapping, Kind, PackageInfo, Target};

    fn fex(id: &str, files: &[&str]) -> Component {
        Component {
            id: id.into(),
            info: PackageInfo {
                kind: Kind::Fex,
                version: id.into(),
                description: String::new(),
                files: files
                    .iter()
                    .map(|name| FileMapping {
                        source: format!("wine/{name}"),
                        target: Target::System32,
                        name: (*name).into(),
                    })
                    .collect(),
                wine: None,
                library: None,
                min_api: None,
            },
            sha256: String::new(),
            unpacked_bytes: 0,
            traits: None,
            imported: false,
            path: PathBuf::new(),
        }
    }

    fn asked() -> Env {
        [
            (SWITCH.into(), "1".into()),
            ("FEX_TSOENABLED".into(), "1".into()),
        ]
        .into()
    }

    #[test]
    fn the_cache_needs_the_compiler_of_fex() {
        let all = Path::new("/cache/cpu/code");
        let mut env = asked();
        let old = fex("fex-1", &["libwow64fex.dll"]);
        assert_eq!(CodeCache::choose(Some(&old), all, &mut env), None);
        assert!(!env.contains_key(SWITCH) && !env.contains_key(USUAL_CACHE));

        let mut env = Env::new();
        let new = fex("fex-2", &COMPILERS);
        assert_eq!(CodeCache::choose(Some(&new), all, &mut env), None);
        assert!(env.is_empty());

        let mut env = asked();
        assert!(CodeCache::choose(Some(&new), all, &mut env).is_some());
        assert_eq!(env[USUAL_CACHE], "0");
        assert!(env[LOCATION].starts_with("Z:\\cache\\cpu\\code\\"));
        assert!(env[LOCATION].ends_with('\\'));
    }

    #[test]
    fn a_compiler_that_fails_is_not_tried_again_before_a_change() {
        let root = tempfile::tempdir().unwrap();
        let choose = |id: &str| {
            let mut env = asked();
            env.insert(USUAL_CACHE.into(), "1".into());
            let cache = CodeCache::choose(Some(&fex(id, &COMPILERS)), root.path(), &mut env);
            (cache, env)
        };
        let cache = choose("fex-2").0.unwrap();
        cache.prepare().unwrap();
        fs::write(cache.met().join("a.exe.1.bin"), b"code").unwrap();
        cache.give_up().unwrap();
        assert!(!cache.has_news());
        let (none, env) = choose("fex-2");
        assert_eq!(none, None);
        assert_eq!((env.get(SWITCH), env[USUAL_CACHE].as_str()), (None, "1"));
        assert!(choose("fex-3").0.is_some());
    }

    #[test]
    fn code_translated_otherwise_is_not_used() {
        let folder = |id: &str, order: &str| {
            let mut env = asked();
            env.insert("FEX_TSOENABLED".into(), order.into());
            env.insert("DXVK_HUD".into(), order.into());
            CodeCache::choose(Some(&fex(id, &COMPILERS)), Path::new("/c"), &mut env)
        };
        assert_eq!(folder("fex-2", "1"), folder("fex-2", "1"));
        assert_ne!(folder("fex-2", "1"), folder("fex-2", "0"));
        assert_ne!(folder("fex-2", "1"), folder("fex-3", "1"));
    }

    #[test]
    fn only_new_code_is_worth_a_compilation() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("old/cache")).unwrap();
        let folder = root.path().join("new");
        let cache = CodeCache { folder };
        cache.prepare().unwrap();
        assert!(!root.path().join("old").exists());
        assert!(!cache.has_news());
        fs::write(cache.met().join("a.exe.1.bin"), b"").unwrap();
        assert!(!cache.has_news());
        fs::write(cache.met().join("a.exe.2.bin"), b"code").unwrap();
        assert!(cache.has_news());
        cache.prepare().unwrap();
        assert!(cache.has_news());
    }
}

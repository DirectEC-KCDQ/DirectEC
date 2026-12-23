// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The recipes of a game on this phone.
//!
//! In the cache of the game:
//!
//! - `shaders/<stack>/device.txt`: written by the Vulkan loader, as the archives below;
//! - `shaders/<stack>/recorded.<n>.foz`: what a session added, merged into `recorded.foz`;
//! - `shaders/<stack>/used.<n>.foz`: the names of what a session used, even if known, turned
//!   into `score.json` before the next one;
//! - `shaders/<stack>/shared/<n>-<hash>.foz`: what the shared library offers;
//! - `gpu/prepared/<stack>.json`: what this driver already compiled, next to the result
//!   so that both are deleted together.

use crate::foz::{Archive, Key, Writer};
use crate::manifest::{Offer, Pack};
use crate::profile::Device;
use crate::recipes::Collection;
use crate::{is_plain, packs, replace, sha256, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Beyond this size, what a game adds is not kept: caches are limited to 1 GB per game.
const LARGEST: u64 = 384 << 20;

/// Recipes of an older version of DXVK are kept this long after their last use: the player
/// may come back to it.
const FORGOTTEN: Duration = Duration::from_secs(30 * 24 * 3600);

/// Of the last session, in the folder of a stack.
const SCORE: &str = "score.json";

/// One process writes at a time, the one that has the [`Editor`]. Reading needs nothing:
/// files are replaced whole, and each recipe has its checksum.
pub struct Library {
    shaders: PathBuf,
    prepared: PathBuf,
    lock: PathBuf,
    /// Instead of what was received, for tests.
    replacement: Option<PathBuf>,
}

/// The right to change the shaders of a game, until it is dropped or its process ends.
#[must_use]
pub struct Editor(#[expect(dead_code, reason = "closing the file gives the lock back")] File);

/// Recipes made by one version of what translates Direct3D.
pub struct Stack {
    pub name: String,
    folder: PathBuf,
    received: PathBuf,
    state: PathBuf,
}

/// What became of the recipes with the present driver.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Another driver starts again from nothing.
    pub driver: String,
    pub compiled: BTreeSet<Key>,
    /// Refused by the driver.
    pub refused: BTreeSet<Key>,
    /// The driver crashed, or never answered.
    pub blocked: BTreeSet<Key>,
    /// How many times in a row it was started without reaching its end: the phone itself
    /// may have stopped.
    pub interrupted: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    /// Pipelines this player met.
    pub recorded: usize,
    /// Those only other players met.
    pub shared: usize,
    pub compiled: usize,
    pub refused: usize,
    pub bytes: u64,
    pub last: Score,
}

/// How well the last session was prepared.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Score {
    /// Pipelines the game created.
    pub used: usize,
    /// Those that were compiled before it started.
    pub ready: usize,
}

/// The number of `<kind>.<number>.foz`.
fn numbered(path: &Path, kind: &str) -> Option<u32> {
    let name = path.file_name()?.to_str()?;
    let number = name.strip_prefix(kind)?.strip_prefix('.')?;
    number.strip_suffix(".foz")?.parse().ok()
}

fn files(folder: &Path) -> Result<Vec<PathBuf>> {
    match fs::read_dir(folder) {
        Ok(entries) => {
            let mut paths: Vec<_> = entries
                .map(|entry| Ok(entry?.path()))
                .collect::<io::Result<_>>()?;
            paths.sort();
            Ok(paths)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

impl State {
    pub fn is_known(&self, key: &Key) -> bool {
        [&self.compiled, &self.refused, &self.blocked]
            .iter()
            .any(|keys| keys.contains(key))
    }
}

impl Library {
    /// `cache` is the folder of the caches of the game.
    pub fn new(cache: &Path) -> Self {
        Self {
            shaders: cache.join("shaders"),
            prepared: cache.join("gpu").join("prepared"),
            lock: cache.join("shaders.lock"),
            replacement: None,
        }
    }

    /// Uses `<folder>/<stack>/*.foz` instead of what the shared library gave.
    pub fn replaced_by(self, folder: Option<&Path>) -> Self {
        Self {
            replacement: folder.map(Path::to_owned),
            ..self
        }
    }

    /// [`Error::Busy`] while another process writes.
    pub fn editor(&self) -> Result<Editor> {
        if let Some(folder) = self.lock.parent() {
            fs::create_dir_all(folder)?;
        }
        let file = File::create(&self.lock)?;
        match file.try_lock() {
            Ok(()) => Ok(Editor(file)),
            Err(TryLockError::WouldBlock) => Err(Error::Busy),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
    }

    /// `None` if the name cannot be the one of a folder.
    pub fn stack(&self, name: &str) -> Option<Stack> {
        is_plain(name).then(|| Stack {
            name: name.into(),
            folder: self.shaders.join(name),
            received: match &self.replacement {
                Some(folder) => folder.join(name),
                None => self.shaders.join(name).join("shared"),
            },
            state: self.prepared.join(format!("{name}.json")),
        })
    }

    pub fn stacks(&self) -> Result<Vec<Stack>> {
        Ok(files(&self.shaders)?
            .iter()
            .filter(|path| path.is_dir())
            .filter_map(|path| self.stack(path.file_name()?.to_str()?))
            .collect())
    }

    /// The stack last used of each engine, and those in `expected`: the recipes of older
    /// versions of DXVK are of no use to the present one.
    pub fn current(&self, expected: &[String]) -> Result<Vec<Stack>> {
        fn engine(name: &str) -> &str {
            name.rsplit_once('-').map_or(name, |(engine, _)| engine)
        }
        let mut stacks: Vec<Stack> = expected
            .iter()
            .filter_map(|name| self.stack(name))
            .collect();
        let mut others = self.stacks()?;
        others.sort_by_key(|stack| std::cmp::Reverse(stack.last_use()));
        for other in others {
            if !(stacks.iter()).any(|stack| engine(&stack.name) == engine(&other.name)) {
                stacks.push(other);
            }
        }
        Ok(stacks)
    }

    /// Deletes what `current` does not have, once it was not used for a long time.
    pub fn forget(&self, current: &[Stack], now: SystemTime, _: &Editor) -> Result<()> {
        for stack in self.stacks()? {
            let is_current = current.iter().any(|other| other.name == stack.name);
            let age = stack
                .last_use()
                .and_then(|time| now.duration_since(time).ok());
            if !is_current && age.is_some_and(|age| age > FORGOTTEN) {
                remove(&stack.folder)?;
                let _ = fs::remove_file(&stack.state);
            }
        }
        Ok(())
    }

    pub fn delete(&self, _: &Editor) -> Result<()> {
        remove(&self.shaders)?;
        remove(&self.prepared)
    }
}

fn remove(folder: &Path) -> Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

impl Stack {
    fn recorded(&self) -> PathBuf {
        self.folder.join("recorded.foz")
    }

    fn last_use(&self) -> Option<SystemTime> {
        let file = fs::metadata(self.folder.join("device.txt")).ok()?;
        file.modified().ok()
    }

    /// The phone and the driver the last session used.
    pub fn device(&self) -> Option<Device> {
        let text = fs::read_to_string(self.folder.join("device.txt")).ok()?;
        Some(Device::parse(&text))
    }

    /// Gathers what the last sessions recorded.
    pub fn merge(&self, _: &Editor) -> Result<()> {
        let mut sessions: Vec<_> = files(&self.folder)?
            .into_iter()
            .filter_map(|path| Some((numbered(&path, "recorded")?, path)))
            .collect();
        self.keep_score()?;
        if sessions.is_empty() {
            return Ok(());
        }
        sessions.sort();
        let recorded = self.recorded();
        let mut writer = match Writer::append(&recorded) {
            Err(Error::UnknownFormat) => {
                fs::remove_file(&recorded)?;
                Writer::create(&recorded)?
            }
            result => result?,
        };
        for (_, path) in &sessions {
            // An empty file, if the game was killed at the wrong time.
            let Ok(mut archive) = Archive::open(path) else {
                continue;
            };
            for entry in archive.entries().to_vec() {
                let has_room = writer.length() + entry.length() <= LARGEST;
                if has_room && archive.content(&entry).is_ok() {
                    writer.copy(&mut archive, &entry)?;
                }
            }
        }
        writer.finish()?;
        for (_, path) in sessions {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    /// Of the last session. To be asked before anything else is compiled: what is ready now
    /// was not all ready then.
    pub fn score(&self) -> Result<Score> {
        let read = || serde_json::from_slice(&fs::read(self.folder.join(SCORE)).ok()?).ok();
        let used = self.used()?;
        if used.is_empty() {
            return Ok(read().unwrap_or_default());
        }
        // Whatever the present driver: the one of that session compiled these.
        let state = fs::read(&self.state).ok();
        let state: State = state
            .and_then(|content| serde_json::from_slice(&content).ok())
            .unwrap_or_default();
        Ok(Score {
            used: used.len(),
            ready: used.intersection(&state.compiled).count(),
        })
    }

    fn used(&self) -> Result<BTreeSet<Key>> {
        let paths = files(&self.folder)?;
        let used = paths.iter().filter(|path| numbered(path, "used").is_some());
        // One may be empty, if the game was killed at the wrong time.
        let archives = used.filter_map(|path| Archive::open(path).ok());
        Ok(archives
            .flat_map(|archive| archive.entries().to_vec())
            .map(|entry| entry.key)
            .filter(|key| key.kind.is_pipeline())
            .collect())
    }

    fn keep_score(&self) -> Result<()> {
        let score = self.score()?;
        if score.used > 0 {
            let content = serde_json::to_vec(&score).map_err(io::Error::from)?;
            replace(&self.folder.join(SCORE), &content)?;
        }
        for path in files(&self.folder)? {
            if numbered(&path, "used").is_some() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    fn shared(&self) -> Result<Vec<PathBuf>> {
        let paths = files(&self.received)?;
        let is_archive = |path: &PathBuf| path.extension().is_some_and(|it| it == "foz");
        Ok(paths.into_iter().filter(is_archive).collect())
    }

    /// Those of the player first, then those of the others, all in the order of the game.
    pub fn archives(&self) -> Result<Vec<PathBuf>> {
        let mut archives = vec![self.recorded()];
        archives.extend(self.shared()?);
        archives.retain(|path| Archive::open(path).is_ok());
        Ok(archives)
    }

    pub fn recorded_recipes(&self) -> Result<Collection> {
        let archives = self.archives()?;
        Collection::open(archives.iter().filter(|path| **path == self.recorded()))
    }

    pub fn shared_recipes(&self) -> Result<Collection> {
        Collection::open(self.shared()?)
    }

    /// What `driver` already did, empty if it was another one.
    pub fn state(&self, driver: &str) -> State {
        let read = || serde_json::from_slice(&fs::read(&self.state).ok()?).ok();
        read()
            .filter(|state: &State| state.driver == driver)
            .unwrap_or_else(|| State {
                driver: driver.into(),
                ..State::default()
            })
    }

    pub fn save(&self, state: &State) -> Result<()> {
        let content = serde_json::to_vec(state).map_err(io::Error::from)?;
        replace(&self.state, &content)
    }

    pub fn summary(&self, driver: &str) -> Result<Summary> {
        let state = self.state(driver);
        let recorded: HashSet<Key> = self
            .recorded_recipes()?
            .pipelines()
            .iter()
            .copied()
            .collect();
        let mut all = recorded.clone();
        all.extend(self.shared_recipes()?.pipelines());
        let mut bytes = 0;
        for path in self.archives()? {
            bytes += fs::metadata(path)?.len();
        }
        Ok(Summary {
            recorded: recorded.len(),
            shared: all.len() - recorded.len(),
            compiled: all
                .intersection(&state.compiled.iter().copied().collect())
                .count(),
            refused: all
                .iter()
                .filter(|key| state.refused.contains(key) || state.blocked.contains(key))
                .count(),
            bytes,
            last: self.score()?,
        })
    }

    fn place(&self, index: usize, pack: &Pack) -> PathBuf {
        let name = format!("{index:04}-{}.foz", &pack.sha256[..16]);
        self.received.join(name)
    }

    /// Of the last manifest that was taken.
    pub fn revision(&self) -> u64 {
        let text = fs::read_to_string(self.folder.join("revision"));
        text.ok().and_then(|text| text.parse().ok()).unwrap_or(0)
    }

    /// Whole: the phone may have stopped while it was written.
    fn has(&self, index: usize, pack: &Pack) -> bool {
        fs::metadata(self.place(index, pack)).is_ok_and(|file| file.len() == pack.bytes)
    }

    /// The packs of the offer that are not here yet, with their number.
    pub fn missing<'a>(&self, offer: &'a Offer) -> Vec<(usize, &'a Pack)> {
        let is_missing = |(index, pack): &(usize, &Pack)| !self.has(*index, pack);
        offer.packs.iter().enumerate().filter(is_missing).collect()
    }

    /// Takes the packs that were downloaded, `content` giving those that are missing, and
    /// forgets those that are no longer offered. Nothing changes if one is not right.
    pub fn receive(
        &self,
        offer: &Offer,
        revision: u64,
        _: &Editor,
        mut content: impl FnMut(&Pack) -> Result<Vec<u8>>,
    ) -> Result<()> {
        let folder = &self.received;
        fs::create_dir_all(folder)?;
        let mut paths = Vec::new();
        let mut added = Vec::new();
        for (index, pack) in offer.packs.iter().enumerate() {
            let path = self.place(index, pack);
            if self.has(index, pack) {
                paths.push(path);
                continue;
            }
            let content = content(pack)?;
            if sha256(&content) != pack.sha256 {
                return Err(Error::Damaged(format!("pack {}", pack.sha256)));
            }
            let new = path.with_extension("new");
            fs::write(&new, content)?;
            paths.push(new.clone());
            added.push((new, path));
        }
        if let Err(error) = packs::check(&paths) {
            for (new, _) in added {
                fs::remove_file(new)?;
            }
            return Err(error);
        }
        for (new, path) in added {
            fs::rename(new, path)?;
        }
        for path in files(folder)? {
            let is_offered = (offer.packs.iter().enumerate())
                .any(|(index, pack)| self.place(index, pack) == path);
            if !is_offered {
                fs::remove_file(path)?;
            }
        }
        replace(
            &self.folder.join("revision"),
            revision.to_string().as_bytes(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Profile;
    use crate::recipes::tests::{archive, key};

    fn stack(cache: &Path) -> Stack {
        let stack = Library::new(cache).stack("dxvk-3.2.1").unwrap();
        fs::create_dir_all(&stack.folder).unwrap();
        stack
    }

    #[test]
    fn sessions_are_merged_in_their_order() {
        let folder = tempfile::tempdir().unwrap();
        let stack = stack(folder.path());
        archive(stack.folder.join("recorded.10.foz"), [3]);
        archive(stack.folder.join("recorded.2.foz"), [2, 1]);
        fs::write(stack.folder.join("recorded.11.foz"), "").unwrap();
        let library = Library::new(folder.path());
        let editor = library.editor().unwrap();
        for _ in 0..2 {
            stack.merge(&editor).unwrap();
            let recipes = stack.recorded_recipes().unwrap();
            let order: Vec<u64> = recipes.pipelines().iter().map(|key| key.hash).collect();
            assert_eq!(order, [2, 1, 3]);
            assert_eq!(files(&stack.folder).unwrap(), [stack.recorded()]);
        }
        // A damaged archive must not prevent the next ones from being kept.
        fs::write(stack.recorded(), "damaged").unwrap();
        archive(stack.folder.join("recorded.1.foz"), [4]);
        stack.merge(&editor).unwrap();
        assert_eq!(stack.recorded_recipes().unwrap().pipelines().len(), 1);
        assert_eq!(library.stacks().unwrap().len(), 1);
        library.delete(&editor).unwrap();
        library.delete(&editor).unwrap();
        assert!(library.stacks().unwrap().is_empty());
        assert!(library.stack("../x").is_none());
    }

    #[test]
    fn a_session_tells_how_well_it_was_prepared() {
        let pipeline = |number: u32| key(&format!("7.{number:016x}"));
        let folder = tempfile::tempdir().unwrap();
        let stack = stack(folder.path());
        assert_eq!(stack.score().unwrap(), Score::default());
        archive(stack.folder.join("used.1.foz"), [1, 2, 3]);
        archive(stack.folder.join("used.2.foz"), [3, 4]);
        fs::write(stack.folder.join("used.3.foz"), "").unwrap();
        let mut state = State {
            driver: "turnip".into(),
            compiled: [pipeline(1), pipeline(2), pipeline(3), pipeline(9)].into(),
            ..State::default()
        };
        stack.save(&state).unwrap();
        let score = Score { used: 4, ready: 3 };
        // The driver was changed since: the session does not change.
        assert_eq!(stack.summary("another").unwrap().last, score);
        let editor = Library::new(folder.path()).editor().unwrap();
        stack.merge(&editor).unwrap();
        // The missing one is compiled for the next session, not for the last one.
        state.compiled.insert(pipeline(4));
        stack.save(&state).unwrap();
        assert_eq!(stack.score().unwrap(), score);
        stack.merge(&editor).unwrap();
        assert_eq!(stack.score().unwrap(), score);
        assert!(stack.used().unwrap().is_empty());
    }

    #[test]
    fn only_the_present_version_of_each_engine_is_prepared() {
        let folder = tempfile::tempdir().unwrap();
        let shaders = folder.path().join("shaders");
        let library = Library::new(folder.path());
        for name in ["dxvk-3.1.0", "dxvk-3.2.1", "vkd3d-3.1.0"] {
            fs::create_dir_all(shaders.join(name)).unwrap();
        }
        fs::write(shaders.join("dxvk-3.1.0/device.txt"), "").unwrap();
        let names = |expected: &[&str]| {
            let expected: Vec<String> = expected.iter().map(|name| (*name).into()).collect();
            let stacks = library.current(&expected).unwrap();
            stacks
                .into_iter()
                .map(|stack| stack.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&[]), ["dxvk-3.1.0", "vkd3d-3.1.0"]);
        assert_eq!(
            names(&["dxvk-3.3.0", "vkd3d-3.2.0"]),
            ["dxvk-3.3.0", "vkd3d-3.2.0"]
        );
    }

    #[test]
    fn one_process_writes_at_a_time() {
        let folder = tempfile::tempdir().unwrap();
        let library = Library::new(folder.path());
        let editor = library.editor().unwrap();
        assert!(matches!(library.editor(), Err(Error::Busy)));
        // Reading is always possible.
        assert!(library.stacks().unwrap().is_empty());
        drop(editor);
        library.editor().map(drop).unwrap();
    }

    #[test]
    fn old_versions_are_forgotten_after_a_month() {
        let folder = tempfile::tempdir().unwrap();
        let library = Library::new(folder.path());
        for name in ["dxvk-3.1.0", "dxvk-3.2.1"] {
            let stack = library.stack(name).unwrap();
            fs::create_dir_all(&stack.folder).unwrap();
            fs::write(stack.folder.join("device.txt"), "").unwrap();
            stack.save(&State::default()).unwrap();
        }
        let current = library.current(&["dxvk-3.2.1".into()]).unwrap();
        let editor = library.editor().unwrap();
        let names = |age: Duration| {
            let now = SystemTime::now() + age;
            library.forget(&current, now, &editor).unwrap();
            let stacks = library.stacks().unwrap().into_iter();
            stacks.map(|stack| stack.name).collect::<Vec<_>>()
        };
        assert_eq!(names(FORGOTTEN / 2).len(), 2);
        assert_eq!(names(FORGOTTEN * 2), ["dxvk-3.2.1"]);
        assert_eq!(files(&library.prepared).unwrap().len(), 1);
    }

    #[test]
    fn a_test_brings_its_own_shaders() {
        let folder = tempfile::tempdir().unwrap();
        let mine = folder.path().join("mine");
        fs::create_dir_all(mine.join("dxvk-3.2.1")).unwrap();
        archive(mine.join("dxvk-3.2.1/a.foz"), [7]);
        let count = |replacement: Option<&Path>| {
            let library = Library::new(folder.path()).replaced_by(replacement);
            let stack = library.stack("dxvk-3.2.1").unwrap();
            stack.archives().unwrap().len()
        };
        assert_eq!((count(None), count(Some(&mine))), (0, 1));
    }

    #[test]
    fn another_driver_starts_again_from_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let stack = stack(folder.path());
        archive(stack.recorded(), 1..=3);
        let mut state = stack.state("one");
        state.compiled.insert(key("7.0000000000000001"));
        state.blocked.insert(key("7.0000000000000002"));
        stack.save(&state).unwrap();
        assert_eq!(stack.state("one"), state);
        assert_eq!(stack.state("two").compiled.len(), 0);
        let summary = stack.summary("one").unwrap();
        assert_eq!(
            (
                summary.recorded,
                summary.shared,
                summary.compiled,
                summary.refused
            ),
            (3, 0, 1, 1)
        );
        assert_eq!(stack.summary("two").unwrap().compiled, 0);
    }

    #[test]
    fn what_others_share_is_only_taken_whole() {
        let folder = tempfile::tempdir().unwrap();
        let stack = stack(folder.path());
        archive(stack.recorded(), [1]);
        let content = |name: &str, numbers: &[u32]| {
            let path = archive(folder.path().join(name), numbers.iter().copied());
            fs::read(path).unwrap()
        };
        let packs = [content("a", &[1, 2]), content("b", &[3])];
        let offer = |packs: &[Vec<u8>]| Offer {
            profile: Profile {
                family: "f".into(),
                driver: "d".into(),
            },
            systems: BTreeSet::new(),
            packs: packs
                .iter()
                .map(|pack| Pack {
                    sha256: sha256(pack),
                    bytes: pack.len() as u64,
                    pipelines: 1,
                })
                .collect(),
        };
        let both = offer(&packs);
        assert_eq!(stack.missing(&both).len(), 2);
        let give = |pack: &Pack| {
            let found = packs.iter().find(|content| sha256(content) == pack.sha256);
            found.cloned().ok_or(Error::UnknownFormat)
        };
        // One of the packs is not what was announced.
        let editor = Library::new(folder.path()).editor().unwrap();
        assert!((stack.receive(&both, 4, &editor, |_| Ok(packs[0].clone()))).is_err());
        assert!(stack.shared().unwrap().is_empty());
        assert_eq!(stack.revision(), 0);
        stack.receive(&both, 4, &editor, give).unwrap();
        assert!(stack.missing(&both).is_empty());
        assert_eq!(stack.revision(), 4);
        // The phone stopped before the file was whole.
        fs::write(stack.place(1, &both.packs[1]), "").unwrap();
        assert_eq!(stack.missing(&both), [(1, &both.packs[1])]);
        stack.receive(&both, 4, &editor, give).unwrap();
        let summary = stack.summary("x").unwrap();
        assert_eq!((summary.recorded, summary.shared), (1, 2));

        stack
            .receive(&offer(&packs[..1]), 5, &editor, |_| unreachable!())
            .unwrap();
        assert_eq!(stack.shared().unwrap().len(), 1);
        assert_eq!(stack.archives().unwrap().len(), 2);
    }
}

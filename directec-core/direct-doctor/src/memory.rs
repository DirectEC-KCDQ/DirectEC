// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the doctor learnt on this phone. Never sent anywhere, and nothing is lost with it
//! but time: what is needed to undo a treatment is kept apart.

use crate::files::write;
use crate::words::{likeness, Sketch};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The size the memory never exceeds.
pub const LARGEST: usize = 10_000_000;
/// Two errors are the same above it.
const SAME: f32 = 0.85;
/// They look alike above it.
const ALIKE: f32 = 0.5;

/// What changes how a treatment works.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    pub gpu: String,
    /// Fingerprint of the system: its driver comes with it.
    pub system: String,
}

/// How a treatment went.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    pub game: String,
    pub cause: String,
    pub treatment: String,
    pub has_worked: bool,
    /// Of the errors it was given for.
    pub words: Sketch,
}

/// Causes found for errors the knowledge has no sign of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Answer {
    words: Sketch,
    causes: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    device: Device,
    /// Of the knowledge that gave the answers.
    revision: u32,
    /// Oldest first, as the answers.
    episodes: Vec<Episode>,
    answers: Vec<Answer>,
}

pub fn file(folder: &Path) -> PathBuf {
    folder.join("memory.json")
}

impl Memory {
    /// A damaged memory is an empty one.
    pub fn open(folder: &Path, device: &Device, revision: u32) -> Self {
        let mut memory: Self = fs::read(file(folder))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if memory.device != *device {
            memory.device = device.clone();
            // Another driver: what failed may work now.
            memory.episodes.retain(|episode| episode.has_worked);
        }
        if memory.revision != revision {
            memory.revision = revision;
            memory.answers.clear();
        }
        memory
    }

    /// Forgets the oldest things rather than exceed `largest`.
    pub fn save(&mut self, folder: &Path, largest: usize) -> io::Result<()> {
        while serde_json::to_vec(self)?.len() > largest {
            // Answers can be found again, episodes cannot.
            if !self.answers.is_empty() {
                self.answers.drain(..self.answers.len().div_ceil(4));
            } else if !self.episodes.is_empty() {
                self.episodes.drain(..self.episodes.len().div_ceil(4));
            } else {
                break;
            }
        }
        write(&file(folder), self)
    }

    /// The last word on a treatment replaces the one before.
    pub fn learn(&mut self, episode: Episode) {
        self.episodes.retain(|known| {
            (&known.game, &known.cause, &known.treatment)
                != (&episode.game, &episode.cause, &episode.treatment)
        });
        self.episodes.push(episode);
    }

    pub fn has_failed(&self, game: &str, cause: &str, treatment: &str) -> bool {
        self.episodes.iter().any(|known| {
            !known.has_worked
                && (
                    known.game.as_str(),
                    known.cause.as_str(),
                    known.treatment.as_str(),
                ) == (game, cause, treatment)
        })
    }

    /// How many times it worked, for any game.
    pub fn successes(&self, cause: &str, treatment: &str) -> usize {
        self.episodes
            .iter()
            .filter(|known| known.has_worked && known.cause == cause)
            .filter(|known| known.treatment == treatment)
            .count()
    }

    /// The cause of the closest errors that were cured on this phone.
    pub fn recall(&self, words: &[u32]) -> Option<&str> {
        self.episodes
            .iter()
            .filter(|known| known.has_worked)
            .map(|known| (likeness(&known.words, words), known))
            .filter(|(likeness, _)| *likeness >= ALIKE)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, known)| known.cause.as_str())
    }

    pub fn answer(&self, words: &[u32]) -> Option<&[String]> {
        let known = self
            .answers
            .iter()
            .find(|known| likeness(&known.words, words) >= SAME)?;
        Some(&known.causes)
    }

    pub fn keep_answer(&mut self, words: Sketch, causes: Vec<String>) {
        self.answers.push(Answer { words, causes });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn episode(game: &str, treatment: &str, has_worked: bool) -> Episode {
        Episode {
            game: game.into(),
            cause: "crash".into(),
            treatment: treatment.into(),
            has_worked,
            words: vec![1, 2, 3, 4],
        }
    }

    fn device(system: &str) -> Device {
        Device {
            gpu: "Adreno (TM) 840".into(),
            system: system.into(),
        }
    }

    #[test]
    fn the_memory_never_exceeds_its_size() {
        let folder = tempfile::tempdir().unwrap();
        let mut memory = Memory::open(folder.path(), &device("a"), 1);
        memory.learn(episode("kept", "t", true));
        for number in 0..500 {
            memory.keep_answer(vec![number; 200], vec!["crash".into()]);
        }
        memory.save(folder.path(), 20_000).unwrap();
        let size = fs::metadata(file(folder.path())).unwrap().len();
        assert!((1..=20_000).contains(&size), "{size}");
        let mut memory = Memory::open(folder.path(), &device("a"), 1);
        // The last answers stay, and what was learnt.
        assert!(memory.answer(&[499]).is_some());
        assert!(memory.answer(&[0]).is_none());
        assert_eq!(memory.successes("crash", "t"), 1);
        for number in 0..500 {
            memory.learn(episode(&format!("game-{number}"), "t", true));
        }
        memory.save(folder.path(), 20_000).unwrap();
        assert!(fs::metadata(file(folder.path())).unwrap().len() <= 20_000);
        assert!(!memory.episodes.is_empty());
    }

    #[test]
    fn a_failure_is_forgotten_when_the_system_changes() {
        let folder = tempfile::tempdir().unwrap();
        let mut memory = Memory::open(folder.path(), &device("a"), 1);
        memory.learn(episode("game", "bad", false));
        memory.learn(episode("game", "good", true));
        memory.save(folder.path(), LARGEST).unwrap();
        let same = Memory::open(folder.path(), &device("a"), 1);
        assert!(same.has_failed("game", "crash", "bad"));
        assert!(!same.has_failed("other", "crash", "bad"));
        let updated = Memory::open(folder.path(), &device("b"), 1);
        assert!(!updated.has_failed("game", "crash", "bad"));
        assert_eq!(updated.successes("crash", "good"), 1);
    }

    #[test]
    fn the_last_word_wins() {
        let mut memory = Memory::default();
        memory.learn(episode("game", "t", false));
        memory.learn(episode("game", "t", true));
        assert!(!memory.has_failed("game", "crash", "t"));
        assert_eq!(memory.recall(&[1, 2, 3, 9]), Some("crash"));
        assert_eq!(memory.recall(&[7, 8, 9]), None);
    }

    #[test]
    fn answers_belong_to_the_knowledge_that_gave_them() {
        let folder = tempfile::tempdir().unwrap();
        let mut memory = Memory::open(folder.path(), &device("a"), 1);
        memory.keep_answer(vec![1, 2, 3], vec!["crash".into()]);
        memory.save(folder.path(), LARGEST).unwrap();
        let known = Memory::open(folder.path(), &device("a"), 1);
        assert_eq!(known.answer(&[1, 2, 3]).unwrap(), ["crash"]);
        assert!(Memory::open(folder.path(), &device("a"), 2)
            .answer(&[1, 2, 3])
            .is_none());
        fs::write(file(folder.path()), "{").unwrap();
        assert!(Memory::open(folder.path(), &device("a"), 1)
            .answers
            .is_empty());
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::files::write;
use crate::words::{likeness, Sketch};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const LARGEST: usize = 10_000_000;
const SAME: f32 = 0.85;
const ALIKE: f32 = 0.5;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    pub gpu: String,
    pub system: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    pub game: String,
    pub cause: String,
    pub treatment: String,
    pub has_worked: bool,
    pub words: Sketch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Answer {
    words: Sketch,
    causes: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    device: Device,
    revision: u32,
    episodes: Vec<Episode>,
    answers: Vec<Answer>,
}

pub fn file(folder: &Path) -> PathBuf {
    folder.join("memory.json")
}

impl Memory {
    pub fn open(folder: &Path, device: &Device, revision: u32) -> Self {
        let mut memory: Self = fs::read(file(folder))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if memory.device != *device {
            memory.device = device.clone();
            memory.episodes.retain(|episode| episode.has_worked);
        }
        if memory.revision != revision {
            memory.revision = revision;
            memory.answers.clear();
        }
        memory
    }

    pub fn save(&mut self, folder: &Path, largest: usize) -> io::Result<()> {
        while serde_json::to_vec(self)?.len() > largest {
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

    pub fn successes(&self, cause: &str, treatment: &str) -> usize {
        self.episodes
            .iter()
            .filter(|known| known.has_worked && known.cause == cause)
            .filter(|known| known.treatment == treatment)
            .count()
    }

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

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Achievements, from what the client keeps to show them without a connection:
//! what a game offers, and what the player obtained.

use crate::vdf::Table;
use crate::{children, LARGEST_FILE};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Shown when a game was not translated.
const COMMON_LANGUAGE: &str = "english";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Achievement {
    /// Name given by the makers of the game.
    pub id: String,
    pub name: String,
    pub description: String,
    /// The player should not know what it is about before obtaining it.
    pub is_hidden: bool,
    pub is_unlocked: bool,
    /// Seconds since 1970, 0 if unknown.
    pub unlocked_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub unlocked: usize,
    pub total: usize,
}

fn read(path: &Path) -> Option<Table> {
    if fs::metadata(path).ok()?.len() > LARGEST_FILE {
        return None;
    }
    Table::parse_binary(&fs::read(path).ok()?)
}

fn changed(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

/// `UserGameStats_<account>_<app>.bin`, of the account that played last.
fn obtained(stats: &Path, app: u32) -> Option<PathBuf> {
    let end = format!("_{app}.bin");
    children(stats)
        .filter(|path| {
            let name = path.file_name().and_then(|name| name.to_str());
            name.is_some_and(|name| name.starts_with("UserGameStats_") && name.ends_with(&end))
        })
        .max_by_key(|path| changed(path))
}

/// When something was last obtained, in milliseconds since 1970.
pub fn last_change(stats: &Path, app: u32) -> Option<u64> {
    let since = changed(&obtained(stats, app)?)?
        .duration_since(UNIX_EPOCH)
        .ok()?;
    since.as_millis().try_into().ok()
}

fn words(display: Option<&Table>, name: &str, languages: &[&str]) -> String {
    let Some(display) = display else {
        return String::new();
    };
    // A single text, or one for each language.
    if let Some(text) = display.text(name) {
        return text.to_owned();
    }
    let Some(texts) = display.at(&[name]) else {
        return String::new();
    };
    languages
        .iter()
        .chain([&COMMON_LANGUAGE])
        .filter_map(|language| texts.text(language))
        .find(|text| !text.is_empty())
        .unwrap_or_default()
        .to_owned()
}

/// Those of a game, the last obtained first, then in the order of the game.
/// Empty if the client never received them, or if the game has none.
pub fn achievements(stats: &Path, app: u32, languages: &[&str]) -> Vec<Achievement> {
    let schema = read(&stats.join(format!("UserGameStatsSchema_{app}.bin")));
    let Some(schema) = schema else {
        return Vec::new();
    };
    let state = obtained(stats, app)
        .and_then(|path| read(&path))
        .unwrap_or_default();
    let mut found = Vec::new();
    let groups = schema.at(&[&app.to_string(), "stats"]);
    for (group, table) in groups.into_iter().flat_map(Table::tables) {
        // Each group holds up to 32, as many bits of one number.
        let state = state.at(&["cache", group]);
        let bits = state.and_then(|state| state.number::<i32>("data"));
        let times = state.and_then(|state| state.at(&["AchievementTimes"]));
        for (bit, achievement) in table.at(&["bits"]).into_iter().flat_map(Table::tables) {
            let (Ok(number), Some(id)) = (bit.parse::<u32>(), achievement.text("name")) else {
                continue;
            };
            let is_unlocked =
                bits.is_some_and(|bits| bits.checked_shr(number).unwrap_or(0) & 1 == 1);
            let display = achievement.at(&["display"]);
            let name = words(display, "name", languages);
            found.push(Achievement {
                id: id.to_owned(),
                name: if name.is_empty() { id.to_owned() } else { name },
                description: words(display, "desc", languages),
                is_hidden: display.and_then(|display| display.text("hidden")) == Some("1"),
                is_unlocked,
                unlocked_at: times
                    .filter(|_| is_unlocked)
                    .and_then(|times| times.number(bit))
                    .unwrap_or(0),
            });
        }
    }
    found.sort_by_key(|one| std::cmp::Reverse((one.is_unlocked, one.unlocked_at)));
    found
}

pub fn progress(achievements: &[Achievement]) -> Option<Progress> {
    (!achievements.is_empty()).then(|| Progress {
        unlocked: achievements.iter().filter(|one| one.is_unlocked).count(),
        total: achievements.len(),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn text(name: &str, value: &str) -> Vec<u8> {
        [b"\x01", name.as_bytes(), b"\0", value.as_bytes(), b"\0"].concat()
    }

    fn number(name: &str, value: i32) -> Vec<u8> {
        [b"\x02", name.as_bytes(), b"\0", &value.to_le_bytes()].concat()
    }

    fn table(name: &str, content: &[Vec<u8>]) -> Vec<u8> {
        [b"\0", name.as_bytes(), b"\0", &content.concat(), b"\x08"].concat()
    }

    fn achievement(bit: &str, id: &str, french: &str, hidden: Vec<u8>) -> Vec<u8> {
        let names = [
            text("english", &format!("{id} in English")),
            text("french", french),
        ];
        let words = table("desc", &[text("english", "What to do")]);
        let display = table("display", &[table("name", &names), words, hidden]);
        table(bit, &[text("name", id), display])
    }

    /// As the client writes them, with an account that must never come out.
    pub(crate) fn write_stats(stats: &Path, app: u32) {
        fs::create_dir_all(stats).unwrap();
        let first = table(
            "bits",
            &[
                achievement("0", "FIRST", "Premier pas", number("hidden", 0)),
                achievement("1", "SECRET", "", text("hidden", "1")),
                achievement("31", "LAST", "Dernier", text("hidden", "0")),
            ],
        );
        let score = table("2", &[text("name", "score"), number("type_int", 1)]);
        let groups = table("stats", &[table("1", &[first]), score]);
        let schema = [table(&app.to_string(), &[groups]), vec![8]].concat();
        fs::write(stats.join(format!("UserGameStatsSchema_{app}.bin")), schema).unwrap();
        let times = table(
            "AchievementTimes",
            &[number("0", 1_000), number("31", 2_000)],
        );
        // The first and the last bit.
        let one = table("1", &[number("data", i32::MIN + 1), times]);
        let cache = table(
            "cache",
            &[number("crc", 7), number("PendingChanges", 0), one],
        );
        let path = stats.join(format!("UserGameStats_123456789_{app}.bin"));
        fs::write(path, [cache, vec![8]].concat()).unwrap();
    }

    #[test]
    fn what_was_obtained_comes_first() {
        let folder = tempfile::tempdir().unwrap();
        write_stats(folder.path(), 10);
        let found = achievements(folder.path(), 10, &["french"]);
        let summary: Vec<_> = found
            .iter()
            .map(|one| {
                (
                    one.name.as_str(),
                    one.is_unlocked,
                    one.is_hidden,
                    one.unlocked_at,
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("Dernier", true, false, 2_000),
                ("Premier pas", true, false, 1_000),
                // Without a translation, the common language.
                ("SECRET in English", false, true, 0),
            ]
        );
        assert_eq!(found[0].description, "What to do");
        let expected = Progress {
            unlocked: 2,
            total: 3,
        };
        assert_eq!(progress(&found), Some(expected));
        assert!(last_change(folder.path(), 10).is_some());
    }

    #[test]
    fn missing_and_damaged_files_are_not_failures() {
        let folder = tempfile::tempdir().unwrap();
        assert!(achievements(folder.path(), 10, &[]).is_empty());
        assert_eq!(last_change(folder.path(), 10), None);
        assert_eq!(progress(&[]), None);
        write_stats(folder.path(), 10);
        fs::remove_file(folder.path().join("UserGameStats_123456789_10.bin")).unwrap();
        let locked = achievements(folder.path(), 10, &[]);
        assert_eq!(locked.len(), 3);
        assert!(locked.iter().all(|one| !one.is_unlocked));
        fs::write(folder.path().join("UserGameStatsSchema_10.bin"), b"\0\x01").unwrap();
        assert!(achievements(folder.path(), 10, &[]).is_empty());
    }

    /// Another game whose number ends the same way.
    #[test]
    fn numbers_are_whole() {
        let folder = tempfile::tempdir().unwrap();
        write_stats(folder.path(), 110);
        assert_eq!(last_change(folder.path(), 10), None);
    }
}

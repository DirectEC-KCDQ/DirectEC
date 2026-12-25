// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::wire;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

const FIRST_STEPS: [u32; 2] = [28_001, 28_004];
const LARGEST_VALUE: usize = 4 << 20;

const ON: [u32; 23] = [
    7_002, 3_000, 4_004, 4_006, 4_007, 4_033, 4_034, 4_035, 4_036, 4_037, 4_038, 4_039, 4_040,
    5_000, 5_001, 5_003, 5_009, 6_002, 7_009, 10_000, 14_002, 14_004, 17_001,
];
const OFF: [u32; 131] = [
    1, 6, 7, 9, 11, 16, 19, 20, 21, 3001, 4001, 4008, 4019, 4020, 4022, 4023, 4024, 4030, 4031,
    4032, 5004, 5005, 5006, 5007, 5010, 5011, 5012, 5013, 5014, 6000, 6001, 7001, 7004, 7005, 7006,
    7007, 7008, 7010, 8000, 8001, 8003, 8005, 8006, 8010, 8011, 10_001, 11_001, 11_002, 11_003,
    12_005, 12_006, 12_007, 12_008, 12_009, 13_000, 13_001, 14_001, 14_005, 14_006, 14_007, 14_009,
    14_010, 140_011, 140_012, 140_013, 140_014, 16_002, 16_003, 16_006, 18_209, 18_226, 18_227,
    20_000, 20_003, 20_004, 20_005, 20_006, 20_007, 20_008, 20_009, 21_003, 21_004, 21_006, 21_007,
    21_008, 21_009, 21_010, 21_011, 21_015, 21_016, 22_001, 22_003, 22_004, 22_005, 22_006, 22_008,
    22_011, 22_013, 22_014, 22_015, 22_016, 22_017, 220_018, 22_019, 22_020, 22_021, 22_022,
    22_023, 22_024, 23_001, 24_000, 24_001, 24_005, 24_006, 25_000, 26_000, 26_001, 26_005, 26_006,
    26_012, 27_000, 27_004, 27_008, 27_010, 27_011, 27_012, 28_002, 28_003, 28_005, 28_006, 29_000,
];
const KEYS: [u32; 9] = [
    4002, 4003, 4018, 4029, 18_207, 18_208, 18_215, 21_013, 21_014,
];
const TEXTS: [u32; 18] = [
    5, 8, 4_009, 4_013, 4_014, 4_021, 16_001, 16_004, 16_005, 18_201, 18_223, 140_030, 140_031,
    140_032, 140_033, 140_034, 140_035, 140_036,
];
const LAST_TEXTS: [(u32, &str); 5] = [
    (140_037, ""),
    (7_003, "library"),
    (18_202, "120"),
    (18_210, "high"),
    (21_012, "Native"),
];
const NUMBERS: [(u32, u64); 24] = [
    (4_000, 0),
    (4_010, 0),
    (4_011, 0),
    (4_012, 0),
    (4_017, 0),
    (4_025, 1),
    (7_000, 0),
    (8_004, 0),
    (8_007, 0),
    (8_008, 0),
    (8_009, 0),
    (8_012, 0),
    (8_013, 1),
    (11_000, 100),
    (14_003, 1),
    (14_008, 900),
    (18_000, 4),
    (18_203, 0),
    (18_212, 0),
    (18_214, 60),
    (18_225, 0),
    (24_008, 300),
    (24_009, 600),
    (26_008, 0),
];
const FLOATS: [(u32, f32); 13] = [
    (10, 0.0),
    (12, 0.5),
    (13, 2.0),
    (14, 1.0),
    (4_015, 1.0),
    (4_016, 1.0),
    (4_026, 1.0),
    (4_027, 0.5),
    (4_028, 1.0),
    (26_002, 1.0),
    (26_003, 1.0),
    (26_004, 1.0),
    (26_010, 1.0),
];

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    settings: BTreeMap<u32, Vec<u8>>,
    #[serde(default)]
    texts: BTreeMap<String, String>,
}

pub struct Settings {
    path: PathBuf,
    kept: Kept,
}

impl Settings {
    pub fn open(path: &Path) -> Self {
        let text = std::fs::read(path).unwrap_or_default();
        Self {
            path: path.to_owned(),
            kept: serde_json::from_slice(&text).unwrap_or_default(),
        }
    }

    pub fn message(&self) -> Vec<u8> {
        let on = FIRST_STEPS.iter().chain(&ON);
        let on = on.flat_map(|setting| wire::field(*setting, 1));
        let off = OFF.iter().flat_map(|setting| wire::field(*setting, 0));
        let empty = TEXTS.iter().chain(&KEYS);
        let texts = empty.map(|setting| (*setting, ""));
        let texts = texts
            .chain(LAST_TEXTS)
            .flat_map(|(setting, value)| wire::text_field(setting, value));
        let numbers = NUMBERS
            .iter()
            .flat_map(|(setting, value)| wire::field(*setting, *value));
        let floats = FLOATS
            .iter()
            .flat_map(|(setting, value)| wire::float_field(*setting, *value));
        let own = self.kept.settings.values().flatten().copied();
        on.chain(off)
            .chain(texts)
            .chain(numbers)
            .chain(floats)
            .chain(own)
            .collect()
    }

    pub fn change(&mut self, message: &[u8]) -> io::Result<bool> {
        let Some(fields) = wire::fields(message) else {
            return Ok(false);
        };
        let mut changes: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
        for (number, bytes) in fields {
            changes.entry(number).or_default().extend(bytes);
        }
        self.kept.settings.extend(changes);
        self.save()?;
        Ok(true)
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.kept.texts.get(name).map(String::as_str)
    }

    pub fn set_text(&mut self, name: &str, value: Option<&str>) -> io::Result<()> {
        match value {
            Some(value) if value.len() <= LARGEST_VALUE => {
                if self.text(name) == Some(value) {
                    return Ok(());
                }
                self.kept.texts.insert(name.into(), value.into());
            }
            _ => drop(self.kept.texts.remove(name)),
        }
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let part = self.path.with_extension("part");
        std::fs::write(&part, serde_json::to_vec(&self.kept)?)?;
        std::fs::rename(part, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_with_the_page() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("big-picture/settings.json");
        let mut settings = Settings::open(&path);
        let first = settings.message();
        let known = wire::fields(&first).unwrap();
        let mut numbers: Vec<u32> = known.iter().map(|(number, _)| *number).collect();
        let count = numbers.len();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), count, "no setting is said twice");
        for (setting, value) in [
            (28_001, wire::field(28_001, 1)),
            (7_003, wire::text_field(7_003, "library")),
            (14_008, wire::field(14_008, 900)),
            (26_010, wire::float_field(26_010, 1.0)),
        ] {
            assert!(known.contains(&(setting, &value[..])), "{setting}");
        }
        assert!(settings.change(&wire::field(4022, 1)).unwrap());
        assert!(settings.change(&wire::field(4022, 0)).unwrap());
        assert!(!settings.change(b"otter").unwrap());
        settings.set_text("recent", Some("[1]")).unwrap();
        settings.set_text("gone", Some("x")).unwrap();
        settings.set_text("gone", None).unwrap();
        let again = Settings::open(&path);
        assert_eq!(again.message(), [first, wire::field(4022, 0)].concat());
        assert_eq!(again.text("recent"), Some("[1]"));
        assert_eq!(again.text("gone"), None);
    }

    #[test]
    fn a_damaged_file_is_forgotten() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        std::fs::write(&path, "{ otter").unwrap();
        let mut settings = Settings::open(&path);
        assert_eq!(settings.text("a"), None);
        settings.set_text("a", Some("b")).unwrap();
        assert_eq!(Settings::open(&path).text("a"), Some("b"));
    }
}

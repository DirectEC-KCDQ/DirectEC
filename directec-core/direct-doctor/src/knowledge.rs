// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::words::words;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Directec,
    Wine,
    Dxvk,
    Vkd3d,
    Translator,
    Driver,
    Game,
    Phone,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Fatal,
    Degraded,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub origin: Origin,
    pub severity: Severity,
    pub title: String,
    pub advice: String,
    #[serde(default)]
    pub findings: Vec<String>,
    #[serde(default)]
    pub signs: Vec<String>,
    #[serde(default)]
    pub said: Vec<String>,
    #[serde(default)]
    pub early: bool,
    #[serde(default)]
    pub words: String,
    #[serde(default)]
    pub symptoms: Vec<String>,
    #[serde(default)]
    pub opens: Option<String>,
    #[serde(default)]
    pub treatments: Vec<Recipe>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Recipe {
    Settings {
        label: String,
        set: Map<String, Value>,
        needs: Option<String>,
        bits: Option<u32>,
        #[serde(default)]
        when: BTreeMap<String, Vec<Value>>,
    },
    Other {
        other: String,
    },
    SetAside {
        #[allow(dead_code)]
        set_aside: bool,
    },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Knowledge {
    pub revision: u32,
    pub never: Vec<String>,
    pub first: BTreeMap<String, Vec<String>>,
    pub optional: Vec<String>,
    pub harmless: Vec<String>,
    pub cases: Vec<Case>,
}

impl Knowledge {
    pub fn builtin() -> Self {
        serde_json::from_str(include_str!("knowledge.json")).expect("checked by the tests")
    }

    pub fn case(&self, id: &str) -> Option<&Case> {
        self.cases.iter().find(|case| case.id == id)
    }

    pub fn of_finding(&self, id: &str) -> Option<&Case> {
        self.case(id)
            .or_else(|| (self.cases.iter()).find(|case| case.findings.iter().any(|f| f == id)))
    }

    pub fn is_harmless(&self, text: &str) -> bool {
        self.harmless.iter().any(|part| text.contains(part))
    }

    pub fn is_optional(&self, library: &str) -> bool {
        library.ends_with(".drv") || self.optional.iter().any(|name| library.starts_with(name))
    }

    pub fn of_program(&self, text: &str) -> Option<&Case> {
        self.cases
            .iter()
            .find(|case| case.said.iter().any(|said| text.contains(said)))
    }

    pub fn of_line(&self, text: &str) -> Option<&Case> {
        self.cases
            .iter()
            .find(|case| case.signs.iter().any(|sign| text.contains(sign)))
    }

    pub fn search(&self, query: &HashSet<String>) -> Vec<&Case> {
        const SATURATION: f32 = 1.2;
        const LENGTH: f32 = 0.75;
        let texts: Vec<Vec<String>> = self
            .cases
            .iter()
            .map(|case| {
                words(&case.words)
                    .chain(case.signs.iter().flat_map(|sign| words(sign)))
                    .collect()
            })
            .collect();
        let count = texts.len() as f32;
        let average = texts.iter().map(Vec::len).sum::<usize>() as f32 / count.max(1.0);
        let mut holders: HashMap<&str, f32> = HashMap::new();
        for text in &texts {
            for word in text.iter().collect::<HashSet<_>>() {
                *holders.entry(word).or_default() += 1.0;
            }
        }
        let mut found: Vec<(f32, &Case)> = Vec::new();
        for (case, text) in self.cases.iter().zip(&texts) {
            let mut score = 0.0;
            let mut common = 0;
            for word in query {
                let times = text.iter().filter(|known| *known == word).count() as f32;
                if times == 0.0 {
                    continue;
                }
                common += 1;
                let held = holders[word.as_str()];
                let rarity = (1.0 + (count - held + 0.5) / (held + 0.5)).ln();
                let length = 1.0 - LENGTH + LENGTH * text.len() as f32 / average;
                score += rarity * times * (SATURATION + 1.0) / (times + SATURATION * length);
            }
            if common >= 2 {
                found.push((score, case));
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found.into_iter().map(|(_, case)| case).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use directec_auto_profiler::Settings;

    fn catalogue() -> Vec<(String, String)> {
        let text = include_str!("../../../third_party/manifests/catalog.json");
        let catalogue: Value = serde_json::from_str(text).unwrap();
        let text = |entry: &Value, key: &str| entry[key].as_str().unwrap().to_owned();
        (catalogue["components"].as_array().unwrap().iter())
            .map(|entry| (text(entry, "kind"), text(entry, "id")))
            .collect()
    }

    #[test]
    fn treatments_only_use_what_exists() {
        let knowledge = Knowledge::builtin();
        let catalogue = catalogue();
        let is_kind = |kind: &str| catalogue.iter().any(|(known, _)| known == kind);
        let settings = serde_json::to_value(Settings::default()).unwrap();
        for case in &knowledge.cases {
            for recipe in &case.treatments {
                match recipe {
                    Recipe::Settings { set, needs, .. } => {
                        let mut changed = settings.as_object().unwrap().clone();
                        changed.extend(set.clone());
                        let read: Settings = serde_json::from_value(changed.into())
                            .unwrap_or_else(|error| panic!("{}: {error}", case.id));
                        assert_eq!(read.clone().sanitised(), read, "{}", case.id);
                        assert!(needs.as_deref().is_none_or(is_kind), "{}", case.id);
                    }
                    Recipe::Other { other } => assert!(is_kind(other), "{}: {other}", case.id),
                    Recipe::SetAside { .. } => {}
                }
            }
        }
        let is_known = |id: &String| catalogue.iter().any(|(_, known)| known == id);
        assert!(knowledge.never.iter().all(is_known));
        assert!(knowledge.first.values().flatten().all(is_known));
    }

    #[test]
    fn cases_are_told_apart() {
        let knowledge = Knowledge::builtin();
        let ids: HashSet<_> = knowledge.cases.iter().map(|case| &case.id).collect();
        assert_eq!(ids.len(), knowledge.cases.len());
        for (line, expected) in [
            ("Presenter: Failed to create Vulkan swapchain: VK_ERROR", "swapchain"),
            ("Loading library a.dll (which is needed by b) failed (error c000007b).", "wrong-architecture"),
            ("Wine Mono is not installed", "no-mono"),
            ("out of memory for allocation, base 0000 size 1000", "out-of-memory"),
            ("maintenance5 and/or maintenance6 not supported by this implementation. This is required for correct operation.", "driver-features"),
            ("Null descriptor in VK_EXT_robustness2 is not supported by this implementation.", "driver-features"),
        ] {
            assert_eq!(knowledge.of_line(line).map(|case| case.id.as_str()), Some(expected), "{line}");
        }
        assert_eq!(
            knowledge.of_finding("feature-level").unwrap().id,
            "driver-features"
        );
    }

    #[test]
    fn unknown_errors_find_the_closest_case() {
        let knowledge = Knowledge::builtin();
        let closest = |text: &str| {
            let query = words(text).collect();
            knowledge.search(&query).first().map(|case| case.id.clone())
        };
        assert_eq!(
            closest("mmdevapi:DriverProc audio endpoint gone, stream invalidated").as_deref(),
            Some("no-sound")
        );
        assert_eq!(
            closest("mfplat: media type rejected, video decoder missing").as_deref(),
            Some("codec")
        );
        assert_eq!(closest("ole:apartment something else"), None);
        assert_eq!(closest("the window was moved"), None);
    }
}

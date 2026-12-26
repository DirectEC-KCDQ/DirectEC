// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    pub module: String,
    pub places: BTreeMap<String, String>,
    pub keys: BTreeMap<String, BTreeMap<String, Data>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Data {
    Text(String),
    Number(u32),
    Bytes { hex: String },
}

#[derive(Deserialize)]
struct Manifest {
    schema: u32,
    modules: Vec<Registration>,
}

pub fn registrations() -> &'static [Registration] {
    static ALL: OnceLock<Vec<Registration>> = OnceLock::new();
    ALL.get_or_init(|| {
        let text = include_str!("../../../third_party/manifests/windows-registry.json");
        serde_json::from_str::<Manifest>(text)
            .ok()
            .filter(|manifest| manifest.schema == 1)
            .map(|manifest| manifest.modules)
            .unwrap_or_default()
    })
}

pub(crate) fn place_of(entry: &str) -> Option<&'static str> {
    let mut all = registrations().iter().flat_map(|one| &one.places);
    all.find(|(name, _)| name.eq_ignore_ascii_case(entry))
        .map(|(_, place)| place.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules;

    #[test]
    fn the_shipped_registrations_are_those_of_modules() {
        assert_eq!(registrations().len(), 2);
        for one in registrations() {
            let module = modules().iter().find(|module| module.id == one.module);
            assert!(module.is_some_and(|module| !module.packages.is_empty()));
            assert!(!one.keys.is_empty());
            for place in one.places.values() {
                let mut parts = place.split('/');
                assert!(parts.all(|part| !matches!(part, "" | "." | "..")));
                assert!(!place.contains(['\\', ':']), "{place}");
            }
            for (key, values) in &one.keys {
                assert!(key.starts_with("Software\\"), "{key}");
                assert!(!key.contains("Wow6432Node"), "{key}");
                for data in values.values() {
                    let Data::Bytes { hex } = data else { continue };
                    let is_byte =
                        |byte: &str| byte.len() == 2 && u8::from_str_radix(byte, 16).is_ok();
                    assert!(hex.split(',').all(is_byte), "{key}");
                }
            }
        }
    }

    #[test]
    fn a_place_is_found_whatever_the_capitals() {
        let place = Some("Program Files (x86)/QuickTime/QTSystem/QuickTime.qts");
        assert_eq!(place_of("QuickTime.qts"), place);
        assert_eq!(place_of("quicktime.QTS"), place);
        assert_eq!(place_of("QuickTime"), None);
    }
}

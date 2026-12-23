// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Stack, Target};
use directec_components::Component;

const PROCESS_NAME: usize = 15;

impl Stack {
    pub fn driver_name(&self, build: &str) -> String {
        match &self.gpu_driver {
            Some(driver) => format!("{}@{}", driver.id, driver.sha256),
            None => format!("system@{build}"),
        }
    }

    pub fn shader_stacks(&self) -> Vec<String> {
        let name = |engine: &str, component: &Option<Component>| {
            let version = numbers(&component.as_ref()?.info.version)?;
            Some(format!("{engine}-{version}"))
        };
        [name("dxvk", &self.dxvk), name("vkd3d", &self.vkd3d)]
            .into_iter()
            .flatten()
            .collect()
    }
}

fn numbers(version: &str) -> Option<String> {
    let start = version.find(|c: char| c.is_ascii_digit())?;
    let version = &version[start..];
    let end = version.find(|c: char| !c.is_ascii_digit() && c != '.');
    let mut numbers: Vec<&str> = version[..end.unwrap_or(version.len())]
        .split('.')
        .filter(|number| !number.is_empty())
        .collect();
    numbers.resize(3, "0");
    Some(numbers.join("."))
}

pub fn process_name(target: &Target) -> String {
    let Target::Program { executable, .. } = target else {
        return String::new();
    };
    let name = executable.rsplit(['/', '\\']).next().unwrap_or_default();
    let end = (0..=PROCESS_NAME.min(name.len()))
        .rev()
        .find(|&end| name.is_char_boundary(end));
    name[..end.unwrap_or(0)].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_those_of_the_loader() {
        for (version, expected) in [
            ("3.2.1", "3.2.1"),
            ("3.2", "3.2.0"),
            ("v3.2.1-1-arm64ec", "3.2.1"),
            ("vkd3d-proton-3.2-arm64ec", "3.2.0"),
        ] {
            let version = version.trim_start_matches("vkd3d-proton-");
            assert_eq!(numbers(version).as_deref(), Some(expected));
        }
        assert_eq!(numbers("nightly"), None);
    }

    #[test]
    fn processes_are_named_after_their_program() {
        let name = |executable: &str| {
            process_name(&Target::Program {
                folder: "/games".into(),
                executable: executable.into(),
            })
        };
        assert_eq!(name("DevilMayCry4SpecialEdition.exe"), "DevilMayCry4Spe");
        assert_eq!(name("bin/x64\\a.exe"), "a.exe");
        assert_eq!(name("ééééééééé.exe"), "ééééééé");
        assert_eq!(process_name(&Target::Boot), "");
    }
}

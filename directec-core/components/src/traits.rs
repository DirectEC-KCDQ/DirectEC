// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Kind, PackageInfo, Target};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trait {
    Async,
    Gplasync,
    Gpl,
    BinarySemaphore,
    BinarySemaphoreOption,
    TimelineSemaphore,
    LowLatency,
}

const TIMELINE: (u32, u32) = (2, 5);

#[derive(Default)]
struct Marks {
    is_async: bool,
    has_libraries: bool,
    has_switch: bool,
    has_timeline: bool,
    is_paced: bool,
    version: Option<(u32, u32)>,
}

impl Marks {
    fn read(&mut self, library: &[u8]) {
        let is_text = |byte: &u8| (0x20..0x7f).contains(byte);
        let mut last: &[u8] = b"";
        for text in library.split(|byte| !is_text(byte)) {
            if text.is_empty() {
                continue;
            }
            if last == b"DXVK: " {
                self.version = self.version.or_else(|| version(text));
            }
            last = text;
            match text {
                b"dxvk.enableAsync" | b"DXVK_ASYNC" => self.is_async = true,
                b"dxvk.enableGraphicsPipelineLibrary" => self.has_libraries = true,
                b"DXVK_DISABLE_TIMELINE_SEMAPHORES" | b"VKD3D_DISABLE_TIMELINE_SEMAPHORES" => {
                    self.has_switch = true;
                }
                b"vkd3d_create_timeline_semaphore" => self.has_timeline = true,
                b"dxvk.framePace" | b"DXVK_FRAME_PACE" => self.is_paced = true,
                [b'v', b'0'..=b'9', ..] => self.version = self.version.or_else(|| version(text)),
                _ => {}
            }
        }
    }
}

fn version(text: &[u8]) -> Option<(u32, u32)> {
    let text = std::str::from_utf8(text).ok()?;
    let mut numbers = text.trim_start_matches('v').split(['.', '-']);
    let mut number = || numbers.next()?.parse().ok();
    Some((number()?, number()?))
}

pub(crate) fn read(folder: &Path, info: &PackageInfo) -> Option<Vec<Trait>> {
    if !matches!(info.kind, Kind::Dxvk | Kind::Vkd3d) {
        return None;
    }
    let mut marks = Marks::default();
    for file in &info.files {
        let is_main = ["d3d11.dll", "d3d9.dll", "d3d12core.dll", "d3d12.dll"]
            .iter()
            .any(|name| file.name.eq_ignore_ascii_case(name));
        if is_main && matches!(file.target, Target::System32 | Target::Syswow64) {
            if let Ok(library) = fs::read(folder.join(&file.source)) {
                marks.read(&library);
            }
        }
    }
    let mut found = BTreeSet::new();
    match (marks.is_async, marks.has_libraries) {
        (true, true) => found.insert(Trait::Gplasync),
        (true, false) => found.insert(Trait::Async),
        (false, true) => found.insert(Trait::Gpl),
        (false, false) => false,
    };
    let version = marks.version.filter(|_| info.kind == Kind::Dxvk);
    if marks.has_switch {
        found.insert(Trait::BinarySemaphoreOption);
    } else if marks.has_timeline || version.is_some_and(|version| version >= TIMELINE) {
        found.insert(Trait::TimelineSemaphore);
    } else if version.is_some() {
        found.insert(Trait::BinarySemaphore);
    }
    if marks.is_paced {
        found.insert(Trait::LowLatency);
    }
    Some(found.into_iter().collect())
}

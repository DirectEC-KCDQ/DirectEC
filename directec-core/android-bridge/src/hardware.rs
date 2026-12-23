// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the phone is made of, as far as Android does not tell.

use crate::graphics::{self, Graphics};
use serde::Serialize;

#[derive(Debug, Default, Serialize)]
pub struct Probe {
    page_size: u32,
    cpu_features: Vec<String>,
    #[serde(flatten)]
    graphics: Graphics,
}

pub fn probe() -> Probe {
    // SAFETY: no memory is involved.
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    Probe {
        page_size: u32::try_from(page_size).unwrap_or(0),
        cpu_features: cpu_features(),
        graphics: graphics::read().unwrap_or_default(),
    }
}

fn cpu_features() -> Vec<String> {
    let text = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let line = text.lines().find(|line| line.starts_with("Features"));
    line.and_then(|line| line.split_once(':'))
        .map(|(_, features)| features.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default()
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[cfg(windows)]
#[allow(dead_code)]
#[path = "../src/windows/com.rs"]
mod com;

#[cfg(windows)]
#[path = "game/windows.rs"]
mod windows;

fn main() {
    #[cfg(windows)]
    std::process::exit(windows::play());
}

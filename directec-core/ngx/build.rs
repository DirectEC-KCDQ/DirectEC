// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

fn main() {
    let is = |name: &str, value: &str| std::env::var(name).is_ok_and(|found| found == value);
    if is("CARGO_CFG_TARGET_OS", "windows") && is("PROFILE", "release") {
        for argument in ["/NOENTRY", "/NODEFAULTLIB"] {
            println!("cargo:rustc-cdylib-link-arg={argument}");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        // The name under which Wine looks for SDL.
        println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libSDL2-2.0.so");
    }
}

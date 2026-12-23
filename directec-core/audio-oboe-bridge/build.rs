// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        // winealsa.so asks for this exact name.
        println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libasound.so");
    }
}

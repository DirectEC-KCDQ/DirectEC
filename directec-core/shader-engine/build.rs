// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Compiles Fossilize, and the C++ code between it and this crate.

use std::path::{Path, PathBuf};
use std::{env, fs};

/// The NDK keeps its C++ compiler next to its linker, whose place is known.
fn select_android_compiler() {
    let is_known = env::var_os("CXX_aarch64_linux_android").is_some();
    let linker = env::var("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER");
    let (false, Ok(linker)) = (is_known, linker) else {
        return;
    };
    let linker = PathBuf::from(linker);
    let (Some(folder), Some(name)) = (linker.parent(), linker.file_name()) else {
        return;
    };
    let name = name.to_string_lossy();
    let suffix = if name.ends_with(".cmd") { ".cmd" } else { "" };
    let stem = name.trim_end_matches(suffix);
    let archiver = if cfg!(windows) {
        "llvm-ar.exe"
    } else {
        "llvm-ar"
    };
    // Read by `cc`.
    env::set_var("CC_aarch64_linux_android", &linker);
    env::set_var(
        "CXX_aarch64_linux_android",
        folder.join(format!("{stem}++{suffix}")),
    );
    env::set_var("AR_aarch64_linux_android", folder.join(archiver));
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER");
    let system = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if system != "android" && system != "linux" {
        return;
    }
    let root =
        Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../third_party/fossilize");
    println!(
        "cargo:rerun-if-changed={}",
        root.join("fossilize.cpp").display()
    );
    let spirv = root.join("cli/SPIRV-Headers/include/spirv/unified1");
    for needed in [
        &root.join("rapidjson/include"),
        &root.join("cli/volk"),
        &spirv,
    ] {
        assert!(
            fs::read_dir(needed).is_ok_and(|mut entries| entries.next().is_some()),
            "{} is missing: run tools/fetch_sources.sh",
            needed.display()
        );
    }
    select_android_compiler();

    let mut c = cc::Build::new();
    c.files([root.join("miniz/miniz.c"), root.join("cli/volk/volk.c")])
        .include(root.join("khronos"))
        .include(root.join("cli/volk"))
        // On x86 only, where this is allowed, miniz reads numbers wherever they are. Zig
        // checks the tests, and would end them there.
        .flag_if_supported("-fno-sanitize=alignment")
        .warnings(false)
        .compile("directec_shader_c");

    let sources = [
        "fossilize.cpp",
        "fossilize_application_filter.cpp",
        "fossilize_db.cpp",
        "path.cpp",
        "varint.cpp",
        "cli/device.cpp",
        "cli/fossilize_feature_filter.cpp",
    ];
    let mut cpp = cc::Build::new();
    cpp.cpp(true)
        .std("c++17")
        .files(sources.map(|name| root.join(name)))
        .files(["native/recorder.cpp", "native/replayer.cpp"])
        .include("native")
        .includes(
            [
                "khronos",
                "miniz",
                "rapidjson/include",
                "cli",
                "cli/volk",
                "",
            ]
            .map(|name| root.join(name)),
        )
        .include(spirv)
        // Archives come from other players: a malformed one ends the process, which does
        // nothing else, instead of being misread.
        .flag("-includehardening.h")
        .flag("-fno-exceptions")
        .flag("-fvisibility=hidden")
        .warnings(false);
    if system == "android" {
        cpp.cpp_link_stdlib(None);
    }
    cpp.compile("directec_shader_cpp");
    if system == "android" {
        let compiler = cpp.get_compiler();
        let output = PathBuf::from(env::var("OUT_DIR").unwrap());
        for name in ["c++_static", "c++abi"] {
            let file = format!("lib{name}.a");
            // Only the compiler knows where it keeps it.
            let found = compiler
                .to_command()
                .arg(format!("-print-file-name={file}"))
                .output()
                .expect("the compiler of the NDK must run");
            let found = String::from_utf8_lossy(&found.stdout);
            // Its folder also has a static C library, which must never be found there.
            fs::copy(found.trim(), output.join(&file)).expect("the NDK must have its C++ library");
            println!("cargo:rustc-link-lib=static={name}");
        }
        println!("cargo:rustc-link-search=native={}", output.display());
        println!("cargo:rustc-link-lib=log");
    }
}

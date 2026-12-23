// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Compiles the shaders, for Vulkan 1.0 without any extension.

use naga::back::spv;
use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};
use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::path::PathBuf;
use std::{env, fs};

const SHADERS: [&str; 7] = [
    "copy", "luma", "reduce", "motion", "scene", "blend", "enlarge",
];

fn compile(source: &str) -> Vec<u32> {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    let info = Validator::new(ValidationFlags::all(), Capabilities::IMMEDIATES)
        .validate(&module)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    let options = spv::Options {
        lang_version: (1, 0),
        // Neither names nor an inverted Y axis.
        flags: spv::WriterFlags::empty(),
        // Every coordinate goes through a sampler that clamps, and every loop is short.
        bounds_check_policies: BoundsCheckPolicies {
            index: BoundsCheckPolicy::Unchecked,
            buffer: BoundsCheckPolicy::Unchecked,
            image_load: BoundsCheckPolicy::Unchecked,
            binding_array: BoundsCheckPolicy::Unchecked,
        },
        force_loop_bounding: false,
        ..Default::default()
    };
    spv::write_vec(&module, &info, &options, None).expect("a valid module")
}

fn main() {
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("given by Cargo"));
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=shaders");
    let read = |name: &str| {
        let path = format!("shaders/{name}.wgsl");
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
    };
    let common = read("common");
    let mut code = String::new();
    for name in SHADERS {
        let words = compile(&format!("{common}\n{}", read(name)));
        let name = name.to_uppercase();
        code += &format!("pub const {name}: &[u32] = &{words:?};\n");
    }
    fs::write(output.join("shaders.rs"), code).expect("a writable directory");
}

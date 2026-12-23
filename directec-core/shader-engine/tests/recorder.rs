// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What two sessions of a game leave behind them. No driver is needed.
#![cfg(target_os = "linux")]

use ash::vk::{self, Handle};
use directec_shader_delivery::foz::{Archive, Key};
use directec_shader_engine::{Object, Pipelines, Recorder};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr;

fn address<T>(value: &T) -> *const c_void {
    ptr::from_ref(value).cast()
}

/// Creates one pipeline per shader, twice each as games do.
fn session(folder: &Path, known: &[PathBuf], shaders: &[u32]) {
    let features = vk::PhysicalDeviceFeatures2::default();
    // SAFETY: the structures are those of Vulkan, and live during each call.
    unsafe {
        let recorder = Recorder::new(
            &folder.join("recorded"),
            &folder.join("used"),
            known,
            ptr::null(),
            address(&features),
            ptr::null(),
        )
        .unwrap();
        let layout = vk::PipelineLayout::from_raw(1);
        let info = vk::PipelineLayoutCreateInfo::default();
        assert!(recorder.record(Object::PipelineLayout, layout.as_raw(), address(&info)));
        for (index, shader) in shaders.iter().enumerate() {
            let code = [0x0723_0203, 0x0001_0000, 0, *shader, 0];
            let module = vk::ShaderModule::from_raw(10 + index as u64);
            let info = vk::ShaderModuleCreateInfo::default().code(&code);
            assert!(recorder.record(Object::ShaderModule, module.as_raw(), address(&info)));
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(module)
                .name(c"main");
            let info = vk::ComputePipelineCreateInfo::default()
                .stage(stage)
                .layout(layout)
                .base_pipeline_index(-1);
            for copy in [100, 200] {
                let pipelines = [copy + index as u64];
                assert!(recorder.record_pipelines(
                    Pipelines::Compute,
                    address(&info),
                    &pipelines,
                    ptr::null_mut(),
                    ptr::null(),
                ));
            }
        }
    }
}

/// The pipelines in the archives of this kind, in no particular order.
fn pipelines(folder: &Path, kind: &str) -> Vec<Key> {
    let mut keys = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        if !name.starts_with(kind) {
            continue;
        }
        let archive = Archive::open(&path).unwrap();
        keys.extend(archive.entries().iter().map(|entry| entry.key));
    }
    keys.retain(|key| key.kind.is_pipeline());
    keys.sort();
    keys
}

#[test]
fn a_session_names_the_pipelines_it_used_even_those_already_known() {
    let folder = tempfile::tempdir().unwrap();
    let first = folder.path().join("first");
    let second = folder.path().join("second");
    for path in [&first, &second] {
        std::fs::create_dir(path).unwrap();
    }
    session(&first, &[], &[1, 2]);
    let recorded = pipelines(&first, "recorded");
    assert_eq!(recorded.len(), 2);
    assert_eq!(pipelines(&first, "used"), recorded);
    let known: Vec<PathBuf> = std::fs::read_dir(&first)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_str().unwrap().contains("recorded"))
        .collect();
    session(&second, &known, &[2, 3]);
    let new = pipelines(&second, "recorded");
    assert_eq!(new.len(), 1);
    assert!(!recorded.contains(&new[0]));
    let used = pipelines(&second, "used");
    assert_eq!(used.len(), 2);
    assert!(used.contains(&new[0]));
    assert_eq!(used.iter().filter(|key| recorded.contains(key)).count(), 1);
}

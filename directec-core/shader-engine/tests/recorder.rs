// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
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

fn session(folder: &Path, known: &[PathBuf], shaders: &[u32]) {
    let features = vk::PhysicalDeviceFeatures2::default();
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

unsafe extern "system" fn identify(
    _device: vk::Device,
    info: *const vk::ShaderModuleCreateInfo<'_>,
    output: *mut vk::ShaderModuleIdentifierEXT<'_>,
) {
    unsafe {
        let shader = *(*info).p_code.add(3);
        (*output).identifier_size = 4;
        (&mut (*output).identifier)[..4].copy_from_slice(&shader.to_le_bytes());
    }
}

#[derive(Clone, Copy)]
enum Shader {
    Code(u32),
    Identifier(u32),
}

struct Links(Recorder);

impl Links {
    fn new(folder: &Path) -> Self {
        let features = vk::PhysicalDeviceFeatures2::default();
        let recorder = unsafe {
            Recorder::new(
                &folder.join("recorded"),
                &folder.join("used"),
                &[],
                ptr::null(),
                address(&features),
                ptr::null(),
            )
        };
        Self(recorder.unwrap())
    }

    fn keep(&self, info: &vk::GraphicsPipelineCreateInfo<'_>, pipeline: u64) -> bool {
        unsafe {
            self.0.record_pipelines(
                Pipelines::Graphics,
                address(info),
                &[pipeline],
                ptr::dangling_mut(),
                identify as *const c_void,
            )
        }
    }

    fn library(
        &self,
        pipeline: u64,
        part: vk::GraphicsPipelineLibraryFlagsEXT,
        shader: Option<(vk::ShaderStageFlags, Shader)>,
    ) -> bool {
        let mut code = [0x0723_0203, 0x0001_0000, 0, 0, 0];
        let mut name = [0; 4];
        let mut stages = Vec::new();
        let mut module;
        let mut identifier;
        if let Some((stage, shader)) = shader {
            let mut info = vk::PipelineShaderStageCreateInfo::default()
                .stage(stage)
                .name(c"main");
            match shader {
                Shader::Code(shader) => {
                    code[3] = shader;
                    module = vk::ShaderModuleCreateInfo::default().code(&code);
                    info = info.push_next(&mut module);
                }
                Shader::Identifier(shader) => {
                    name = shader.to_le_bytes();
                    identifier = vk::PipelineShaderStageModuleIdentifierCreateInfoEXT::default()
                        .identifier(&name);
                    info = info.push_next(&mut identifier);
                }
            }
            stages.push(info);
        }
        let mut part = vk::GraphicsPipelineLibraryCreateInfoEXT::default().flags(part);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .flags(vk::PipelineCreateFlags::LIBRARY_KHR)
            .stages(&stages)
            .push_next(&mut part);
        self.keep(&info, pipeline)
    }

    fn link(&self, pipeline: u64, libraries: [u64; 4]) {
        let libraries = libraries.map(vk::Pipeline::from_raw);
        let mut libraries = vk::PipelineLibraryCreateInfoKHR::default().libraries(&libraries);
        self.keep(
            &vk::GraphicsPipelineCreateInfo::default().push_next(&mut libraries),
            pipeline,
        );
    }
}

#[test]
fn a_reused_handle_never_names_the_library_that_had_it_before() {
    use vk::GraphicsPipelineLibraryFlagsEXT as Part;
    const VERTEX: vk::ShaderStageFlags = vk::ShaderStageFlags::VERTEX;
    const FRAGMENT: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
    let folder = tempfile::tempdir().unwrap();
    let links = Links::new(folder.path());
    let vertex = |handle, shader| {
        links.library(
            handle,
            Part::PRE_RASTERIZATION_SHADERS,
            Some((VERTEX, shader)),
        )
    };
    let fragment =
        |handle, shader| links.library(handle, Part::FRAGMENT_SHADER, Some((FRAGMENT, shader)));
    assert!(links.library(1, Part::VERTEX_INPUT_INTERFACE, None));
    assert!(links.library(2, Part::FRAGMENT_OUTPUT_INTERFACE, None));
    assert!(vertex(10, Shader::Code(1)));
    assert!(fragment(11, Shader::Code(2)));
    links.link(100, [1, 10, 11, 2]);
    vertex(11, Shader::Identifier(1));
    fragment(10, Shader::Identifier(2));
    links.link(101, [1, 11, 10, 2]);
    vertex(11, Shader::Identifier(3));
    links.link(102, [1, 11, 10, 2]);
    drop(links);
    let recorded = pipelines(folder.path(), "recorded");
    assert_eq!(recorded.len(), 5, "four libraries, and what they make");
    assert_eq!(pipelines(folder.path(), "used"), recorded);
}

#[repr(C)]
struct Binaries {
    kind: i32,
    next: *const c_void,
    count: u32,
    binaries: *const u64,
}

#[test]
fn a_pipeline_that_cannot_be_kept_is_not_mistaken_for_the_former_one() {
    use vk::GraphicsPipelineLibraryFlagsEXT as Part;
    for kind in [1_000_483_002, i32::MAX] {
        let folder = tempfile::tempdir().unwrap();
        let links = Links::new(folder.path());
        let fragment = Some((vk::ShaderStageFlags::FRAGMENT, Shader::Code(2)));
        let vertex = Some((vk::ShaderStageFlags::VERTEX, Shader::Code(1)));
        assert!(links.library(1, Part::VERTEX_INPUT_INTERFACE, None));
        assert!(links.library(2, Part::FRAGMENT_OUTPUT_INTERFACE, None));
        assert!(links.library(10, Part::PRE_RASTERIZATION_SHADERS, vertex));
        assert!(links.library(11, Part::FRAGMENT_SHADER, fragment));
        let binary = 1;
        let binaries = Binaries {
            kind,
            next: ptr::null(),
            count: 1,
            binaries: &raw const binary,
        };
        let mut part = vk::GraphicsPipelineLibraryCreateInfoEXT::default()
            .flags(Part::PRE_RASTERIZATION_SHADERS);
        part.p_next = address(&binaries);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .flags(vk::PipelineCreateFlags::LIBRARY_KHR)
            .push_next(&mut part);
        assert!(!links.keep(&info, 11));
        links.link(100, [1, 10, 11, 2]);
        drop(links);
        assert_eq!(pipelines(folder.path(), "recorded").len(), 4);
    }
}

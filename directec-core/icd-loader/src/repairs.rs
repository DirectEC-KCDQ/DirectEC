// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the driver of Qualcomm refuses or keeps to itself, though the graphics processor
//! can do it. All of this was measured on an Adreno 840, with the driver 0.842.44:
//!
//! - a shader that copies a specialization constant with `OpCopyObject` does not compile
//!   (`VK_ERROR_UNKNOWN`). The fixed functions of Direct3D 8 and 9 do it since DXVK 3;
//! - texel buffers work at any multiple of a texel, in every format, but it announces
//!   multiples of 64 bytes only: VKD3D-Proton then gives up on Direct3D 12.

use crate::chain;
use crate::entry::slice;
use ash::vk;
use std::collections::HashSet;
use std::ffi::{c_void, CStr};
use std::ptr::NonNull;

const MAGIC: u32 = 0x0723_0203;
const HEADER: usize = 5;
const OP_TYPE_INT: u32 = 21;
const OP_TYPE_FLOAT: u32 = 22;
const OP_TYPE_VECTOR: u32 = 23;
const OP_SPEC_CONSTANT: u32 = 50;
const OP_SPEC_CONSTANT_OP: u32 = 52;
const OP_COPY_OBJECT: u32 = 83;
const OP_BITCAST: u32 = 124;

/// The same shader, without the copies this driver refuses. `None` if it has none.
///
/// For a number, converting bits to the type they already have is a copy too, in an
/// instruction of the same length.
fn without_copies(code: &[u32]) -> Option<Vec<u32>> {
    if code.first() != Some(&MAGIC) {
        return None;
    }
    let mut numbers = HashSet::new();
    let mut constants = HashSet::new();
    let mut copies = Vec::new();
    let mut position = HEADER;
    while let Some(&first) = code.get(position) {
        let length = (first >> 16) as usize;
        let words = code.get(position..position + length)?;
        match (first & 0xffff, words) {
            (OP_TYPE_INT | OP_TYPE_FLOAT, &[_, id, ..]) => {
                numbers.insert(id);
            }
            (OP_TYPE_VECTOR, &[_, id, component, _]) if numbers.contains(&component) => {
                numbers.insert(id);
            }
            (OP_SPEC_CONSTANT | OP_SPEC_CONSTANT_OP, &[_, kind, id, ..])
                if numbers.contains(&kind) =>
            {
                constants.insert(id);
            }
            (OP_COPY_OBJECT, &[_, _, _, copied]) if constants.contains(&copied) => {
                copies.push(position);
            }
            (_, []) => return None,
            _ => {}
        }
        position += length;
    }
    if copies.is_empty() {
        return None;
    }
    let mut repaired = code.to_vec();
    for position in copies {
        repaired[position] = 4 << 16 | OP_BITCAST;
    }
    Some(repaired)
}

/// # Safety
/// `info` must be valid.
unsafe fn repair(info: &vk::ShaderModuleCreateInfo<'_>) -> Option<Vec<u32>> {
    if info.p_code.is_null() {
        return None;
    }
    // SAFETY: according to the caller.
    without_copies(unsafe { std::slice::from_raw_parts(info.p_code, info.code_size / 4) })
}

/// Calls `call` with a shader the driver accepts.
///
/// # Safety
/// `info` must be valid.
pub unsafe fn with_module<T>(
    info: &vk::ShaderModuleCreateInfo<'_>,
    call: impl FnOnce(&vk::ShaderModuleCreateInfo<'_>) -> T,
) -> T {
    // SAFETY: according to the caller.
    let repaired = unsafe { repair(info) };
    let mut info = *info;
    if let Some(code) = &repaired {
        info.p_code = code.as_ptr();
    }
    call(&info)
}

/// Shaders given along with their pipeline. The structures belong to the application: they
/// point to the repaired shaders until this is dropped.
pub struct Stages {
    replaced: Vec<(
        NonNull<vk::ShaderModuleCreateInfo<'static>>,
        *const u32,
        Vec<u32>,
    )>,
}

impl Stages {
    /// Leaves alone the structures that cannot be modified according to `is_writable`.
    ///
    /// # Safety
    /// The stages must be valid, and nobody else may use them until the result is dropped.
    pub unsafe fn repair<'a>(
        stages: impl Iterator<Item = &'a vk::PipelineShaderStageCreateInfo<'a>>,
        is_writable: impl Fn(*const c_void) -> bool,
    ) -> Self {
        let mut replaced = Vec::new();
        for stage in stages {
            // SAFETY: the chain is valid according to the caller.
            let found =
                unsafe { chain::find(stage.p_next, vk::StructureType::SHADER_MODULE_CREATE_INFO) };
            let info = found.map(|info| info.cast::<vk::ShaderModuleCreateInfo<'static>>());
            let Some(info) = info.and_then(|info| NonNull::new(info.cast_mut())) else {
                continue;
            };
            // SAFETY: the type is that of the structure.
            let Some(code) = (unsafe { repair(info.as_ref()) }) else {
                continue;
            };
            // SAFETY: a field of a valid structure.
            let field = unsafe { &raw mut (*info.as_ptr()).p_code };
            if !field.is_aligned() || !is_writable(field.cast()) {
                continue;
            }
            // SAFETY: just checked, and nobody else uses it.
            let original = unsafe { field.replace(code.as_ptr()) };
            replaced.push((info, original, code));
        }
        Self { replaced }
    }
}

impl Drop for Stages {
    fn drop(&mut self) {
        // Two stages may share a structure.
        for (info, original, _) in self.replaced.iter().rev() {
            // SAFETY: modified by `repair`, whose caller keeps the structure alive.
            unsafe { (*info.as_ptr()).p_code = *original };
        }
    }
}

/// Every stage of these pipelines.
///
/// # Safety
/// `infos` must point to `count` valid structures.
pub unsafe fn graphics_stages<'a>(
    infos: *const vk::GraphicsPipelineCreateInfo<'a>,
    count: u32,
) -> impl Iterator<Item = &'a vk::PipelineShaderStageCreateInfo<'a>> {
    // SAFETY: according to the caller.
    let infos: &'a [vk::GraphicsPipelineCreateInfo<'a>] = unsafe { slice(infos, count) };
    // SAFETY: as above.
    let stages = |info: &'a vk::GraphicsPipelineCreateInfo<'a>| unsafe {
        slice(info.p_stages, info.stage_count)
    };
    infos.iter().flat_map(stages)
}

/// Whether texel buffers can start at any texel, whatever the driver says of it.
pub fn reads_any_texel(driver: vk::DriverId, name: &CStr) -> bool {
    driver == vk::DriverId::QUALCOMM_PROPRIETARY && name.to_bytes().starts_with(b"Adreno (TM) 8")
}

/// # Safety
/// `head` must be null or start a valid chain of writable structures.
pub unsafe fn announce_any_texel(head: *mut c_void) {
    use vk::StructureType as Type;
    // SAFETY: the types are those of the names, in a chain valid according to the caller.
    unsafe {
        if let Some(found) = chain::find_mut(head, Type::PHYSICAL_DEVICE_VULKAN_1_3_PROPERTIES) {
            let found = &mut *found.cast::<vk::PhysicalDeviceVulkan13Properties<'_>>();
            found.storage_texel_buffer_offset_single_texel_alignment = vk::TRUE;
            found.uniform_texel_buffer_offset_single_texel_alignment = vk::TRUE;
        }
        let kind = Type::PHYSICAL_DEVICE_TEXEL_BUFFER_ALIGNMENT_PROPERTIES;
        if let Some(found) = chain::find_mut(head, kind) {
            let found = &mut *found.cast::<vk::PhysicalDeviceTexelBufferAlignmentProperties<'_>>();
            found.storage_texel_buffer_offset_single_texel_alignment = vk::TRUE;
            found.uniform_texel_buffer_offset_single_texel_alignment = vk::TRUE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Header, then `(operation, operands)`.
    fn shader(instructions: &[(u32, &[u32])]) -> Vec<u32> {
        let mut code = vec![MAGIC, 0x0001_0600, 0, 100, 0];
        for (operation, operands) in instructions {
            code.push((operands.len() as u32 + 1) << 16 | operation);
            code.extend(*operands);
        }
        code
    }

    const OP_TYPE_BOOL: u32 = 20;
    const OP_CONSTANT: u32 = 43;
    const OP_SPEC_CONSTANT_TRUE: u32 = 48;

    #[test]
    fn only_copies_of_specialized_numbers_are_replaced() {
        let common: [(u32, &[u32]); 6] = [
            (OP_TYPE_INT, &[1, 32, 0]),
            (OP_TYPE_BOOL, &[2]),
            (OP_CONSTANT, &[1, 3, 7]),
            (OP_SPEC_CONSTANT, &[1, 4, 0]),
            (OP_SPEC_CONSTANT_TRUE, &[2, 5]),
            (OP_COPY_OBJECT, &[1, 6, 3]),
        ];
        // An ordinary constant, and a boolean, which is not a number.
        let kept = shader(&[&common[..], &[(OP_COPY_OBJECT, &[2, 7, 5])]].concat());
        assert_eq!(without_copies(&kept), None);
        let refused = shader(&[&common[..], &[(OP_COPY_OBJECT, &[1, 8, 4])]].concat());
        let accepted = shader(&[&common[..], &[(OP_BITCAST, &[1, 8, 4])]].concat());
        assert_eq!(without_copies(&refused), Some(accepted));
    }

    #[test]
    fn what_cannot_be_read_is_left_to_the_driver() {
        let mut cut = shader(&[
            (OP_TYPE_INT, &[1, 32, 0]),
            (OP_SPEC_CONSTANT, &[1, 4, 0]),
            (OP_COPY_OBJECT, &[1, 8, 4]),
        ]);
        cut.pop();
        for code in [&[][..], &[MAGIC], &[1, 2, 3, 4, 5, 6], &cut] {
            assert_eq!(without_copies(code), None);
        }
        // An empty instruction would never end.
        let endless = [&shader(&[])[..], &[0]].concat();
        assert_eq!(without_copies(&endless), None);
    }

    #[test]
    fn the_application_finds_its_structures_as_it_left_them() {
        let code = shader(&[
            (OP_TYPE_INT, &[1, 32, 0]),
            (OP_SPEC_CONSTANT, &[1, 4, 0]),
            (OP_COPY_OBJECT, &[1, 8, 4]),
        ]);
        let mut module = vk::ShaderModuleCreateInfo::default().code(&code);
        let module = &raw mut module;
        let stage = vk::PipelineShaderStageCreateInfo {
            p_next: module.cast(),
            ..Default::default()
        };
        // Both stages have the same shader.
        let stages = [stage, stage];
        // SAFETY: the structures live until the end.
        unsafe {
            let repaired = Stages::repair(stages.iter(), |_| true);
            assert_ne!((*module).p_code, code.as_ptr());
            assert_eq!((*module).code_size, code.len() * 4);
            assert_eq!(*(*module).p_code.add(code.len() - 4), 4 << 16 | OP_BITCAST);
            drop(repaired);
            assert_eq!((*module).p_code, code.as_ptr());
            // In memory that cannot be written, nothing is tried.
            drop(Stages::repair(stages.iter(), |_| false));
            assert_eq!((*module).p_code, code.as_ptr());
        }
    }

    #[test]
    fn only_what_was_measured_is_announced() {
        let qualcomm = vk::DriverId::QUALCOMM_PROPRIETARY;
        assert!(reads_any_texel(qualcomm, c"Adreno (TM) 840"));
        assert!(!reads_any_texel(qualcomm, c"Adreno (TM) 740"));
        assert!(!reads_any_texel(
            vk::DriverId::ARM_PROPRIETARY,
            c"Mali-G925"
        ));
        let mut alignment = vk::PhysicalDeviceTexelBufferAlignmentProperties::default();
        let mut properties = vk::PhysicalDeviceVulkan13Properties {
            p_next: (&raw mut alignment).cast(),
            ..Default::default()
        };
        // SAFETY: both structures are alive.
        unsafe { announce_any_texel((&raw mut properties).cast()) };
        assert_eq!(
            [
                properties.storage_texel_buffer_offset_single_texel_alignment,
                properties.uniform_texel_buffer_offset_single_texel_alignment,
                alignment.storage_texel_buffer_offset_single_texel_alignment,
                alignment.uniform_texel_buffer_offset_single_texel_alignment,
            ],
            [vk::TRUE; 4]
        );
    }
}

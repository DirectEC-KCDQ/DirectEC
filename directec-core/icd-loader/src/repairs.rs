// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the driver of Qualcomm refuses or keeps to itself, though the graphics processor
//! can do it. All of this was measured on an Adreno 840, with the driver 0.842.44:
//!
//! - a shader that copies a specialization constant with `OpCopyObject` does not compile
//!   (`VK_ERROR_UNKNOWN`). The fixed functions of Direct3D 8 and 9 do it since DXVK 3;
//! - neither does one that loads, outside of its main function, a pointer to memory from a
//!   structure in a global variable. The decompressor of DirectStorage does it, and
//!   VKD3D-Proton compiles it before anything else. The same address in an integer works;
//! - texel buffers work at any multiple of a texel, in every format, but it announces
//!   multiples of 64 bytes only: VKD3D-Proton then gives up on Direct3D 12.

use crate::chain;
use crate::entry::slice;
use ash::vk;
use std::collections::{HashMap, HashSet};
use std::ffi::{c_void, CStr};
use std::ptr::NonNull;

const MAGIC: u32 = 0x0723_0203;
const HEADER: usize = 5;
const OP_TYPE_INT: u32 = 21;
const OP_TYPE_FLOAT: u32 = 22;
const OP_TYPE_VECTOR: u32 = 23;
const OP_TYPE_ARRAY: u32 = 28;
const OP_TYPE_RUNTIME_ARRAY: u32 = 29;
const OP_TYPE_STRUCT: u32 = 30;
const OP_TYPE_POINTER: u32 = 32;
const OP_TYPE_FUNCTION: u32 = 33;
const OP_TYPE_FORWARD_POINTER: u32 = 39;
const OP_SPEC_CONSTANT: u32 = 50;
const OP_SPEC_CONSTANT_OP: u32 = 52;
const OP_LOAD: u32 = 61;
const OP_STORE: u32 = 62;
const OP_COPY_MEMORY: u32 = 63;
const OP_COPY_MEMORY_SIZED: u32 = 64;
const OP_ACCESS_CHAIN: u32 = 65;
const OP_IN_BOUNDS_ACCESS_CHAIN: u32 = 66;
const OP_COPY_OBJECT: u32 = 83;
const OP_CONVERT_PTR_TO_U: u32 = 117;
const OP_CONVERT_U_TO_PTR: u32 = 120;
const OP_BITCAST: u32 = 124;
const PRIVATE: u32 = 6;
const PHYSICAL_STORAGE_BUFFER: u32 = 5349;

/// The operation of each instruction, with all of its words. `None` if the shader is cut or
/// is not one.
fn instructions(code: &[u32]) -> Option<Vec<(u32, &[u32])>> {
    if code.first() != Some(&MAGIC) {
        return None;
    }
    let mut rest = code.get(HEADER..)?;
    let mut found = Vec::new();
    while let Some(&first) = rest.first() {
        let words = rest.get(..(first >> 16) as usize)?;
        // An empty instruction would never end.
        rest = &rest[words.len().max(1)..];
        found.push((first & 0xffff, (!words.is_empty()).then_some(words)?));
    }
    Some(found)
}

/// The same shader, without the copies this driver refuses. `None` if it has none.
///
/// For a number, converting bits to the type they already have is a copy too, in an
/// instruction of the same length.
fn without_copies(code: &[u32]) -> Option<Vec<u32>> {
    let mut numbers = HashSet::new();
    let mut constants = HashSet::new();
    let mut copies = Vec::new();
    let mut position = HEADER;
    for (operation, words) in instructions(code)? {
        match (operation, words) {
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
            _ => {}
        }
        position += words.len();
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

/// The types of a shader that keeps pointers to memory in global structures.
struct Held {
    /// The 64-bit integer that replaces the pointers.
    integer: u32,
    /// The pointers these structures hold.
    pointers: HashSet<u32>,
    structures: HashSet<u32>,
    /// Pointers to these structures.
    bases: HashSet<u32>,
    /// Pointers to a pointer they hold, with the type of the latter.
    members: HashMap<u32, u32>,
}

impl Held {
    /// `None` if there is nothing to repair, or if a structure is used in another way than
    /// member by member in a global variable.
    fn find(instructions: &[(u32, &[u32])]) -> Option<Self> {
        let mut integer = None;
        let mut physical = HashSet::new();
        let mut structures = HashMap::new();
        let mut private = HashMap::new();
        for (operation, words) in instructions {
            match (*operation, *words) {
                (OP_TYPE_INT, &[_, id, 64, 0]) => integer = Some(id),
                (OP_TYPE_FORWARD_POINTER, &[_, id, PHYSICAL_STORAGE_BUFFER])
                | (OP_TYPE_POINTER, &[_, id, PHYSICAL_STORAGE_BUFFER, _]) => {
                    physical.insert(id);
                }
                (OP_TYPE_POINTER, &[_, id, PRIVATE, pointed]) => {
                    private.insert(id, pointed);
                }
                (OP_TYPE_STRUCT, &[_, id, ref members @ ..]) => {
                    structures.insert(id, members);
                }
                _ => {}
            }
        }
        let holds = |id: &u32| {
            let members = structures.get(id).copied().unwrap_or_default();
            members.iter().any(|member| physical.contains(member))
        };
        let held: HashSet<u32> = private.values().copied().filter(holds).collect();
        let pointers: HashSet<u32> = (held.iter().flat_map(|id| structures[id]).copied())
            .filter(|member| physical.contains(member))
            .collect();
        let elsewhere = instructions.iter().any(|(operation, words)| {
            let parts = match (*operation, *words) {
                (OP_TYPE_POINTER, &[_, _, PRIVATE, _]) => &[],
                (
                    OP_TYPE_ARRAY
                    | OP_TYPE_RUNTIME_ARRAY
                    | OP_TYPE_STRUCT
                    | OP_TYPE_POINTER
                    | OP_TYPE_FUNCTION,
                    &[_, _, ref parts @ ..],
                ) => parts,
                _ => &[],
            };
            parts.iter().any(|part| held.contains(part))
        });
        if held.is_empty() || elsewhere {
            return None;
        }
        let to = |ids: &HashSet<u32>| {
            let found = private.iter().filter(|(_, pointed)| ids.contains(pointed));
            found.map(|(&id, &pointed)| (id, pointed)).collect()
        };
        let members: HashMap<u32, u32> = to(&pointers);
        let bases: HashMap<u32, u32> = to(&held);
        Some(Self {
            integer: integer?,
            pointers,
            structures: held,
            bases: bases.into_keys().collect(),
            members,
        })
    }
}

/// The same shader, where global structures hold addresses as integers instead of pointers.
/// `None` if it has none, or if it uses them in a way that is not known here.
fn without_held_pointers(code: &[u32]) -> Option<Vec<u32>> {
    let instructions = instructions(code)?;
    let held = Held::find(&instructions)?;
    let mut repaired = code[..HEADER].to_vec();
    let mut next = code[3];
    // Values that point to a structure, and to a pointer it holds.
    let mut bases = HashSet::new();
    let mut members = HashMap::new();
    let mut is_integer_declared = false;
    for (operation, words) in instructions {
        // Values follow the types: this is no literal of a declaration.
        let kind = words.get(1).copied().unwrap_or_default();
        match (operation, words) {
            (OP_TYPE_INT, &[_, id, ..]) if id == held.integer => {
                if !is_integer_declared {
                    repaired.extend(words);
                }
                is_integer_declared = true;
                continue;
            }
            (OP_TYPE_STRUCT, &[first, id, ref parts @ ..]) if held.structures.contains(&id) => {
                if !is_integer_declared {
                    repaired.extend([4 << 16 | OP_TYPE_INT, held.integer, 64, 0]);
                    is_integer_declared = true;
                }
                repaired.extend([first, id]);
                repaired.extend(parts.iter().map(|part| {
                    let is_pointer = held.pointers.contains(part);
                    if is_pointer {
                        held.integer
                    } else {
                        *part
                    }
                }));
                continue;
            }
            (OP_TYPE_POINTER, &[first, id, storage, _]) if held.members.contains_key(&id) => {
                repaired.extend([first, id, storage, held.integer]);
                continue;
            }
            (OP_LOAD, &[first, kind, id, from, ref access @ ..]) if members.contains_key(&from) => {
                repaired.extend([first, held.integer, next, from]);
                repaired.extend(access);
                repaired.extend([4 << 16 | OP_CONVERT_U_TO_PTR, kind, id, next]);
                next += 1;
                continue;
            }
            (OP_STORE, &[first, to, value, ref access @ ..]) if members.contains_key(&to) => {
                repaired.extend([4 << 16 | OP_CONVERT_PTR_TO_U, held.integer, next, value]);
                repaired.extend([first, to, next]);
                repaired.extend(access);
                next += 1;
                continue;
            }
            (OP_COPY_MEMORY | OP_COPY_MEMORY_SIZED, &[_, to, from, ..])
                if members.contains_key(&to) || members.contains_key(&from) =>
            {
                return None;
            }
            (OP_ACCESS_CHAIN | OP_IN_BOUNDS_ACCESS_CHAIN, &[_, kind, id, from, ..])
                if held.members.contains_key(&kind) =>
            {
                if !bases.contains(&from) {
                    return None;
                }
                members.insert(id, held.members[&kind]);
            }
            // The whole structure at once, or a pointer in a variable of its own.
            _ if is_integer_declared
                && (held.structures.contains(&kind) || held.members.contains_key(&kind)) =>
            {
                return None;
            }
            (_, &[_, kind, id, ..]) if held.bases.contains(&kind) => {
                bases.insert(id);
            }
            _ => {}
        }
        repaired.extend(words);
    }
    repaired[3] = next;
    Some(repaired)
}

/// The shader this driver accepts, if it is not the one given.
fn accepted(code: &[u32]) -> Option<Vec<u32>> {
    let copied = without_copies(code);
    without_held_pointers(copied.as_deref().unwrap_or(code)).or(copied)
}

/// # Safety
/// `info` must be valid.
unsafe fn repair(info: &vk::ShaderModuleCreateInfo<'_>) -> Option<Vec<u32>> {
    if info.p_code.is_null() {
        return None;
    }
    // SAFETY: according to the caller.
    accepted(unsafe { std::slice::from_raw_parts(info.p_code, info.code_size / 4) })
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
        info.code_size = size_of_val(&code[..]);
    }
    call(&info)
}

struct Replaced {
    info: NonNull<vk::ShaderModuleCreateInfo<'static>>,
    /// Size and address of the shader of the application.
    original: (usize, *const u32),
    /// Read by the driver.
    _code: Vec<u32>,
}

/// Shaders given along with their pipeline. The structures belong to the application: they
/// point to the repaired shaders until this is dropped.
pub struct Stages {
    replaced: Vec<Replaced>,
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
            // SAFETY: fields of a valid structure.
            let (size, address) = unsafe {
                let info = info.as_ptr();
                (&raw mut (*info).code_size, &raw mut (*info).p_code)
            };
            let is_usable = |field: *const c_void| {
                field.cast::<*const u32>().is_aligned() && is_writable(field)
            };
            if !is_usable(size.cast()) || !is_usable(address.cast()) {
                continue;
            }
            // SAFETY: just checked, and nobody else uses them.
            let original = unsafe {
                (
                    size.replace(size_of_val(&code[..])),
                    address.replace(code.as_ptr()),
                )
            };
            replaced.push(Replaced {
                info,
                original,
                _code: code,
            });
        }
        Self { replaced }
    }
}

impl Drop for Stages {
    fn drop(&mut self) {
        // Two stages may share a structure.
        for shader in self.replaced.iter().rev() {
            let info = shader.info.as_ptr();
            // SAFETY: modified by `repair`, whose caller keeps the structure alive.
            unsafe { ((*info).code_size, (*info).p_code) = shader.original };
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

    const OP_FUNCTION: u32 = 54;
    const OP_VARIABLE: u32 = 59;

    /// A global structure with two pointers to memory and a size. The first pointer is
    /// stored, then loaded.
    fn holding() -> Vec<(u32, &'static [u32])> {
        vec![
            (OP_TYPE_INT, &[1, 32, 0]),
            (OP_TYPE_FORWARD_POINTER, &[10, PHYSICAL_STORAGE_BUFFER]),
            (OP_TYPE_STRUCT, &[20, 10, 11, 1]),
            (OP_TYPE_STRUCT, &[21, 1]),
            (OP_TYPE_POINTER, &[10, PHYSICAL_STORAGE_BUFFER, 21]),
            (OP_TYPE_POINTER, &[30, PRIVATE, 20]),
            (OP_VARIABLE, &[30, 40, PRIVATE]),
            (OP_TYPE_POINTER, &[31, PRIVATE, 10]),
            (OP_TYPE_POINTER, &[32, PRIVATE, 1]),
            (OP_TYPE_INT, &[2, 64, 0]),
            (OP_CONSTANT, &[1, 3, 0]),
            (OP_FUNCTION, &[1, 50, 0, 4]),
            (OP_CONVERT_U_TO_PTR, &[10, 60, 59]),
            (OP_ACCESS_CHAIN, &[31, 61, 40, 3]),
            (OP_STORE, &[61, 60]),
            (OP_ACCESS_CHAIN, &[32, 62, 40, 3]),
            (OP_LOAD, &[1, 63, 62]),
            (OP_LOAD, &[10, 64, 61, 2, 8]),
        ]
    }

    #[test]
    fn pointers_held_in_global_structures_become_integers() {
        let mut expected = shader(&[
            (OP_TYPE_INT, &[1, 32, 0]),
            (OP_TYPE_FORWARD_POINTER, &[10, PHYSICAL_STORAGE_BUFFER]),
            // Moved before its first use. 11 is no pointer.
            (OP_TYPE_INT, &[2, 64, 0]),
            (OP_TYPE_STRUCT, &[20, 2, 11, 1]),
            (OP_TYPE_STRUCT, &[21, 1]),
            (OP_TYPE_POINTER, &[10, PHYSICAL_STORAGE_BUFFER, 21]),
            (OP_TYPE_POINTER, &[30, PRIVATE, 20]),
            (OP_VARIABLE, &[30, 40, PRIVATE]),
            (OP_TYPE_POINTER, &[31, PRIVATE, 2]),
            (OP_TYPE_POINTER, &[32, PRIVATE, 1]),
            (OP_CONSTANT, &[1, 3, 0]),
            (OP_FUNCTION, &[1, 50, 0, 4]),
            (OP_CONVERT_U_TO_PTR, &[10, 60, 59]),
            (OP_ACCESS_CHAIN, &[31, 61, 40, 3]),
            (OP_CONVERT_PTR_TO_U, &[2, 100, 60]),
            (OP_STORE, &[61, 100]),
            (OP_ACCESS_CHAIN, &[32, 62, 40, 3]),
            (OP_LOAD, &[1, 63, 62]),
            (OP_LOAD, &[2, 101, 61, 2, 8]),
            (OP_CONVERT_U_TO_PTR, &[10, 64, 101]),
        ]);
        // Two more values.
        expected[3] = 102;
        assert_eq!(accepted(&shader(&holding())), Some(expected));
    }

    #[test]
    fn pointers_used_in_other_ways_are_left_alone() {
        let ways: [(usize, (u32, &[u32])); 8] = [
            // No 64-bit integer to replace them.
            (9, (OP_TYPE_INT, &[2, 64, 1])),
            // The structure is also in a buffer, an array or a function.
            (4, (OP_TYPE_POINTER, &[33, PHYSICAL_STORAGE_BUFFER, 20])),
            (4, (OP_TYPE_ARRAY, &[33, 20, 3])),
            (4, (OP_TYPE_FUNCTION, &[33, 1, 20])),
            // It is loaded as a whole, or its pointer is copied without being loaded.
            (17, (OP_LOAD, &[20, 64, 40])),
            (17, (OP_COPY_MEMORY, &[65, 61])),
            // The pointer has a variable of its own, or is in something else.
            (10, (OP_VARIABLE, &[31, 41, PRIVATE])),
            (17, (OP_ACCESS_CHAIN, &[31, 66, 42, 3])),
        ];
        for (position, way) in ways {
            let mut instructions = holding();
            instructions[position] = way;
            assert_eq!(accepted(&shader(&instructions)), None, "{way:?}");
        }
        // Nothing is global here.
        let mut local = holding();
        local[5] = (OP_TYPE_POINTER, &[30, 7, 20]);
        assert_eq!(accepted(&shader(&local)), None);
    }

    #[test]
    fn both_repairs_apply_to_the_same_shader() {
        let mut both = holding();
        both.insert(10, (OP_SPEC_CONSTANT, &[1, 4, 0]));
        both.push((OP_COPY_OBJECT, &[1, 70, 4]));
        let repaired = accepted(&shader(&both)).unwrap();
        assert_eq!(repaired[repaired.len() - 4], 4 << 16 | OP_BITCAST);
        assert_eq!(without_held_pointers(&repaired), None);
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
            assert_eq!(accepted(code), None);
        }
        // An empty instruction would never end.
        let endless = [&shader(&[])[..], &[0]].concat();
        assert_eq!(accepted(&endless), None);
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
            // This one gets longer.
            let held = shader(&holding());
            (*module) = vk::ShaderModuleCreateInfo::default().code(&held);
            let repaired = Stages::repair(stages.iter(), |_| true);
            assert!((*module).code_size > held.len() * 4);
            drop(repaired);
            assert_eq!((*module).p_code, held.as_ptr());
            assert_eq!((*module).code_size, held.len() * 4);
            (*module) = vk::ShaderModuleCreateInfo::default().code(&code);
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

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Compiles the decoder, then makes it reach its buffers by their addresses: WGSL only
//! knows descriptors.

use naga::back::spv;
use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};
use naga::valid::{Capabilities, ValidationFlags, Validator};
use rspirv::binary::Assemble;
use rspirv::dr::{load_words, Instruction, Module, Operand};
use rspirv::spirv::{
    AddressingModel, Capability, Decoration, MemoryAccess, MemoryModel, Op, StorageClass,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::{env, fs};

const SOURCE: &str = "shaders/decode.wgsl";

fn compile(source: &str) -> Vec<u32> {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    let options = spv::Options {
        lang_version: (1, 3),
        // The names say which variable is which.
        flags: spv::WriterFlags::DEBUG,
        // What a block says never leads out of the tables, nor of the block.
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

/// Adds what a module needs, with identifiers of its own.
struct Editor {
    module: Module,
    next: u32,
}

impl Editor {
    fn new_id(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }

    fn global(&mut self, opcode: Op, kind: Option<u32>, operands: Vec<Operand>) -> u32 {
        let id = self.new_id();
        let item = Instruction::new(opcode, kind, Some(id), operands);
        self.module.types_global_values.push(item);
        id
    }

    fn named(&self, name: &str) -> u32 {
        let names = &self.module.debug_names;
        let is_it = |item: &&Instruction| {
            item.class.opcode == Op::Name && item.operands[1] == Operand::LiteralString(name.into())
        };
        let item = names.iter().find(is_it);
        let item = item.unwrap_or_else(|| panic!("no variable is called {name}"));
        item.operands[0].id_ref_any().expect("an identifier")
    }

    fn find(&self, opcode: Op, operands: &[Operand]) -> u32 {
        let mut globals = self.module.types_global_values.iter();
        globals
            .find(|item| item.class.opcode == opcode && item.operands == operands)
            .and_then(|item| item.result_id)
            .unwrap_or_else(|| panic!("no {opcode:?} with {operands:?}"))
    }
}

/// Where the address of a buffer is.
#[derive(Clone, Copy)]
enum Address {
    Variable(u32),
    Constant(u32),
}

/// Replaces the variables that stand for buffers by pointers made of addresses.
fn use_addresses(module: Module) -> Module {
    const PHYSICAL: Operand = Operand::StorageClass(StorageClass::PhysicalStorageBuffer);
    let next = module.header.as_ref().expect("a header").bound;
    let mut editor = Editor { module, next };
    let integer = [Operand::LiteralBit32(32), Operand::LiteralBit32(0)];
    let word = editor.find(Op::TypeInt, &integer);
    let two = [Operand::IdRef(word), Operand::LiteralBit32(2)];
    let pair = editor.find(Op::TypeVector, &two);

    let halves = [0, 1].map(|index| {
        let zero = vec![Operand::LiteralBit32(0)];
        let half = editor.global(Op::SpecConstant, Some(word), zero);
        let place = vec![
            Operand::IdRef(half),
            Operand::Decoration(Decoration::SpecId),
            Operand::LiteralBit32(index),
        ];
        let place = Instruction::new(Op::Decorate, None, None, place);
        editor.module.annotations.push(place);
        Operand::IdRef(half)
    });
    let tables = editor.global(Op::SpecConstantComposite, Some(pair), halves.to_vec());
    let addresses = HashMap::from([
        (
            editor.named("blocks"),
            Address::Variable(editor.named("blocks_at")),
        ),
        (
            editor.named("texels"),
            Address::Variable(editor.named("texels_at")),
        ),
        (editor.named("tables"), Address::Constant(tables)),
    ]);

    let Editor { module, next } = &mut editor;
    let is_buffer =
        |operand: &Operand| matches!(operand, Operand::IdRef(id) if addresses.contains_key(id));
    module
        .annotations
        .retain(|item| !is_buffer(&item.operands[0]));
    for entry in &mut module.entry_points {
        entry.operands.retain(|operand| !is_buffer(operand));
    }
    let mut kinds = HashMap::new();
    module.types_global_values.retain(|item| {
        let id = item.result_id.unwrap_or_default();
        if addresses.contains_key(&id) {
            kinds.insert(id, item.result_type.expect("the type of a variable"));
        }
        !addresses.contains_key(&id)
    });
    let mut physical = HashSet::new();
    for item in &mut module.types_global_values {
        let storage = Operand::StorageClass(StorageClass::StorageBuffer);
        if item.class.opcode == Op::TypePointer && item.operands[0] == storage {
            item.operands[0] = PHYSICAL;
            physical.extend(item.result_id);
        }
    }

    let blocks = module
        .functions
        .iter_mut()
        .flat_map(|function| &mut function.blocks);
    for block in blocks {
        let mut reached = HashSet::new();
        for mut item in std::mem::take(&mut block.instructions) {
            for operand in &mut item.operands {
                let Operand::IdRef(used) = operand else {
                    continue;
                };
                let Some(&address) = addresses.get(used) else {
                    continue;
                };
                let mut add = |opcode, kind, operand| {
                    let id = *next;
                    *next += 1;
                    let operands = vec![Operand::IdRef(operand)];
                    let item = Instruction::new(opcode, Some(kind), Some(id), operands);
                    block.instructions.push(item);
                    id
                };
                let address = match address {
                    Address::Variable(variable) => add(Op::Load, pair, variable),
                    Address::Constant(constant) => constant,
                };
                *used = add(Op::Bitcast, kinds[used], address);
            }
            if item
                .result_type
                .is_some_and(|kind| physical.contains(&kind))
            {
                reached.extend(item.result_id);
            }
            if matches!(item.class.opcode, Op::Load | Op::Store)
                && item.operands[0]
                    .id_ref_any()
                    .is_some_and(|id| reached.contains(&id))
            {
                item.operands.extend([
                    Operand::MemoryAccess(MemoryAccess::ALIGNED),
                    Operand::LiteralBit32(4),
                ]);
            }
            block.instructions.push(item);
        }
    }

    let own = |opcode, operands| Instruction::new(opcode, None, None, operands);
    let addresses = Operand::Capability(Capability::PhysicalStorageBufferAddresses);
    module
        .capabilities
        .push(own(Op::Capability, vec![addresses]));
    let extension = Operand::LiteralString("SPV_KHR_physical_storage_buffer".into());
    module.extensions.push(own(Op::Extension, vec![extension]));
    let model = vec![
        Operand::AddressingModel(AddressingModel::PhysicalStorageBuffer64),
        Operand::MemoryModel(MemoryModel::GLSL450),
    ];
    module.memory_model = Some(own(Op::MemoryModel, model));
    module.debug_names.clear();
    module.debug_string_source.clear();
    module.header.as_mut().expect("a header").bound = *next;
    editor.module
}

fn main() {
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("given by Cargo"));
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={SOURCE}");
    let source = fs::read_to_string(SOURCE).unwrap_or_else(|error| panic!("{SOURCE}: {error}"));
    let module = load_words(compile(&source)).expect("what naga wrote");
    let words = use_addresses(module).assemble();
    let code = format!("pub const DECODE: &[u32] = &{words:?};\n");
    fs::write(output.join("shaders.rs"), code).expect("a writable directory");
}

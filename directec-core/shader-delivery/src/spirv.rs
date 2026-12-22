// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! First check of a shader, before any driver sees it.
//!
//! Compilers of drivers have crashed on unusual shaders, and worse. The workflow that
//! keeps the shared library also runs the official validator; this one is on the phone,
//! and refuses what cannot even be read.

const MAGIC: u32 = 0x0723_0203;
const HEADER: usize = 5;
/// Limits every driver has to accept, from the specification of SPIR-V.
const LARGEST_BOUND: u32 = 0x003f_ffff;
/// In 32-bit words.
const LARGEST: usize = 1 << 20;

const OP_ENTRY_POINT: u32 = 15;
const OP_CAPABILITY: u32 = 17;
const OP_FUNCTION: u32 = 54;
const OP_FUNCTION_END: u32 = 56;

/// Capabilities of OpenCL, which Vulkan does not have.
const FOREIGN_CAPABILITIES: [u32; 3] = [4, 5, 6];

/// Reads the encoding of Fossilize: seven bits per byte, the lowest first.
pub fn unpack(data: &[u8], words: usize) -> Option<Vec<u32>> {
    if words > LARGEST {
        return None;
    }
    let mut code = Vec::with_capacity(words);
    let mut bytes = data.iter();
    for _ in 0..words {
        let mut word = 0_u32;
        let mut shift = 0;
        loop {
            let byte = *bytes.next()?;
            word |= u32::from(byte & 0x7f).checked_shl(shift)?;
            if byte & 0x80 == 0 {
                break;
            }
            shift += 7;
        }
        code.push(word);
    }
    bytes.next().is_none().then_some(code)
}

/// Whether the shader is made of whole instructions, for Vulkan.
pub fn check(code: &[u32]) -> Result<(), &'static str> {
    let [magic, version, _, bound, schema] = *code
        .first_chunk::<HEADER>()
        .ok_or("shorter than its header")?;
    if magic != MAGIC {
        return Err("not SPIR-V");
    }
    if version & 0xff00_00ff != 0 || !(0x0001_0000..=0x0001_0600).contains(&version) {
        return Err("unknown version");
    }
    if bound == 0 || bound > LARGEST_BOUND || schema != 0 {
        return Err("invalid header");
    }
    let mut position = HEADER;
    let mut entry_points = 0;
    let mut depth = 0;
    let mut functions = 0;
    while let Some(&first) = code.get(position) {
        let length = (first >> 16) as usize;
        let instruction = code
            .get(position..position + length)
            .filter(|words| !words.is_empty())
            .ok_or("instruction cut")?;
        match first & 0xffff {
            OP_CAPABILITY => {
                let capability = instruction.get(1).ok_or("instruction cut")?;
                if FOREIGN_CAPABILITIES.contains(capability) {
                    return Err("not for Vulkan");
                }
            }
            OP_ENTRY_POINT => entry_points += 1,
            OP_FUNCTION => {
                depth += 1;
                functions += 1;
            }
            OP_FUNCTION_END => depth -= 1,
            _ => {}
        }
        if !(0..=1).contains(&depth) {
            return Err("functions inside of each other");
        }
        position += length;
    }
    if entry_points == 0 || functions == 0 || depth != 0 {
        return Err("without a whole function");
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// `void main() {}`, for a compute shader.
    pub(crate) fn shader(number: u32) -> Vec<u32> {
        let mut code = vec![MAGIC, 0x0001_0300, 0, 10 + number, 0];
        let mut add = |operation: u32, words: &[u32]| {
            code.push((words.len() as u32 + 1) << 16 | operation);
            code.extend(words);
        };
        add(OP_CAPABILITY, &[1]);
        add(14, &[0, 1]);
        add(OP_ENTRY_POINT, &[5, 1, u32::from_le_bytes(*b"main"), 0]);
        add(16, &[1, 17, 1, 1, 1]);
        add(19, &[2]);
        add(33, &[3, 2]);
        add(OP_FUNCTION, &[2, 1, 0, 3]);
        add(248, &[4]);
        add(253, &[]);
        add(OP_FUNCTION_END, &[]);
        code
    }

    pub(crate) fn pack(code: &[u32]) -> Vec<u8> {
        let mut data = Vec::new();
        for &word in code {
            let mut word = word;
            while word >= 0x80 {
                data.push(word as u8 | 0x80);
                word >>= 7;
            }
            data.push(word as u8);
        }
        data
    }

    #[test]
    fn a_shader_is_unpacked_whole() {
        let code = shader(0);
        let data = pack(&code);
        assert_eq!(unpack(&data, code.len()).unwrap(), code);
        assert_eq!(unpack(&data, code.len() + 1), None);
        assert_eq!(unpack(&data, code.len() - 1), None);
        // A number of more than 32 bits.
        assert_eq!(unpack(&[0xff; 12], 1), None);
        assert_eq!(unpack(&[], usize::MAX), None);
    }

    #[test]
    fn only_whole_shaders_of_vulkan_are_accepted() {
        let good = shader(0);
        assert_eq!(check(&good), Ok(()));
        let with = |index: usize, value: u32| {
            let mut code = good.clone();
            code[index] = value;
            check(&code)
        };
        assert!(with(0, 0x0302_2307).is_err());
        assert!(with(1, 0x0002_0000).is_err());
        assert!(with(3, 0).is_err());
        assert!(with(3, LARGEST_BOUND + 1).is_err());
        // The first instruction without length, too long, for OpenCL.
        assert!(with(5, OP_CAPABILITY).is_err());
        assert!(with(5, 0xffff << 16 | OP_CAPABILITY).is_err());
        assert!(with(6, 6).is_err());
        assert!(check(&good[..good.len() - 1]).is_err());
        assert!(check(&good[..3]).is_err());
        assert!(check(&good[..HEADER]).is_err());
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Minimal PE reader: architecture, subsystem and imported modules.
//!
//! Only headers and import tables are read, never the whole file: some games
//! ship executables of several hundred megabytes. Every offset is checked, the
//! input is untrusted.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arch {
    X86,
    X64,
    Arm64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeInfo {
    pub arch: Arch,
    /// Console program, as opposed to a windowed one.
    pub console: bool,
    pub dll: bool,
    pub dotnet: bool,
    pub large_address_aware: bool,
    pub timestamp: u32,
    pub size_of_image: u32,
    /// Lower-case names from the import and delay-import tables.
    pub imports: Vec<String>,
    /// Entry point lives in Valve's `.bind` section: the program needs Steam.
    pub steam_drm: bool,
}

#[derive(Debug)]
pub enum PeError {
    Io(std::io::Error),
    NotPe,
    UnsupportedMachine(u16),
}

impl std::fmt::Display for PeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::NotPe => f.write_str("not a Windows executable"),
            Self::UnsupportedMachine(m) => write!(f, "unsupported machine type {m:#06x}"),
        }
    }
}

impl std::error::Error for PeError {}

impl From<std::io::Error> for PeError {
    fn from(e: std::io::Error) -> Self {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            Self::NotPe
        } else {
            Self::Io(e)
        }
    }
}

struct Section {
    name: [u8; 8],
    virtual_address: u32,
    virtual_size: u32,
    raw_offset: u32,
    raw_size: u32,
}

pub(crate) struct Reader<F> {
    file: F,
    sections: Vec<Section>,
}

pub(crate) fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

impl<F: Read + Seek> Reader<F> {
    pub(crate) fn read_at(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, PeError> {
        let mut bytes = vec![0u8; len];
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    pub(crate) fn file_offset(&self, rva: u32) -> Option<u64> {
        self.sections.iter().find_map(|s| {
            let delta = rva.checked_sub(s.virtual_address)?;
            let mapped = s.virtual_size.max(s.raw_size).min(s.raw_size);
            (delta < mapped).then(|| u64::from(s.raw_offset) + u64::from(delta))
        })
    }

    /// Reads a NUL-terminated module name of reasonable length.
    fn module_name(&mut self, rva: u32) -> Option<String> {
        let offset = self.file_offset(rva)?;
        self.file.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = Vec::with_capacity(64);
        (&mut self.file).take(128).read_to_end(&mut bytes).ok()?;
        let end = bytes.iter().position(|&b| b == 0)?;
        let name = std::str::from_utf8(&bytes[..end]).ok()?;
        let plausible = !name.is_empty() && name.bytes().all(|b| (0x20..0x7F).contains(&b));
        plausible.then(|| name.to_ascii_lowercase())
    }

    /// Walks a descriptor table whose entries hold a name RVA at `name_at`.
    fn descriptors(&mut self, rva: u32, stride: usize, name_at: usize, out: &mut Vec<String>) {
        const MAX_MODULES: usize = 1024;
        let Some(start) = self.file_offset(rva) else {
            return;
        };
        for index in 0..MAX_MODULES {
            let Ok(entry) = self.read_at(start + (index * stride) as u64, stride) else {
                return;
            };
            let Some(name_rva) = u32_at(&entry, name_at).filter(|&n| n != 0) else {
                return;
            };
            if let Some(name) = self.module_name(name_rva) {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
    }
}

/// The fixed part of an executable.
pub(crate) struct Headers<F> {
    pub(crate) reader: Reader<F>,
    arch: Arch,
    timestamp: u32,
    characteristics: u16,
    optional: Vec<u8>,
    /// Where the table of directories starts in `optional`.
    directories: usize,
}

impl<F: Read + Seek> Headers<F> {
    /// Address of a directory, 0 if there is none.
    pub(crate) fn directory(&self, index: usize) -> u32 {
        u32_at(&self.optional, self.directories + index * 8).unwrap_or(0)
    }

    pub(crate) fn parse(file: F) -> Result<Self, PeError> {
        let mut reader = Reader {
            file,
            sections: Vec::new(),
        };
        let dos = reader.read_at(0, 64)?;
        if &dos[..2] != b"MZ" {
            return Err(PeError::NotPe);
        }
        let pe_offset = u64::from(u32_at(&dos, 0x3C).ok_or(PeError::NotPe)?);
        let coff = reader.read_at(pe_offset, 24)?;
        if &coff[..4] != b"PE\0\0" {
            return Err(PeError::NotPe);
        }
        let field16 = |at| u16_at(&coff, at).ok_or(PeError::NotPe);
        let arch = match field16(4)? {
            0x014C => Arch::X86,
            0x8664 => Arch::X64,
            0xAA64 | 0xA641 => Arch::Arm64,
            other => return Err(PeError::UnsupportedMachine(other)),
        };
        let section_count = usize::from(field16(6)?).min(96);
        let timestamp = u32_at(&coff, 8).ok_or(PeError::NotPe)?;
        let optional_size = usize::from(field16(20)?);
        let characteristics = field16(22)?;

        let optional = reader.read_at(pe_offset + 24, optional_size)?;
        let directories = match u16_at(&optional, 0) {
            Some(0x10B) => 96,
            Some(0x20B) => 112,
            _ => return Err(PeError::NotPe),
        };
        let table = reader.read_at(pe_offset + 24 + optional_size as u64, section_count * 40)?;
        reader.sections = table
            .chunks_exact(40)
            .map(|s| Section {
                name: s[..8].try_into().unwrap_or_default(),
                virtual_size: u32_at(s, 8).unwrap_or(0),
                virtual_address: u32_at(s, 12).unwrap_or(0),
                raw_size: u32_at(s, 16).unwrap_or(0),
                raw_offset: u32_at(s, 20).unwrap_or(0),
            })
            .collect();
        Ok(Self {
            reader,
            arch,
            timestamp,
            characteristics,
            optional,
            directories,
        })
    }
}

/// Whether a library for the programs of PCs holds code of ARM64, which only shows in the
/// names of its sections.
pub fn is_arm64ec(path: &Path) -> Result<bool, PeError> {
    let headers = Headers::parse(File::open(path)?)?;
    let mut sections = headers.reader.sections.iter();
    Ok(headers.arch == Arch::X64 && sections.any(|s| &s.name == b".a64xrm\0"))
}

impl PeInfo {
    pub fn read(path: &Path) -> Result<Self, PeError> {
        Self::parse(File::open(path)?)
    }

    pub fn parse(file: impl Read + Seek) -> Result<Self, PeError> {
        let mut headers = Headers::parse(file)?;
        let optional = &headers.optional;
        let entry_point = u32_at(optional, 16).ok_or(PeError::NotPe)?;
        let size_of_image = u32_at(optional, 56).ok_or(PeError::NotPe)?;
        let subsystem = u16_at(optional, 68).ok_or(PeError::NotPe)?;

        let steam_drm = headers.reader.sections.iter().any(|s| {
            s.name.starts_with(b".bind")
                && entry_point
                    .checked_sub(s.virtual_address)
                    .is_some_and(|d| d < s.virtual_size.max(s.raw_size))
        });

        let mut imports = Vec::new();
        for (index, stride, name_at) in [(1, 20, 12), (13, 32, 4)] {
            let table = headers.directory(index);
            headers
                .reader
                .descriptors(table, stride, name_at, &mut imports);
        }

        Ok(Self {
            arch: headers.arch,
            console: subsystem == 3,
            dll: headers.characteristics & 0x2000 != 0,
            dotnet: headers.directory(14) != 0,
            large_address_aware: headers.characteristics & 0x0020 != 0,
            timestamp: headers.timestamp,
            size_of_image,
            imports,
            steam_drm,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Cursor;

    /// Builds a tiny but valid image with one section holding the imports.
    pub(crate) fn synthetic(arch: Arch, imports: &[&str], section: &[u8; 8]) -> Vec<u8> {
        let wide = arch != Arch::X86;
        let (machine, magic, optional_size) = if wide {
            (0x8664u16, 0x20Bu16, 240usize)
        } else {
            (0x014C, 0x10B, 224)
        };
        const RVA: u32 = 0x1000;
        const RAW: u32 = 0x400;
        let mut body = vec![0u8; (imports.len() + 1) * 20];
        for (i, name) in imports.iter().enumerate() {
            let rva = RVA + body.len() as u32;
            body[i * 20 + 12..i * 20 + 16].copy_from_slice(&rva.to_le_bytes());
            body.extend_from_slice(name.as_bytes());
            body.push(0);
        }
        body.resize(0x400, 0);

        let mut image = vec![0u8; RAW as usize];
        image[..2].copy_from_slice(b"MZ");
        image[0x3C] = 0x80;
        let mut put = |at: usize, bytes: &[u8]| image[at..at + bytes.len()].copy_from_slice(bytes);
        put(0x80, b"PE\0\0");
        put(0x84, &machine.to_le_bytes());
        put(0x86, &1u16.to_le_bytes());
        put(0x94, &(optional_size as u16).to_le_bytes());
        put(0x96, &0x0022u16.to_le_bytes());
        let opt = 0x98;
        put(opt, &magic.to_le_bytes());
        put(opt + 16, &(RVA + 0x10).to_le_bytes());
        put(opt + 56, &0x3000u32.to_le_bytes());
        put(opt + 68, &2u16.to_le_bytes());
        let directories = opt + if wide { 112 } else { 96 };
        put(directories + 8, &RVA.to_le_bytes());
        let table = opt + optional_size;
        put(table, section);
        put(table + 8, &0x400u32.to_le_bytes());
        put(table + 12, &RVA.to_le_bytes());
        put(table + 16, &0x400u32.to_le_bytes());
        put(table + 20, &RAW.to_le_bytes());
        image.extend_from_slice(&body);
        image
    }

    #[test]
    fn code_of_arm64_is_told_from_code_of_pcs() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.dll");
        for (section, expected) in [(b".a64xrm\0", true), (b".text\0\0\0", false)] {
            std::fs::write(&path, synthetic(Arch::X64, &[], section)).unwrap();
            assert_eq!(is_arm64ec(&path).unwrap(), expected);
        }
    }

    #[test]
    fn architecture_and_imports_are_read() {
        for arch in [Arch::X86, Arch::X64] {
            let image = synthetic(arch, &["KERNEL32.dll", "d3d9.dll"], b".idata\0\0");
            let info = PeInfo::parse(Cursor::new(image)).unwrap();
            assert_eq!(info.arch, arch);
            assert_eq!(info.imports, ["kernel32.dll", "d3d9.dll"]);
            assert!(info.large_address_aware && !info.console && !info.dll && !info.steam_drm);
        }
    }

    #[test]
    fn steam_wrapped_executables_are_recognised() {
        let image = synthetic(Arch::X86, &["steam_api.dll"], b".bind\0\0\0");
        assert!(PeInfo::parse(Cursor::new(image)).unwrap().steam_drm);
    }

    #[test]
    fn truncated_or_corrupt_images_never_panic() {
        let image = synthetic(Arch::X64, &["a.dll", "b.dll"], b".idata\0\0");
        for len in 0..image.len() {
            let _ = PeInfo::parse(Cursor::new(&image[..len]));
        }
        let mut seed = 0x1234_5678_9ABC_DEF1u64;
        for _ in 0..20_000 {
            let mut fuzzed = image.clone();
            for _ in 0..4 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let at = seed as usize % fuzzed.len();
                fuzzed[at] = (seed >> 32) as u8;
            }
            let _ = PeInfo::parse(Cursor::new(fuzzed));
        }
    }
}

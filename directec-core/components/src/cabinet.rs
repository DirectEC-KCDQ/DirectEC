// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Reads the cabinets of Microsoft installers, without running anything.
//!
//! An installer is a program followed by a cabinet, whose files are often installers or
//! cabinets themselves. Each one is read once, from its beginning to its end: they are
//! compressed as a whole.

use crate::{Error, Result};
use flate2::{Decompress, FlushDecompress, Status};
use lzxd::{Lzxd, WindowSize};
use std::ops::ControlFlow;

const HEADER: usize = 36;
/// A cabinet in an installer in a cabinet in an installer.
const DEEPEST: usize = 5;
/// What a block holds at most once unpacked.
const LARGEST_BLOCK: usize = 32 * 1024;

/// Receives the name and the content of a file.
pub type OnFile<'a> = dyn FnMut(&str, &[u8]) -> Result<ControlFlow<()>> + 'a;
type OnEntry<'a> = dyn FnMut(&str, &[u8], &mut Budget<'_>) -> Result<()> + 'a;

/// Bounds what a file made on purpose could take.
pub struct Budget<'a> {
    pub left: u64,
    pub read: u64,
    /// Receives the number of bytes unpacked so far; `false` cancels.
    pub on_bytes: &'a mut dyn FnMut(u64) -> bool,
}

impl Budget<'_> {
    fn spend(&mut self, bytes: usize) -> Result<()> {
        let bytes = bytes as u64;
        self.left = self
            .left
            .checked_sub(bytes)
            .ok_or(Error::TooLarge("unpacked size"))?;
        self.read += bytes;
        if (self.on_bytes)(self.read) {
            Ok(())
        } else {
            Err(Error::Cancelled)
        }
    }
}

struct Entry {
    name: String,
    folder: usize,
    start: usize,
    size: usize,
}

struct Folder {
    blocks_at: usize,
    blocks: usize,
    method: u16,
}

struct Cabinet<'a> {
    bytes: &'a [u8],
    folders: Vec<Folder>,
    entries: Vec<Entry>,
    /// Bytes reserved in each block.
    reserved: usize,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    let part = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes(part.try_into().ok()?).into())
}

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    let part = bytes.get(at..at.checked_add(4)?)?;
    usize::try_from(u32::from_le_bytes(part.try_into().ok()?)).ok()
}

/// A name ends with a zero byte. Gives the place of what follows.
fn text_at(bytes: &[u8], at: usize) -> Option<(String, usize)> {
    let rest = bytes.get(at..)?;
    let length = rest.iter().take(256).position(|b| *b == 0)?;
    let text = String::from_utf8_lossy(&rest[..length]).into_owned();
    Some((text, at + length + 1))
}

impl<'a> Cabinet<'a> {
    /// `None` if `bytes` does not start with a cabinet: these four letters also are in
    /// the programs that read them.
    fn parse(bytes: &'a [u8]) -> Option<Self> {
        let is_known = bytes.starts_with(b"MSCF")
            && [4, 12, 20].iter().all(|at| u32_at(bytes, *at) == Some(0))
            && bytes.get(24..26) == Some(&[3, 1]);
        let size = u32_at(bytes, 8).filter(|size| *size > HEADER)?;
        let bytes = bytes.get(..size).filter(|_| is_known)?;
        let flags = u16_at(bytes, 30)?;
        let mut at = HEADER;
        let (mut in_folder, mut reserved) = (0, 0);
        if flags & 4 != 0 {
            in_folder = usize::from(*bytes.get(at + 2)?);
            reserved = usize::from(*bytes.get(at + 3)?);
            at += 4 + u16_at(bytes, at)?;
        }
        // Names of the cabinets before and after this one, each with its disk.
        for _ in 0..2 * ((flags & 1) + (flags >> 1 & 1)) {
            at = text_at(bytes, at)?.1;
        }
        let mut folders = Vec::new();
        for _ in 0..u16_at(bytes, 26)? {
            folders.push(Folder {
                blocks_at: u32_at(bytes, at)?,
                blocks: u16_at(bytes, at + 4)?,
                method: u16::try_from(u16_at(bytes, at + 6)?).ok()?,
            });
            at += 8 + in_folder;
        }
        let mut entries = Vec::new();
        let mut at = u32_at(bytes, 16)?;
        for _ in 0..u16_at(bytes, 28)? {
            let (name, next) = text_at(bytes, at + 16)?;
            entries.push(Entry {
                name,
                size: u32_at(bytes, at)?,
                start: u32_at(bytes, at + 4)?,
                folder: u16_at(bytes, at + 8)?,
            });
            at = next;
        }
        entries.sort_by_key(|entry| (entry.folder, entry.start));
        Some(Self {
            bytes,
            folders,
            entries,
            reserved,
        })
    }

    /// Calls `on_file` with each file.
    fn read(&self, budget: &mut Budget<'_>, on_file: &mut OnEntry<'_>) -> Result<()> {
        for (index, folder) in self.folders.iter().enumerate() {
            let mut entries = self
                .entries
                .iter()
                .filter(|entry| entry.folder == index)
                .peekable();
            if entries.peek().is_none() {
                continue;
            }
            // Methods that no installer of the manifest needs.
            let Some(mut blocks) = Blocks::new(self, folder) else {
                continue;
            };
            // What was unpacked and is still needed, from `base` in the folder.
            let mut data: Vec<u8> = Vec::new();
            let mut base = 0;
            for entry in entries {
                let end = entry
                    .start
                    .checked_add(entry.size)
                    .ok_or_else(|| broken("file size"))?;
                if entry.start > base {
                    let passed = (entry.start - base).min(data.len());
                    data.drain(..passed);
                    base += passed;
                }
                while base + data.len() < end {
                    let block = blocks.next()?;
                    budget.spend(block.len())?;
                    data.extend_from_slice(block);
                    if entry.start > base {
                        let passed = (entry.start - base).min(data.len());
                        data.drain(..passed);
                        base += passed;
                    }
                }
                // Files that share their content start before `base`.
                if let Some(start) = entry.start.checked_sub(base) {
                    on_file(&entry.name, &data[start..end - base], budget)?;
                }
            }
        }
        Ok(())
    }
}

fn broken(what: &str) -> Error {
    Error::BadMetadata(format!("damaged cabinet: {what}"))
}

struct Blocks<'a> {
    cabinet: &'a Cabinet<'a>,
    at: usize,
    left: usize,
    method: Method,
}

enum Method {
    Stored,
    /// Holds the last block, which the next one refers to.
    Zip(Vec<u8>),
    Lzx(Box<Lzxd>),
}

/// Unpacks a block of the method MSZIP: a complete stream, that may repeat what `last` has.
fn unzip(block: &[u8], last: &[u8], unpacked: usize) -> Result<Vec<u8>> {
    let packed = block
        .strip_prefix(b"CK")
        .ok_or_else(|| broken("block signature"))?;
    let mut stream = Decompress::new(false);
    let mut data = Vec::with_capacity(last.len() + unpacked + 1);
    if let Some(length) = u16::try_from(last.len()).ok().filter(|length| *length > 0) {
        // The last block again, as one that is not compressed and not the end.
        let mut stored = vec![0];
        stored.extend(length.to_le_bytes());
        stored.extend((!length).to_le_bytes());
        stored.extend(last);
        stream
            .decompress_vec(&stored, &mut data, FlushDecompress::None)
            .map_err(|e| broken(&e.to_string()))?;
    }
    let status = stream
        .decompress_vec(packed, &mut data, FlushDecompress::Finish)
        .map_err(|e| broken(&e.to_string()))?;
    if status != Status::StreamEnd || data.len() != last.len() + unpacked {
        return Err(broken("block content"));
    }
    data.drain(..last.len());
    Ok(data)
}

impl<'a> Blocks<'a> {
    fn new(cabinet: &'a Cabinet<'a>, folder: &Folder) -> Option<Self> {
        let method = match (folder.method & 0xF, folder.method >> 8) {
            (0, _) => Method::Stored,
            (1, _) => Method::Zip(Vec::new()),
            (3, bits) => Method::Lzx(Box::new(Lzxd::new(match bits {
                15 => WindowSize::KB32,
                16 => WindowSize::KB64,
                17 => WindowSize::KB128,
                18 => WindowSize::KB256,
                19 => WindowSize::KB512,
                20 => WindowSize::MB1,
                21 => WindowSize::MB2,
                _ => return None,
            }))),
            _ => return None,
        };
        Some(Self {
            cabinet,
            at: folder.blocks_at,
            left: folder.blocks,
            method,
        })
    }

    fn next(&mut self) -> Result<&[u8]> {
        self.left = self
            .left
            .checked_sub(1)
            .ok_or_else(|| broken("too short"))?;
        let bytes = self.cabinet.bytes;
        let sizes = u16_at(bytes, self.at + 4).zip(u16_at(bytes, self.at + 6));
        let (packed, unpacked) = sizes.ok_or_else(|| broken("block"))?;
        let start = self.at + 8 + self.cabinet.reserved;
        self.at = start + packed;
        let block = bytes
            .get(start..self.at)
            .ok_or_else(|| broken("block size"))?;
        // An empty one goes on in another cabinet, which installers do not use.
        if unpacked == 0 || unpacked > LARGEST_BLOCK {
            return Err(broken("block size"));
        }
        match &mut self.method {
            Method::Stored if packed == unpacked => Ok(block),
            Method::Stored => Err(broken("block size")),
            Method::Zip(last) => {
                *last = unzip(block, last, unpacked)?;
                Ok(last)
            }
            Method::Lzx(lzx) => lzx
                .decompress_next(block, unpacked)
                .map_err(|e| broken(&e.to_string())),
        }
    }
}

/// Finds the files of the cabinets held anywhere in `bytes`. `on_file` stops the search
/// inside a file with [`ControlFlow::Break`].
pub fn walk(bytes: &[u8], budget: &mut Budget<'_>, on_file: &mut OnFile<'_>) -> Result<()> {
    walk_at(0, bytes, budget, on_file)
}

fn walk_at(
    depth: usize,
    bytes: &[u8],
    budget: &mut Budget<'_>,
    on_file: &mut OnFile<'_>,
) -> Result<()> {
    if depth == DEEPEST {
        return Ok(());
    }
    let mut at = 0;
    while let Some(found) = bytes[at..].windows(4).position(|part| part == b"MSCF") {
        at += found;
        let Some(cabinet) = Cabinet::parse(&bytes[at..]) else {
            at += 4;
            continue;
        };
        cabinet.read(budget, &mut |name, file, budget| {
            match on_file(name, file)? {
                ControlFlow::Break(()) => Ok(()),
                ControlFlow::Continue(()) => match walk_at(depth + 1, file, budget, on_file) {
                    // Updates kept in an installer have their cabinets in pieces.
                    Err(Error::BadMetadata(_)) => Ok(()),
                    result => result,
                },
            }
        })?;
        at += cabinet.bytes.len();
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A cabinet of one folder that is not compressed.
    pub fn cabinet(files: &[(&str, &[u8])]) -> Vec<u8> {
        let data: Vec<u8> = files
            .iter()
            .flat_map(|(_, content)| *content)
            .copied()
            .collect();
        let names: usize = files.iter().map(|(name, _)| 17 + name.len()).sum();
        let blocks_at = HEADER + 8 + names;
        let blocks = data.chunks(LARGEST_BLOCK);
        let size = blocks_at + data.len() + 8 * blocks.len();
        let mut cabinet = b"MSCF".to_vec();
        for value in [0, size, 0, HEADER + 8, 0] {
            cabinet.extend(u32::try_from(value).unwrap().to_le_bytes());
        }
        cabinet.extend([3, 1]);
        for value in [1, files.len(), 0, 0, 0] {
            cabinet.extend(u16::try_from(value).unwrap().to_le_bytes());
        }
        cabinet.extend(u32::try_from(blocks_at).unwrap().to_le_bytes());
        cabinet.extend(u16::try_from(blocks.len()).unwrap().to_le_bytes());
        cabinet.extend([0, 0]);
        let mut start = 0;
        for (name, content) in files {
            cabinet.extend(u32::try_from(content.len()).unwrap().to_le_bytes());
            cabinet.extend(u32::try_from(start).unwrap().to_le_bytes());
            cabinet.extend([0; 8]);
            cabinet.extend(name.bytes().chain([0]));
            start += content.len();
        }
        for block in blocks {
            cabinet.extend([0; 4]);
            let length = u16::try_from(block.len()).unwrap().to_le_bytes();
            cabinet.extend(length.iter().chain(&length));
            cabinet.extend(block);
        }
        cabinet
    }

    fn files_of(bytes: &[u8], left: u64) -> Result<Vec<(String, Vec<u8>)>> {
        let mut files = Vec::new();
        let mut on_bytes = |_| true;
        let mut budget = Budget {
            left,
            read: 0,
            on_bytes: &mut on_bytes,
        };
        walk(bytes, &mut budget, &mut |name, file| {
            files.push((name.to_owned(), file.to_vec()));
            Ok(ControlFlow::Continue(()))
        })?;
        Ok(files)
    }

    #[test]
    fn cabinets_inside_a_program_are_found_with_those_they_hold() {
        let large: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        let inner = cabinet(&[("large.dll", &large), ("empty", b"")]);
        let outer = cabinet(&[("readme.txt", b"hello"), ("inner.cab", &inner)]);
        // The program knows the signature it looks for.
        let mut installer = b"MZ program MSCF and its code".to_vec();
        installer.extend(&outer);
        installer.extend(b"signature");
        installer.extend(cabinet(&[("second", b"2")]));
        let files = files_of(&installer, 1 << 20).unwrap();
        let names: Vec<_> = files.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            ["readme.txt", "inner.cab", "large.dll", "empty", "second"]
        );
        assert_eq!(files[0].1, b"hello");
        assert!(files[2].1 == large);
    }

    const LZX: &[u8] = include_bytes!("../testdata/lzx.cab");
    const MSZIP: &[u8] = include_bytes!("../testdata/mszip.cab");

    #[test]
    fn cabinets_made_by_windows_are_unpacked() {
        let expected: String = (0..4000)
            .map(|i| format!("line {i} of the file\r\n"))
            .collect();
        for cabinet in [LZX, MSZIP] {
            let files = files_of(cabinet, 1 << 20).unwrap();
            assert_eq!(files.len(), 2);
            assert_eq!(files[0].0, "first.txt");
            assert!(files[0].1 == expected.as_bytes());
            assert_eq!(files[1], ("second.txt".into(), b"another one".to_vec()));
        }
    }

    #[test]
    fn a_damaged_cabinet_is_an_error_and_never_a_crash() {
        for good in [LZX, MSZIP] {
            for at in (0..good.len()).step_by(11) {
                let mut bad = good.to_vec();
                bad[at] ^= 0xFF;
                let _ = files_of(&bad, 1 << 20);
                let _ = files_of(&good[..at], 1 << 20);
            }
        }
        let mut short = cabinet(&[("a", b"abc")]);
        // More bytes than its block has.
        short[HEADER + 8] = 200;
        assert!(matches!(files_of(&short, 100), Err(Error::BadMetadata(_))));
    }

    #[test]
    fn a_damaged_cabinet_inside_another_does_not_hide_the_rest() {
        let mut inner = cabinet(&[("a", b"abc")]);
        inner[HEADER + 8] = 200;
        let outer = cabinet(&[("update.msp", &inner), ("b", b"kept")]);
        let files = files_of(&outer, 1000).unwrap();
        assert_eq!(files.last().unwrap(), &("b".into(), b"kept".to_vec()));
        // What stops the whole search still does.
        assert!(matches!(files_of(&outer, 78), Err(Error::TooLarge(_))));
    }

    #[test]
    fn what_it_unpacks_is_bounded() {
        let archive = cabinet(&[("a", &[0; 5000])]);
        assert!(matches!(files_of(&archive, 4999), Err(Error::TooLarge(_))));
        assert!(files_of(&archive, 5000).is_ok());
    }
}

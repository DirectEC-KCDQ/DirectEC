// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use alloc::vec;
use alloc::vec::Vec;

const MOST_FUNCTIONS: usize = 1024;
const LONGEST_FUNCTION: usize = 0x4000;
const LONGEST_NAME: usize = 128;
const CONTINUES: u8 = 4 << 3;

pub trait Library {
    fn base(&self) -> u64;
    fn copy(&self, at: u32, into: &mut [u8]) -> bool;
}

fn number(library: &impl Library, at: u32) -> Option<u32> {
    let mut bytes = [0; 4];
    library
        .copy(at, &mut bytes)
        .then(|| u32::from_le_bytes(bytes))
}

fn address(library: &impl Library, at: u32) -> Option<u32> {
    let mut bytes = [0; 8];
    if !library.copy(at, &mut bytes) {
        return None;
    }
    let from_start = u64::from_le_bytes(bytes).checked_sub(library.base())?;
    from_start.try_into().ok()
}

fn is_text(library: &impl Library, at: u32, text: &str) -> bool {
    let mut found = vec![0; text.len() + 1];
    library.copy(at, &mut found) && found.strip_suffix(&[0]) == Some(text.as_bytes())
}

pub fn is_a(library: &impl Library, table: u32, kind: &str) -> bool {
    let check = || {
        let about = address(library, table.checked_sub(8)?)?;
        let kind_at = number(library, about.checked_add(12)?)?;
        kind_at.checked_add(16)
    };
    let name = alloc::format!(".?AV{kind}@@");
    check().is_some_and(|at| is_text(library, at, &name))
}

struct Piece {
    start: u32,
    end: u32,
    about: u32,
}

pub struct Functions(Vec<Piece>);

impl Functions {
    pub fn read(library: &impl Library) -> Option<Self> {
        let header = number(library, 0x3c)?;
        let entry = header.checked_add(24 + 112 + 3 * 8)?;
        let (at, size) = (number(library, entry)?, number(library, entry + 4)?);
        let mut bytes = vec![0; size as usize / 12 * 12];
        if !library.copy(at, &mut bytes) {
            return None;
        }
        let read = |bytes: &[u8]| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let pieces = bytes.chunks_exact(12).map(|one| Piece {
            start: read(one),
            end: read(&one[4..]),
            about: read(&one[8..]),
        });
        Some(Self(pieces.collect()))
    }

    fn has(&self, at: u32) -> bool {
        let (first, last) = (self.0.first(), self.0.last());
        first.is_some_and(|piece| piece.start <= at) && last.is_some_and(|piece| at < piece.end)
    }

    fn end(&self, library: &impl Library, start: u32) -> Option<u32> {
        let at = self.0.binary_search_by_key(&start, |piece| piece.start);
        let mut pieces = self.0[at.ok()?..].iter();
        let mut end = pieces.next()?.end;
        for piece in pieces {
            let mut flags = [0];
            let is_same = piece.start == end
                && library.copy(piece.about, &mut flags)
                && flags[0] & CONTINUES != 0;
            if !is_same {
                break;
            }
            end = piece.end;
        }
        Some(end)
    }

    pub fn find(&self, library: &impl Library, table: u32, name: &str) -> Option<usize> {
        let mut found = None;
        for slot in 0..MOST_FUNCTIONS {
            let entry = table.checked_add(slot as u32 * 8)?;
            let start = address(library, entry).filter(|start| self.has(*start));
            let Some(start) = start else {
                break;
            };
            let Some(end) = self.end(library, start) else {
                continue;
            };
            if has_name(library, start, end, name) && found.replace(slot).is_some() {
                return None;
            }
        }
        found
    }
}

fn has_name(library: &impl Library, start: u32, end: u32, name: &str) -> bool {
    let size = end.saturating_sub(start) as usize;
    let mut code = vec![0; size.min(LONGEST_FUNCTION)];
    if name.len() > LONGEST_NAME || !library.copy(start, &mut code) {
        return false;
    }
    code.windows(7).enumerate().any(|(at, bytes)| {
        let is_address = matches!(bytes[0], 0x48 | 0x4c) && bytes[1] == 0x8d;
        if !is_address || bytes[2] & 0xc7 != 0x05 {
            return false;
        }
        let distance = i32::from_le_bytes([bytes[3], bytes[4], bytes[5], bytes[6]]);
        let next = start.wrapping_add(at as u32 + 7);
        is_text(library, next.wrapping_add_signed(distance), name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: u64 = 0x1_8000_0000;
    const TABLE: u32 = 0x1008;

    struct Made(Vec<u8>);

    impl Library for Made {
        fn base(&self) -> u64 {
            BASE
        }

        fn copy(&self, at: u32, into: &mut [u8]) -> bool {
            let at = at as usize;
            let bytes = self.0.get(at..at + into.len());
            bytes.map(|bytes| into.copy_from_slice(bytes)).is_some()
        }
    }

    impl Made {
        fn put(&mut self, at: u32, bytes: &[u8]) {
            self.0[at as usize..][..bytes.len()].copy_from_slice(bytes);
        }
    }

    fn library(names: &[&str]) -> Made {
        let mut made = Made(vec![0; 0x8000]);
        made.put(0x3c, &0x100u32.to_le_bytes());
        made.put(0x100 + 24 + 112 + 24, &0x4000u32.to_le_bytes());
        made.put(
            0x100 + 24 + 112 + 28,
            &(names.len() as u32 * 12).to_le_bytes(),
        );
        made.put(TABLE - 8, &(BASE + 0x2000).to_le_bytes());
        made.put(0x2000 + 12, &0x2100u32.to_le_bytes());
        made.put(0x2100 + 16, b".?AVOtter@@\0");
        for (at, name) in names.iter().enumerate() {
            let at = at as u32;
            let (start, text) = (0x5000 + at * 0x40, 0x6000 + at * 0x40);
            made.put(TABLE + at * 8, &(BASE + u64::from(start)).to_le_bytes());
            made.put(0x4000 + at * 12, &start.to_le_bytes());
            made.put(0x4000 + at * 12 + 4, &(start + 0x20).to_le_bytes());
            made.put(text, name.as_bytes());
            made.put(start + 3, &[0x4c, 0x8d, 0x0d]);
            made.put(start + 6, &(text - start - 10).to_le_bytes());
        }
        made
    }

    #[test]
    fn a_function_is_found_by_its_name() {
        let library = library(&["LogOn", "LogOff", "LogOnOffline"]);
        let functions = Functions::read(&library).unwrap();
        let find = |name| functions.find(&library, TABLE, name);
        assert_eq!(find("LogOn"), Some(0));
        assert_eq!(find("LogOnOffline"), Some(2));
        assert_eq!(find("LogOnOff"), None);
        assert_eq!(find("Launch"), None);
    }

    #[test]
    fn a_function_may_be_short_or_in_pieces() {
        let mut library = library(&["First", "LogOn", "LogOff"]);
        library.put(TABLE, &(BASE + 0x5030).to_le_bytes());
        library.put(0x4000 + 12 + 4, &0x5042u32.to_le_bytes());
        library.put(0x4000 + 24, &0x5042u32.to_le_bytes());
        library.put(0x4000 + 28, &0x5060u32.to_le_bytes());
        library.put(0x4000 + 32, &0x7000u32.to_le_bytes());
        library.put(0x7000, &[0x21]);
        let functions = Functions::read(&library).unwrap();
        assert_eq!(functions.find(&library, TABLE, "LogOn"), Some(1));
        library.put(0x7000, &[0x01]);
        assert_eq!(functions.find(&library, TABLE, "LogOn"), None);
    }

    #[test]
    fn two_functions_of_the_same_name_are_none() {
        let library = library(&["LogOn", "LogOff", "LogOn"]);
        let functions = Functions::read(&library).unwrap();
        assert_eq!(functions.find(&library, TABLE, "LogOn"), None);
        assert_eq!(functions.find(&library, TABLE, "LogOff"), Some(1));
    }

    #[test]
    fn an_object_says_what_it_is() {
        let library = library(&["LogOn"]);
        assert!(is_a(&library, TABLE, "Otter"));
        assert!(!is_a(&library, TABLE, "Ott"));
        assert!(!is_a(&library, TABLE, "OtterFish"));
        assert!(!is_a(&library, 0x7ff8, "Otter"));
        assert!(!is_a(&library, 0, "Otter"));
    }

    #[test]
    fn a_library_that_lies_about_its_size_is_refused() {
        let mut library = library(&["LogOn"]);
        library.put(0x100 + 24 + 112 + 28, &u32::MAX.to_le_bytes()[..3]);
        assert!(Functions::read(&library).is_none());
    }
}

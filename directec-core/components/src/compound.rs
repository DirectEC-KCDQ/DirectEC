// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

const MAGIC: &[u8] = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1";
const HEADER: usize = 512;
const NAMED_BY_HEADER: usize = 109;
const ENTRY: usize = 128;
const LAST_SECTOR: u32 = 0xFFFF_FFFA;

struct Compound<'a> {
    bytes: &'a [u8],
    sector: usize,
    next: Vec<u32>,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

fn words(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    (bytes.chunks_exact(4)).map(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
}

impl<'a> Compound<'a> {
    fn open(bytes: &'a [u8]) -> Option<Self> {
        if !bytes.starts_with(MAGIC) {
            return None;
        }
        let shift = word(bytes, 28)? >> 16;
        if !matches!(shift, 9 | 12) {
            return None;
        }
        let mut file = Self {
            bytes,
            sector: 1 << shift,
            next: Vec::new(),
        };
        let mut tables: Vec<u32> = words(bytes.get(76..HEADER)?)
            .take(NAMED_BY_HEADER)
            .collect();
        let count = bytes.len() / file.sector;
        let most = count.div_ceil(file.sector / 4);
        let mut more = word(bytes, 68)?;
        while tables.len() < most {
            let Some(sector) = file.sector(more) else {
                break;
            };
            let (names, last) = sector.split_at(file.sector - 4);
            tables.extend(words(names));
            more = word(last, 0)?;
        }
        let tables = tables.into_iter().filter(|&table| table < LAST_SECTOR);
        for table in tables.take(most) {
            let table: Vec<u32> = words(file.sector(table)?).collect();
            file.next.extend(table);
        }
        Some(file)
    }

    fn sector(&self, number: u32) -> Option<&'a [u8]> {
        if number >= LAST_SECTOR {
            return None;
        }
        let start = (usize::try_from(number).ok()? + 1).checked_mul(self.sector)?;
        self.bytes.get(start..start + self.sector)
    }

    fn chain(&self, first: u32, size: usize) -> Vec<u8> {
        let mut content = Vec::new();
        let mut number = first;
        while content.len() < size {
            let Some(sector) = self.sector(number) else {
                break;
            };
            content.extend_from_slice(sector);
            match self.next.get(number as usize) {
                Some(&next) => number = next,
                None => break,
            }
        }
        content.truncate(size);
        content
    }
}

pub(crate) fn streams(bytes: &[u8]) -> Option<Vec<Vec<u8>>> {
    const STREAM: u8 = 2;
    let file = Compound::open(bytes)?;
    let smallest = word(bytes, 56)?;
    let folder = file.chain(word(bytes, 48)?, bytes.len());
    let mut left = bytes.len();
    let mut found = Vec::new();
    for entry in folder
        .chunks_exact(ENTRY)
        .filter(|entry| entry[66] == STREAM)
    {
        let (Some(first), Some(size)) = (word(entry, 116), word(entry, 120)) else {
            continue;
        };
        if size < smallest {
            continue;
        }
        left = left.checked_sub(usize::try_from(size).ok()?)?;
        found.push(file.chain(first, size as usize));
    }
    Some(found)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn compound(content: &[u8]) -> Vec<u8> {
        let count = content.len().div_ceil(HEADER);
        assert!(count <= 126 && content.len() >= 4096);
        let mut file = vec![0; HEADER * (count + 3)];
        let mut put =
            |at: usize, value: u32| file[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(28, 9 << 16);
        put(48, 1);
        put(56, 4096);
        put(68, 0xFFFF_FFFE);
        (0..NAMED_BY_HEADER).for_each(|index| put(76 + index * 4, 0xFFFF_FFFF));
        put(76, 0);
        let table = HEADER;
        put(table, 0xFFFF_FFFD);
        put(table + 4, 0xFFFF_FFFE);
        for index in 0..count {
            let next = if index == 0 {
                0xFFFF_FFFE
            } else {
                index as u32 + 1
            };
            put(table + 8 + index * 4, next);
        }
        let folder = HEADER * 2;
        put(folder + 116, count as u32 + 1);
        put(folder + 120, content.len() as u32);
        file[folder + 66] = 2;
        file[..8].copy_from_slice(MAGIC);
        for (index, part) in content.chunks(HEADER).enumerate() {
            let at = HEADER * (2 + count - index);
            file[at..at + part.len()].copy_from_slice(part);
        }
        file
    }

    #[test]
    fn a_file_in_pieces_is_put_together_again() {
        let content: Vec<u8> = (0..9000u32).map(|n| (n * 7 / 3) as u8).collect();
        assert_eq!(streams(&compound(&content)), Some(vec![content]));
        assert_eq!(streams(b"MZ"), None);
    }

    #[test]
    fn a_file_made_on_purpose_ends() {
        let mut file = compound(&[1; 5000]);
        file[HEADER + 8..HEADER + 12].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(streams(&file).map(|found| found.len()), Some(1));
        for size in [8, 40, 100, 600, 1100] {
            let _ = streams(&file[..size]);
        }
        for at in (28..HEADER * 2).step_by(4) {
            let mut file = file.clone();
            file[at..at + 4].copy_from_slice(&0x7FFF_FFFFu32.to_le_bytes());
            let _ = streams(&file);
        }
    }

    #[test]
    fn a_file_that_names_itself_costs_no_more_than_its_size() {
        const SECTORS: usize = 2048;
        let mut file = vec![0; HEADER * (SECTORS + 1)];
        let mut put =
            |at: usize, value: u32| file[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(28, 9 << 16);
        put(48, 1);
        put(56, 4096);
        put(68, 0);
        (0..NAMED_BY_HEADER).for_each(|index| put(76 + index * 4, 0));
        (0..HEADER / 4).for_each(|index| put(HEADER + index * 4, index as u32 % 2));
        let folder = HEADER * 2;
        for entry in 0..HEADER / ENTRY {
            put(folder + entry * ENTRY + 116, 1);
            put(folder + entry * ENTRY + 120, (HEADER * SECTORS / 2) as u32);
        }
        for entry in 0..HEADER / ENTRY {
            file[folder + entry * ENTRY + 66] = 2;
        }
        file[..8].copy_from_slice(MAGIC);
        let compound = Compound::open(&file).unwrap();
        assert!(compound.next.len() <= SECTORS + HEADER / 4);
        assert_eq!(compound.chain(1, file.len()).len(), file.len());
        assert_eq!(streams(&file), None);
    }
}

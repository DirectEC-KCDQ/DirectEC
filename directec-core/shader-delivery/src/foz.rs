// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The archives of Fossilize: a header, then recipes one after the other.
//!
//! The end of an archive may be missing, if the game was killed while it was written.

use crate::{Error, Result};
use flate2::read::ZlibDecoder;
use flate2::Crc;
use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

const MAGIC: [u8; 12] = *b"\x81FOSSILIZEDB";
const MAGIC_LENGTH: u64 = 16;
/// Versions with the same content.
const VERSIONS: std::ops::RangeInclusive<u8> = 5..=6;
const VERSION: u8 = 6;
/// Name of a recipe, then four 32-bit numbers.
const HEADER: usize = 40 + 16;

const STORED: u32 = 1;
const DEFLATED: u32 = 2;

/// Far above the largest known shader, to never fill the memory.
pub const LARGEST_RECIPE: u32 = 16 << 20;
const MOST_RECIPES: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u32)]
pub enum Kind {
    Application = 0,
    Sampler = 1,
    SetLayout = 2,
    PipelineLayout = 3,
    Shader = 4,
    RenderPass = 5,
    Graphics = 6,
    Compute = 7,
    /// Tells which application a recipe belongs to.
    Link = 8,
    RayTracing = 9,
}

impl Kind {
    pub fn from_number(number: u64) -> Option<Self> {
        Some(match number {
            0 => Self::Application,
            1 => Self::Sampler,
            2 => Self::SetLayout,
            3 => Self::PipelineLayout,
            4 => Self::Shader,
            5 => Self::RenderPass,
            6 => Self::Graphics,
            7 => Self::Compute,
            8 => Self::Link,
            9 => Self::RayTracing,
            _ => return None,
        })
    }

    pub fn is_pipeline(self) -> bool {
        matches!(self, Self::Graphics | Self::Compute | Self::RayTracing)
    }
}

/// Written as `6.89a0995b2ae049e0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub kind: Kind,
    pub hash: u64,
}

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{:016x}", self.kind as u32, self.hash)
    }
}

impl std::str::FromStr for Key {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let parse = || {
            let (kind, hash) = text.split_once('.')?;
            Some(Self {
                kind: Kind::from_number(kind.parse().ok()?)?,
                hash: read_hash(hash)?,
            })
        };
        parse().ok_or_else(|| Error::Damaged(text.chars().take(40).collect()))
    }
}

impl serde::Serialize for Key {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for Key {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// Sixteen hexadecimal digits.
pub(crate) fn read_hash(text: &str) -> Option<u64> {
    let is_hash = text.len() == 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_hash
        .then(|| u64::from_str_radix(text, 16).ok())
        .flatten()
}

#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub key: Key,
    offset: u64,
    stored: u32,
    format: u32,
    crc: u32,
    size: u32,
}

impl Entry {
    /// Bytes it takes in an archive.
    pub fn length(&self) -> u64 {
        HEADER as u64 + u64::from(self.stored)
    }
}

/// An archive being read.
pub struct Archive {
    file: File,
    entries: Vec<Entry>,
    /// Where the last whole recipe ends.
    end: u64,
}

impl Archive {
    pub fn open(path: &Path) -> Result<Self> {
        Self::read(File::open(path)?)
    }

    fn read(file: File) -> Result<Self> {
        let length = file.metadata()?.len();
        let mut reader = BufReader::new(file);
        let mut magic = [0; MAGIC_LENGTH as usize];
        match reader.read_exact(&mut magic) {
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
                return Err(Error::UnknownFormat)
            }
            result => result?,
        }
        if magic[..12] != MAGIC || magic[12..15] != [0; 3] || !VERSIONS.contains(&magic[15]) {
            return Err(Error::UnknownFormat);
        }
        let mut entries = Vec::new();
        let mut end = MAGIC_LENGTH;
        while end + HEADER as u64 <= length {
            let mut header = [0; HEADER];
            reader.read_exact(&mut header)?;
            let (name, numbers) = header.split_at(40);
            let number = |index: usize| {
                let bytes = numbers[index * 4..index * 4 + 4].try_into();
                u32::from_le_bytes(bytes.expect("four bytes"))
            };
            let entry = (number(0), number(1), number(2), number(3));
            let (stored, format, crc, size) = entry;
            let offset = end + HEADER as u64;
            if offset + u64::from(stored) > length {
                break;
            }
            end = offset + u64::from(stored);
            reader.seek_relative(i64::from(stored))?;
            // Fossilize ignores what it does not know, as here.
            let Some(key) = read_name(name) else {
                continue;
            };
            if entries.len() == MOST_RECIPES {
                return Err(Error::TooLarge("number of recipes"));
            }
            entries.push(Entry {
                key,
                offset,
                stored,
                format,
                crc,
                size,
            });
        }
        Ok(Self {
            file: reader.into_inner(),
            entries,
            end,
        })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    fn stored(&mut self, entry: &Entry) -> Result<Vec<u8>> {
        if entry.stored > LARGEST_RECIPE || entry.size > LARGEST_RECIPE {
            return Err(Error::TooLarge("size of a recipe"));
        }
        let mut data = vec![0; entry.stored as usize];
        self.file.seek(SeekFrom::Start(entry.offset))?;
        self.file.read_exact(&mut data)?;
        Ok(data)
    }

    /// The recipe itself, once it was checked.
    pub fn content(&mut self, entry: &Entry) -> Result<Vec<u8>> {
        let damaged = || Error::Damaged(entry.key.to_string());
        let data = self.stored(entry)?;
        if entry.crc != 0 {
            let mut crc = Crc::new();
            crc.update(&data);
            if crc.sum() != entry.crc {
                return Err(damaged());
            }
        }
        let content = match entry.format {
            STORED => data,
            DEFLATED => {
                let mut content = Vec::with_capacity(entry.size as usize);
                // One byte more shows that there is too much.
                ZlibDecoder::new(&data[..])
                    .take(u64::from(entry.size) + 1)
                    .read_to_end(&mut content)
                    .map_err(|_| damaged())?;
                content
            }
            _ => return Err(damaged()),
        };
        if content.len() == entry.size as usize {
            Ok(content)
        } else {
            Err(damaged())
        }
    }
}

fn read_name(name: &[u8]) -> Option<Key> {
    let name = std::str::from_utf8(name).ok()?;
    let kind = u64::from_str_radix(name.get(..24)?, 16).ok()?;
    Some(Key {
        kind: Kind::from_number(kind)?,
        hash: read_hash(name.get(24..)?)?,
    })
}

/// An archive being written. A recipe is only written once.
pub struct Writer {
    file: BufWriter<File>,
    keys: HashSet<Key>,
    length: u64,
}

impl Writer {
    pub fn create(path: &Path) -> Result<Self> {
        let mut file = BufWriter::new(File::create(path)?);
        file.write_all(&MAGIC)?;
        file.write_all(&[0, 0, 0, VERSION])?;
        Ok(Self {
            file,
            keys: HashSet::new(),
            length: MAGIC_LENGTH,
        })
    }

    /// Continues an archive, which is created if it does not exist.
    pub fn append(path: &Path) -> Result<Self> {
        let file = match OpenOptions::new().read(true).write(true).open(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Self::create(path),
            result => result?,
        };
        let archive = Archive::read(file)?;
        let mut file = archive.file;
        // A recipe cut in the middle would hide those that follow.
        file.set_len(archive.end)?;
        file.seek(SeekFrom::Start(archive.end))?;
        Ok(Self {
            file: BufWriter::new(file),
            keys: archive.entries.iter().map(|entry| entry.key).collect(),
            length: archive.end,
        })
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn has(&self, key: Key) -> bool {
        self.keys.contains(&key)
    }

    /// Copies a recipe as it is. `false` if it already is there.
    pub fn copy(&mut self, archive: &mut Archive, entry: &Entry) -> Result<bool> {
        if !self.keys.insert(entry.key) {
            return Ok(false);
        }
        let data = archive.stored(entry)?;
        self.write(entry.key, [entry.format, entry.crc, entry.size], &data)?;
        Ok(true)
    }

    /// Adds a recipe that comes from elsewhere. `false` if it already is there.
    pub fn add(&mut self, key: Key, content: &[u8]) -> Result<bool> {
        if !self.keys.insert(key) {
            return Ok(false);
        }
        let mut crc = Crc::new();
        crc.update(content);
        let size = u32::try_from(content.len()).map_err(|_| Error::TooLarge("size of a recipe"))?;
        self.write(key, [STORED, crc.sum(), size], content)?;
        Ok(true)
    }

    fn write(&mut self, key: Key, [format, crc, size]: [u32; 3], data: &[u8]) -> Result<()> {
        write!(self.file, "{:024x}{:016x}", key.kind as u32, key.hash)?;
        for number in [data.len() as u32, format, crc, size] {
            self.file.write_all(&number.to_le_bytes())?;
        }
        self.file.write_all(data)?;
        self.length += (HEADER + data.len()) as u64;
        Ok(())
    }

    /// Makes sure that everything is on the storage.
    pub fn finish(self) -> Result<u64> {
        let length = self.length;
        let file = self
            .file
            .into_inner()
            .map_err(|error| Error::Io(error.into_error()))?;
        file.sync_data()?;
        Ok(length)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(kind: Kind, hash: u64) -> Key {
        Key { kind, hash }
    }

    fn contents(path: &Path) -> Vec<(String, Vec<u8>)> {
        let mut archive = Archive::open(path).unwrap();
        let entries = archive.entries().to_vec();
        entries
            .iter()
            .map(|entry| (entry.key.to_string(), archive.content(entry).unwrap()))
            .collect()
    }

    #[test]
    fn what_is_written_comes_back_in_order() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.foz");
        let mut writer = Writer::create(&path).unwrap();
        assert!(writer.add(key(Kind::Graphics, 0xab), b"sky").unwrap());
        assert!(writer.add(key(Kind::Shader, 1), b"").unwrap());
        assert!(!writer.add(key(Kind::Graphics, 0xab), b"other").unwrap());
        let length = writer.finish().unwrap();
        assert_eq!(length, std::fs::metadata(&path).unwrap().len());
        assert_eq!(
            contents(&path),
            [
                ("6.00000000000000ab".to_owned(), b"sky".to_vec()),
                ("4.0000000000000001".to_owned(), Vec::new()),
            ]
        );
    }

    #[test]
    fn an_archive_cut_by_a_crash_is_continued_after_its_last_whole_recipe() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.foz");
        let mut writer = Writer::create(&path).unwrap();
        writer.add(key(Kind::Shader, 1), b"whole").unwrap();
        let end = writer.length();
        writer
            .add(key(Kind::Shader, 2), b"cut in the middle")
            .unwrap();
        let length = writer.finish().unwrap();
        for cut in [length - 3, end + 20] {
            let file = OpenOptions::new().write(true).open(&path).unwrap();
            file.set_len(cut).unwrap();
            drop(file);
            assert_eq!(contents(&path).len(), 1);
            let mut writer = Writer::append(&path).unwrap();
            assert!(!writer.has(key(Kind::Shader, 2)));
            assert!(writer
                .add(key(Kind::Shader, 2), b"cut in the middle")
                .unwrap());
            assert_eq!(writer.finish().unwrap(), length);
            assert_eq!(contents(&path)[1].1, b"cut in the middle");
        }
    }

    #[test]
    fn a_damaged_recipe_is_not_given() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.foz");
        let mut writer = Writer::create(&path).unwrap();
        writer.add(key(Kind::Shader, 1), b"water").unwrap();
        writer.finish().unwrap();
        let good = std::fs::read(&path).unwrap();
        let read = |data: &[u8]| {
            std::fs::write(&path, data).unwrap();
            let mut archive = Archive::open(&path)?;
            let entry = archive.entries()[0];
            archive.content(&entry)
        };
        assert_eq!(read(&good).unwrap(), b"water");
        for (position, value) in [
            // A letter, the format, the size once unpacked.
            (good.len() - 1, b'!'),
            (16 + 44, 7),
            (16 + 52, 9),
        ] {
            let mut bad = good.clone();
            bad[position] = value;
            assert!(matches!(read(&bad), Err(Error::Damaged(_))), "{position}");
        }
        // Sizes are only believed up to a limit.
        let mut bad = good.clone();
        bad[16 + 55] = 0xff;
        assert!(matches!(read(&bad), Err(Error::TooLarge(_))));
        assert!(matches!(read(b"PK\x03\x04"), Err(Error::UnknownFormat)));
        assert!(matches!(read(&[b'x'; 64]), Err(Error::UnknownFormat)));
    }

    #[test]
    fn a_compressed_recipe_cannot_be_larger_than_announced() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.foz");
        let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        packed.write_all(&[0; 100_000]).unwrap();
        let packed = packed.finish().unwrap();
        for (size, is_right) in [(100_000, true), (99_999, false), (100_001, false)] {
            let mut writer = Writer::create(&path).unwrap();
            writer
                .write(key(Kind::Shader, 1), [DEFLATED, 0, size], &packed)
                .unwrap();
            writer.finish().unwrap();
            let mut archive = Archive::open(&path).unwrap();
            let entry = archive.entries()[0];
            assert_eq!(archive.content(&entry).is_ok(), is_right, "{size}");
        }
    }

    #[test]
    fn keys_are_read_as_they_are_written() {
        for text in ["6.89a0995b2ae049e0", "9.0000000000000001"] {
            assert_eq!(text.parse::<Key>().unwrap().to_string(), text);
        }
        for text in ["", "6", "6.1", "77.89a0995b2ae049e0", "6.+9a0995b2ae049e0"] {
            assert!(text.parse::<Key>().is_err(), "{text}");
        }
    }
}

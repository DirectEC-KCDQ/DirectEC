// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Error, Result};
use flate2::read::ZlibDecoder;
use serde::Deserialize;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::fmt::Write;
use std::io::Read;

const MANIFEST: u32 = 0x44BE_C00C;
const CHUNK: u32 = 0xB1FE_3AA2;
const LARGEST_MANIFEST: u64 = 512 << 20;
const LARGEST_CHUNK: u64 = 64 << 20;
const COMPRESSED: u8 = 1;
const ENCRYPTED: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Guid([u32; 4]);

impl Guid {
    fn parse(text: &str) -> Option<Self> {
        if text.len() != 32 || !text.is_ascii() {
            return None;
        }
        let mut parts = [0; 4];
        for (at, part) in parts.iter_mut().enumerate() {
            *part = u32::from_str_radix(&text[at * 8..at * 8 + 8], 16).ok()?;
        }
        Some(Self(parts))
    }
}

impl std::fmt::Display for Guid {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.0.iter().try_for_each(|part| write!(f, "{part:08X}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chunk {
    pub guid: Guid,
    hash: u64,
    group: u8,
    sha1: Option<[u8; 20]>,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub chunk: Guid,
    pub from: u32,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub sha1: Option<[u8; 20]>,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Manifest {
    level: u32,
    pub version: String,
    pub executable: String,
    pub arguments: String,
    pub chunks: HashMap<Guid, Chunk>,
    pub files: Vec<File>,
}

fn unexpected(what: &str) -> Error {
    Error::Unexpected(what.to_owned())
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        if count > self.0.len() {
            return Err(unexpected("the description is cut"));
        }
        let (taken, left) = self.0.split_at(count);
        self.0 = left;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().expect("it has this size"))
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    fn guid(&mut self) -> Result<Guid> {
        Ok(Guid([self.u32()?, self.u32()?, self.u32()?, self.u32()?]))
    }

    fn text(&mut self) -> Result<String> {
        let length = self.u32()? as i32;
        let count = length.unsigned_abs() as usize;
        if length >= 0 {
            let bytes = self.take(count)?;
            let bytes = bytes.strip_suffix(b"\0").unwrap_or(bytes);
            return Ok(String::from_utf8_lossy(bytes).into_owned());
        }
        let bytes = self.take(count.checked_mul(2).ok_or_else(|| unexpected("a text"))?)?;
        let units = bytes
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]));
        let units: Vec<u16> = units.collect();
        let units = units.strip_suffix(&[0]).unwrap_or(&units);
        Ok(String::from_utf16_lossy(units))
    }

    fn count(&mut self, size: usize) -> Result<usize> {
        let count = self.u32()? as usize;
        if count.checked_mul(size).is_none_or(|all| all > self.0.len()) {
            return Err(unexpected("a count is too large"));
        }
        Ok(count)
    }

    fn list<T>(
        &mut self,
        count: usize,
        mut one: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        (0..count).map(|_| one(self)).collect()
    }

    fn section(&mut self) -> Result<Reader<'a>> {
        let size = self.u32()? as usize;
        let left = size.checked_sub(4).ok_or_else(|| unexpected("a size"))?;
        Ok(Reader(self.take(left)?))
    }
}

fn inflate(bytes: &[u8], limit: u64) -> Result<Vec<u8>> {
    let mut clear = Vec::new();
    let mut decoder = ZlibDecoder::new(bytes).take(limit + 1);
    let read = decoder.read_to_end(&mut clear);
    if read.is_err() || clear.len() as u64 > limit {
        return Err(damaged("not compressed as it should be"));
    }
    Ok(clear)
}

fn damaged(what: &str) -> Error {
    directec_content::Error::Damaged(what.to_owned()).into()
}

fn sha1(bytes: &[u8]) -> [u8; 20] {
    Sha1::digest(bytes).into()
}

fn known(sum: [u8; 20]) -> Option<[u8; 20]> {
    (sum != [0; 20]).then_some(sum)
}

impl Manifest {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let manifest = if bytes.starts_with(&MANIFEST.to_le_bytes()) {
            Self::binary(bytes)?
        } else {
            Self::text(bytes)?
        };
        let has_all = (manifest.files.iter())
            .flat_map(|file| &file.parts)
            .all(|part| manifest.chunks.contains_key(&part.chunk));
        if !has_all {
            return Err(unexpected("a chunk is not described"));
        }
        Ok(manifest)
    }

    fn binary(bytes: &[u8]) -> Result<Self> {
        let mut header = Reader(bytes);
        let (_magic, size) = (header.u32()?, header.u32()? as usize);
        let (_clear, _packed) = (header.u32()?, header.u32()?);
        let sum = header.array()?;
        let stored = header.u8()?;
        let body = bytes.get(size..).ok_or_else(|| unexpected("a header"))?;
        if stored & ENCRYPTED != 0 {
            return Err(unexpected("the description is encrypted"));
        }
        let clear;
        let body = if stored & COMPRESSED != 0 {
            clear = inflate(body, LARGEST_MANIFEST)?;
            &clear
        } else {
            body
        };
        if sha1(body) != sum {
            return Err(damaged("the description"));
        }

        let mut body = Reader(body);
        let mut manifest = Self::default();
        let mut meta = body.section()?;
        let _version = meta.u8()?;
        manifest.level = meta.u32()?;
        let _is_file_data = meta.u8()?;
        let _id = meta.u32()?;
        let _name = meta.text()?;
        manifest.version = meta.text()?;
        manifest.executable = meta.text()?;
        manifest.arguments = meta.text()?;

        let mut chunks = body.section()?;
        let _version = chunks.u8()?;
        let count = chunks.count(16 + 8 + 20 + 1 + 4 + 8)?;
        let guids = chunks.list(count, Reader::guid)?;
        let hashes = chunks.list(count, Reader::u64)?;
        let sums = chunks.list(count, Reader::array)?;
        let groups = chunks.list(count, Reader::u8)?;
        let _sizes = chunks.list(count, Reader::u32)?;
        let bytes = chunks.list(count, Reader::u64)?;
        for (at, guid) in guids.into_iter().enumerate() {
            let chunk = Chunk {
                guid,
                hash: hashes[at],
                group: groups[at],
                sha1: known(sums[at]),
                bytes: bytes[at],
            };
            manifest.chunks.insert(guid, chunk);
        }

        let mut files = body.section()?;
        let _version = files.u8()?;
        let count = files.count(4 + 4 + 20 + 1 + 4 + 4)?;
        let names = files.list(count, Reader::text)?;
        let _links = files.list(count, Reader::text)?;
        let sums = files.list(count, Reader::array)?;
        let _flags = files.list(count, Reader::u8)?;
        let _tags = files.list(count, |files| {
            let tags = files.count(4)?;
            files.list(tags, Reader::text)
        })?;
        let parts = files.list(count, |files| {
            let parts = files.count(4 + 16 + 4 + 4)?;
            files.list(parts, |files| {
                let mut part = files.section()?;
                Ok(Part {
                    chunk: part.guid()?,
                    from: part.u32()?,
                    size: part.u32()?,
                })
            })
        })?;
        manifest.files = (names.into_iter().zip(sums).zip(parts))
            .map(|((name, sum), parts)| File {
                name,
                sha1: known(sum),
                parts,
            })
            .collect();
        Ok(manifest)
    }

    fn text(bytes: &[u8]) -> Result<Self> {
        let text: Text = crate::service::decode(bytes)?;
        let number = |text: &str| number(text).ok_or_else(|| unexpected("a number"));
        let mut manifest = Self {
            level: number(&text.level)? as u32,
            version: text.version,
            executable: text.executable,
            arguments: text.arguments,
            ..Self::default()
        };
        for (name, hash) in &text.hashes {
            let guid = Guid::parse(name).ok_or_else(|| unexpected("the name of a chunk"))?;
            let of = |list: &HashMap<String, String>| match list.get(name) {
                Some(value) => number(value),
                None => Ok(0),
            };
            let chunk = Chunk {
                guid,
                hash: number(hash)?,
                group: of(&text.groups)? as u8,
                sha1: text.sums.get(name).and_then(|sum| from_hex(sum)),
                bytes: of(&text.sizes)?,
            };
            manifest.chunks.insert(guid, chunk);
        }
        for file in text.files {
            let parts: Result<Vec<Part>> = (file.parts.iter())
                .map(|part| {
                    Ok(Part {
                        chunk: Guid::parse(&part.guid)
                            .ok_or_else(|| unexpected("the name of a chunk"))?,
                        from: number(&part.from)? as u32,
                        size: number(&part.size)? as u32,
                    })
                })
                .collect();
            manifest.files.push(File {
                name: file.name,
                sha1: digits(&file.sum).and_then(|sum| known(sum.try_into().ok()?)),
                parts: parts?,
            });
        }
        Ok(manifest)
    }

    pub fn place(&self, chunk: &Chunk) -> String {
        let folder = match self.level {
            15.. => "ChunksV4",
            6..15 => "ChunksV3",
            3..6 => "ChunksV2",
            _ => "Chunks",
        };
        format!(
            "/{folder}/{:02}/{:016X}_{}.chunk",
            chunk.group, chunk.hash, chunk.guid
        )
    }
}

impl Chunk {
    pub fn open(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        let name = || damaged(&format!("chunk {}", self.guid));
        let mut header = Reader(bytes);
        let (magic, version) = (header.u32()?, header.u32()?);
        let (size, _packed) = (header.u32()? as usize, header.u32()?);
        let (guid, _hash, stored) = (header.guid()?, header.u64()?, header.u8()?);
        if magic != CHUNK || guid != self.guid {
            return Err(name());
        }
        if stored & ENCRYPTED != 0 {
            return Err(unexpected("a chunk is encrypted"));
        }
        let own = if version >= 2 {
            let (sum, kinds) = (header.array()?, header.u8()?);
            known(sum).filter(|_| kinds & 2 != 0)
        } else {
            None
        };
        let body = bytes.get(size..).ok_or_else(name)?;
        let clear = if stored & COMPRESSED != 0 {
            inflate(body, LARGEST_CHUNK)?
        } else {
            body.to_vec()
        };
        match self.sha1.or(own) {
            Some(sum) if sum != sha1(&clear) => Err(name()),
            _ => Ok(clear),
        }
    }
}

#[derive(Deserialize)]
struct Text {
    #[serde(rename = "ManifestFileVersion")]
    level: String,
    #[serde(rename = "BuildVersionString", default)]
    version: String,
    #[serde(rename = "LaunchExeString", default)]
    executable: String,
    #[serde(rename = "LaunchCommand", default)]
    arguments: String,
    #[serde(rename = "FileManifestList")]
    files: Vec<TextFile>,
    #[serde(rename = "ChunkHashList")]
    hashes: HashMap<String, String>,
    #[serde(rename = "ChunkShaList", default)]
    sums: HashMap<String, String>,
    #[serde(rename = "DataGroupList", default)]
    groups: HashMap<String, String>,
    #[serde(rename = "ChunkFilesizeList", default)]
    sizes: HashMap<String, String>,
}

#[derive(Deserialize)]
struct TextFile {
    #[serde(rename = "Filename")]
    name: String,
    #[serde(rename = "FileHash", default)]
    sum: String,
    #[serde(rename = "FileChunkParts", default)]
    parts: Vec<TextPart>,
}

#[derive(Deserialize)]
struct TextPart {
    #[serde(rename = "Guid")]
    guid: String,
    #[serde(rename = "Offset")]
    from: String,
    #[serde(rename = "Size")]
    size: String,
}

fn digits(text: &str) -> Option<Vec<u8>> {
    if text.len() % 3 != 0 || !text.is_ascii() {
        return None;
    }
    (0..text.len() / 3)
        .map(|at| text[at * 3..at * 3 + 3].parse().ok())
        .collect()
}

fn number(text: &str) -> Option<u64> {
    let bytes = digits(text)?;
    if bytes.iter().skip(8).any(|byte| *byte != 0) {
        return None;
    }
    let bytes = bytes.iter().take(8).rev();
    Some(bytes.fold(0, |all, byte| all << 8 | u64::from(*byte)))
}

fn from_hex(text: &str) -> Option<[u8; 20]> {
    if text.len() != 40 || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0; 20];
    for (at, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[at * 2..at * 2 + 2], 16).ok()?;
    }
    known(bytes)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
pub mod made {
    use super::*;
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write as _;

    fn deflate(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    fn text(text: &str) -> Vec<u8> {
        if text.is_empty() {
            return vec![0; 4];
        }
        if !text.is_ascii() {
            let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
            let length = -(units.len() as i32);
            let units = units.iter().flat_map(|unit| unit.to_le_bytes());
            return length.to_le_bytes().into_iter().chain(units).collect();
        }
        let length = (text.len() + 1) as u32;
        [&length.to_le_bytes(), text.as_bytes(), b"\0"].concat()
    }

    fn section(content: Vec<u8>) -> Vec<u8> {
        let size = (content.len() + 4) as u32;
        [&size.to_le_bytes()[..], &content].concat()
    }

    fn guid(guid: Guid) -> Vec<u8> {
        guid.0.iter().flat_map(|part| part.to_le_bytes()).collect()
    }

    pub fn chunk(name: u32, content: &[u8]) -> (Chunk, Vec<u8>) {
        let body = deflate(content);
        let size = 4 * 4 + 16 + 8 + 1 + 20 + 1 + 4;
        let id = Guid([name, 0, 0, 1]);
        let mut bytes = Vec::new();
        for number in [CHUNK, 3, size, body.len() as u32] {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend(guid(id));
        bytes.extend(u64::from(name).to_le_bytes());
        bytes.push(COMPRESSED);
        bytes.extend(sha1(content));
        bytes.push(3);
        bytes.extend((content.len() as u32).to_le_bytes());
        bytes.extend(body);
        let chunk = Chunk {
            guid: id,
            hash: name.into(),
            group: 7,
            sha1: Some(sha1(content)),
            bytes: bytes.len() as u64,
        };
        (chunk, bytes)
    }

    pub fn manifest(version: &str, chunks: &[Chunk], files: &[File]) -> Vec<u8> {
        let mut meta = vec![2];
        meta.extend(18u32.to_le_bytes());
        meta.push(0);
        meta.extend(0u32.to_le_bytes());
        for value in ["Otter", version, "Bin\\Otter.exe", "-windowed"] {
            meta.extend(text(value));
        }
        meta.extend(b"what a later version adds");

        let mut list = vec![0];
        list.extend((chunks.len() as u32).to_le_bytes());
        list.extend(chunks.iter().flat_map(|chunk| guid(chunk.guid)));
        list.extend(chunks.iter().flat_map(|chunk| chunk.hash.to_le_bytes()));
        list.extend(chunks.iter().flat_map(|chunk| chunk.sha1.unwrap()));
        list.extend(chunks.iter().map(|chunk| chunk.group));
        list.extend(chunks.iter().flat_map(|_| (1u32 << 20).to_le_bytes()));
        list.extend(chunks.iter().flat_map(|chunk| chunk.bytes.to_le_bytes()));

        let mut all = vec![0];
        all.extend((files.len() as u32).to_le_bytes());
        all.extend(files.iter().flat_map(|file| text(&file.name)));
        all.extend(files.iter().flat_map(|_| text("")));
        all.extend(files.iter().flat_map(|file| file.sha1.unwrap()));
        all.extend(files.iter().map(|_| 0));
        for (at, _) in files.iter().enumerate() {
            all.extend(((at == 0) as u32).to_le_bytes());
            all.extend(if at == 0 { text("optional") } else { vec![] });
        }
        for file in files {
            all.extend((file.parts.len() as u32).to_le_bytes());
            for part in &file.parts {
                let numbers = [part.from.to_le_bytes(), part.size.to_le_bytes()].concat();
                all.extend(section([guid(part.chunk), numbers].concat()));
            }
        }

        let body = [section(meta), section(list), section(all)].concat();
        let packed = deflate(&body);
        let mut bytes = Vec::new();
        for number in [MANIFEST, 41, body.len() as u32, packed.len() as u32] {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend(sha1(&body));
        bytes.push(COMPRESSED);
        bytes.extend(18u32.to_le_bytes());
        bytes.extend(packed);
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, chunk: Guid) -> File {
        File {
            name: name.into(),
            sha1: Some([4; 20]),
            parts: vec![Part {
                chunk,
                from: 1,
                size: 3,
            }],
        }
    }

    #[test]
    fn a_description_is_read() {
        let (chunk, bytes) = made::chunk(9, b"otters");
        let files = [
            file("Bin/Otter.exe", chunk.guid),
            file("été.txt", chunk.guid),
        ];
        let written = made::manifest("1.2", std::slice::from_ref(&chunk), &files);
        let read = Manifest::read(&written).unwrap();
        assert_eq!((&*read.version, &*read.arguments), ("1.2", "-windowed"));
        assert_eq!(read.executable, "Bin\\Otter.exe");
        assert_eq!(read.files, files);
        assert_eq!(read.chunks[&chunk.guid], chunk);
        assert_eq!(
            read.place(&chunk),
            "/ChunksV4/07/0000000000000009_00000009000000000000000000000001.chunk"
        );
        assert_eq!(chunk.open(&bytes).unwrap(), b"otters");
    }

    #[test]
    fn what_is_cut_or_changed_is_refused() {
        let (chunk, bytes) = made::chunk(9, b"otters");
        let written = made::manifest(
            "1.2",
            std::slice::from_ref(&chunk),
            &[file("a", chunk.guid)],
        );
        for end in 0..written.len() {
            assert!(Manifest::read(&written[..end]).is_err(), "{end}");
        }
        for end in 0..bytes.len() {
            assert!(chunk.open(&bytes[..end]).is_err(), "{end}");
        }
        let (other, _) = made::chunk(8, b"otters");
        assert_eq!(other.open(&bytes).unwrap_err().name(), "damaged-download");
        let changed = Chunk {
            sha1: Some([1; 20]),
            ..chunk.clone()
        };
        assert_eq!(changed.open(&bytes).unwrap_err().name(), "damaged-download");
        let without = made::manifest("1.2", &[], &[file("a", chunk.guid)]);
        assert_eq!(
            Manifest::read(&without).unwrap_err().name(),
            "store-changed"
        );
    }

    #[test]
    fn a_count_that_lies_takes_no_memory() {
        let mut reader = Reader(&[255, 255, 255, 255, 0, 0]);
        assert!(reader.count(16).is_err());
    }

    #[test]
    fn an_old_description_is_read_too() {
        let name = "0000000900000000000000000000000A";
        let text = format!(
            r#"{{"ManifestFileVersion":"013000000000","bIsFileData":false,"AppID":"000000000000",
            "AppNameString":"Otter","BuildVersionString":"3","LaunchExeString":"a.exe",
            "LaunchCommand":"","FileManifestList":[{{"Filename":"a.exe","FileHash":"{sum}",
            "FileChunkParts":[{{"Guid":"{name}","Offset":"001000000000","Size":"000001000000"}}]}}],
            "ChunkHashList":{{"{name}":"255000000000000000000001"}},"ChunkShaList":{{"{name}":"{hex}"}},
            "DataGroupList":{{"{name}":"012"}},"ChunkFilesizeList":{{"{name}":"000000001000000000000000"}}}}"#,
            sum = "007".repeat(20),
            hex = "0b".repeat(20),
        );
        let read = Manifest::read(text.as_bytes()).unwrap();
        assert_eq!(read.files[0].sha1, Some([7; 20]));
        assert_eq!(
            (read.files[0].parts[0].from, read.files[0].parts[0].size),
            (1, 256)
        );
        let chunk = read.chunks.values().next().unwrap();
        assert_eq!((chunk.bytes, chunk.sha1), (65536, Some([11; 20])));
        assert_eq!(
            read.place(chunk),
            "/ChunksV3/12/01000000000000FF_0000000900000000000000000000000A.chunk"
        );
        assert!(Manifest::read(b"<html>").is_err());
    }
}

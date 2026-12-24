// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::messages as m;
use crate::{Error, Result};
use aes::cipher::block_padding::Pkcs7;
use aes::cipher::{BlockDecrypt, BlockDecryptMut, KeyInit, KeyIvInit};
use aes::Aes256;
use prost::Message;
use std::io::{Cursor, Read};

const PAYLOAD: u32 = 0x71F6_17D0;
const DETAILS: u32 = 0x1F48_12BE;
const END: u32 = 0x32C4_15AB;
const IS_FOLDER: u32 = 64;
const LARGEST_CHUNK: usize = 64 << 20;
const LARGEST_MANIFEST: u64 = 1 << 30;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key(pub [u8; 32]);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Key")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub id: [u8; 20],
    pub at: u64,
    pub size: u32,
    pub packed_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub size: u64,
    pub is_folder: bool,
    pub sha1: Option<[u8; 20]>,
    pub chunks: Vec<Chunk>,
}

fn unexpected(what: impl std::fmt::Display) -> Error {
    Error::Unexpected(format!("manifest: {what}"))
}

pub fn decrypt(bytes: &[u8], key: &Key) -> Option<Vec<u8>> {
    let (start, rest) = bytes.split_first_chunk::<16>()?;
    let mut start = (*start).into();
    Aes256::new(&key.0.into()).decrypt_block(&mut start);
    cbc::Decryptor::<Aes256>::new(&key.0.into(), &start)
        .decrypt_padded_vec_mut::<Pkcs7>(rest)
        .ok()
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut value, mut bits) = (0u32, 0);
    for letter in text
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
    {
        let part = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        value = value << 6 | u32::from(part);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((value >> bits) as u8);
        }
    }
    Some(bytes)
}

pub fn read(packed: &[u8], key: &Key) -> Result<Vec<File>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(packed)).map_err(unexpected)?;
    let mut bytes = Vec::new();
    let content = archive.by_index(0).map_err(unexpected)?;
    (content.take(LARGEST_MANIFEST).read_to_end(&mut bytes)).map_err(unexpected)?;

    let mut rest = &bytes[..];
    let mut files = None;
    let mut details = m::ManifestDetails::default();
    while let Some((kind, after)) = rest.split_first_chunk::<4>() {
        let kind = u32::from_le_bytes(*kind);
        if kind == END {
            break;
        }
        let (length, after) = after
            .split_first_chunk::<4>()
            .ok_or_else(|| unexpected("cut"))?;
        let length = u32::from_le_bytes(*length) as usize;
        let (part, after) = after
            .split_at_checked(length)
            .ok_or_else(|| unexpected("cut"))?;
        match kind {
            PAYLOAD => files = Some(m::Manifest::decode(part)?.files),
            DETAILS => details = m::ManifestDetails::decode(part)?,
            _ => {}
        }
        rest = after;
    }
    let is_hidden = details.has_encrypted_names == Some(true);
    let files = files.ok_or_else(|| unexpected("no files"))?;
    files
        .into_iter()
        .map(|file| read_file(file, is_hidden.then_some(key)))
        .collect()
}

fn read_file(file: m::ManifestFile, key: Option<&Key>) -> Result<File> {
    let mut name = file.name.unwrap_or_default();
    if let Some(key) = key {
        let clear = base64(&name).and_then(|bytes| decrypt(&bytes, key));
        let clear = clear.and_then(|bytes| String::from_utf8(bytes).ok());
        name = clear.ok_or_else(|| unexpected("a name cannot be read"))?;
        name.truncate(name.trim_end_matches('\0').len());
    }
    let hash = |bytes: Option<Vec<u8>>| -> Option<[u8; 20]> { bytes?.try_into().ok() };
    let chunks = file.chunks.into_iter().map(|chunk| {
        Ok(Chunk {
            id: hash(chunk.sha1).ok_or_else(|| unexpected("a piece has no name"))?,
            at: chunk.at.unwrap_or(0),
            size: chunk.size.unwrap_or(0),
            packed_size: chunk.packed_size.unwrap_or(0),
        })
    });
    Ok(File {
        name,
        size: file.size.unwrap_or(0),
        is_folder: file.flags.unwrap_or(0) & IS_FOLDER != 0,
        sha1: hash(file.sha1),
        chunks: chunks.collect::<Result<_>>()?,
    })
}

pub fn unlzma(packed: &[u8], size: usize) -> std::result::Result<Vec<u8>, String> {
    let settings = packed.get(7..12).ok_or("cut")?;
    let content = packed
        .get(12..packed.len().saturating_sub(10))
        .ok_or("cut")?;
    let memory = u32::from_le_bytes(settings[1..5].try_into().expect("four bytes"));
    let reader = lzma_rust2::LzmaReader::new_with_props(
        content,
        size as u64,
        settings[0],
        memory.min(LARGEST_CHUNK as u32),
        None,
    )
    .map_err(|error| error.to_string())?;
    let mut clear = Vec::with_capacity(size);
    let read = reader.take(size as u64 + 1).read_to_end(&mut clear);
    read.map_err(|error| error.to_string())?;
    Ok(clear)
}

pub fn open_chunk(bytes: &[u8], key: &Key, size: u32) -> std::result::Result<Vec<u8>, String> {
    let size = size as usize;
    if size > LARGEST_CHUNK {
        return Err("too large".into());
    }
    let packed = decrypt(bytes, key).ok_or("cannot be decrypted")?;
    let mut clear = Vec::with_capacity(size);
    let mut fill = |reader: &mut dyn Read| {
        let read = reader.take(size as u64 + 1).read_to_end(&mut clear);
        read.map_err(|error| error.to_string())
    };
    match packed.get(..4).unwrap_or_default() {
        b"VSZa" => {
            let content = packed
                .get(8..packed.len().saturating_sub(15))
                .ok_or("cut")?;
            let mut reader = ruzstd::decoding::StreamingDecoder::new(content)
                .map_err(|error| error.to_string())?;
            fill(&mut reader)?;
        }
        [b'V', b'Z', b'a', _] => {
            fill(&mut &*unlzma(&packed, size)?)?;
        }
        b"PK\x03\x04" => {
            let mut archive =
                zip::ZipArchive::new(Cursor::new(&packed)).map_err(|error| error.to_string())?;
            let mut content = archive.by_index(0).map_err(|error| error.to_string())?;
            fill(&mut content)?;
        }
        _ => {
            fill(&mut &*packed)?;
        }
    }
    if clear.len() != size {
        return Err(format!("{} bytes instead of {size}", clear.len()));
    }
    Ok(clear)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use aes::cipher::{BlockEncrypt, BlockEncryptMut};
    use std::io::Write;

    pub const KEY: Key = Key([7; 32]);

    pub fn encrypt(bytes: &[u8]) -> Vec<u8> {
        let start = [3u8; 16];
        let mut first = start.into();
        Aes256::new(&KEY.0.into()).encrypt_block(&mut first);
        let mut all = first.to_vec();
        let encryptor = cbc::Encryptor::<Aes256>::new(&KEY.0.into(), &start.into());
        all.extend(encryptor.encrypt_padded_vec_mut::<Pkcs7>(bytes));
        all
    }

    pub fn lzma(bytes: &[u8]) -> Vec<u8> {
        let mut packed = Vec::new();
        let options = lzma_rust2::LzmaOptions::with_preset(6);
        let mut writer =
            lzma_rust2::LzmaWriter::new_no_header(&mut packed, &options, false).unwrap();
        writer.write_all(bytes).unwrap();
        writer.finish().unwrap();
        let settings = [
            &[options.get_props()][..],
            &options.dict_size.to_le_bytes()[..],
        ]
        .concat();
        let size = (bytes.len() as u32).to_le_bytes();
        [
            b"VZa\0\0\0\0",
            &settings[..],
            &packed,
            &[0; 4],
            &size,
            b"zv",
        ]
        .concat()
    }

    pub fn zipped(bytes: &[u8]) -> Vec<u8> {
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        archive.start_file("z", options).unwrap();
        archive.write_all(bytes).unwrap();
        archive.finish().unwrap().into_inner()
    }

    pub fn manifest(files: Vec<m::ManifestFile>, has_encrypted_names: bool) -> Vec<u8> {
        let mut bytes = Vec::new();
        let details = m::ManifestDetails {
            has_encrypted_names: Some(has_encrypted_names),
            ..Default::default()
        };
        let parts = [
            (PAYLOAD, m::Manifest { files }.encode_to_vec()),
            (DETAILS, details.encode_to_vec()),
            (0x1B81_B817, vec![1, 2, 3]),
        ];
        for (kind, part) in parts {
            bytes.extend(kind.to_le_bytes());
            bytes.extend((part.len() as u32).to_le_bytes());
            bytes.extend(part);
        }
        bytes.extend(END.to_le_bytes());
        zipped(&bytes)
    }

    #[test]
    fn hidden_names_are_read_with_the_key() {
        let hidden = encrypt(b"Data\\a.pak\0");
        let mut name = crate::account::base64(&hidden);
        name.insert(20, '\n');
        let file = m::ManifestFile {
            name: Some(name),
            size: Some(5),
            ..Default::default()
        };
        let files = read(&manifest(vec![file.clone()], true), &KEY).unwrap();
        assert_eq!((&*files[0].name, files[0].size), ("Data\\a.pak", 5));
        let wrong = Key([8; 32]);
        assert!(read(&manifest(vec![file], true), &wrong).is_err());
        assert!(read(b"PK", &KEY).is_err());
    }

    #[test]
    fn every_form_of_a_piece_is_opened() {
        let clear = b"otter otter otter otter otter otter".repeat(20);
        let size = clear.len() as u32;
        let zstd = ruzstd::encoding::compress_to_vec(
            &clear[..],
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        let zstd = [b"VSZa\0\0\0\0", &zstd[..], &[0; 12], b"zsv"].concat();
        for packed in [lzma(&clear), zstd, zipped(&clear), clear.clone()] {
            let opened = open_chunk(&encrypt(&packed), &KEY, size);
            assert_eq!(opened.as_deref(), Ok(&clear[..]), "{:?}", &packed[..4]);
            assert!(open_chunk(&encrypt(&packed), &KEY, size - 1).is_err());
            let longer = open_chunk(&encrypt(&packed), &KEY, size + 1);
            assert_ne!(longer.as_deref(), Ok(&clear[..]));
        }
        assert!(open_chunk(&[1; 40], &KEY, 5).is_err());
        assert!(open_chunk(&[], &KEY, 5).is_err());
    }
}

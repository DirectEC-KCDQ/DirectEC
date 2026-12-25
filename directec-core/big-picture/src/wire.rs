// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::proto::Header;
use data_encoding::BASE64;
use prost::Message;
use serde_json::{json, Value};

const IS_PROTOBUF: u32 = 1 << 31;

#[derive(Debug, Clone, PartialEq)]
pub struct Letter {
    pub kind: u32,
    pub header: Header,
    pub body: Vec<u8>,
}

impl Letter {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let kind = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?);
        let length = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
        let end = 8usize.checked_add(length)?;
        (kind & IS_PROTOBUF != 0).then_some(())?;
        Some(Self {
            kind: kind & !IS_PROTOBUF,
            header: Header::decode(bytes.get(8..end)?).ok()?,
            body: bytes[end..].to_vec(),
        })
    }

    pub fn write(&self) -> Vec<u8> {
        let header = self.header.encode_to_vec();
        let mut bytes = (self.kind | IS_PROTOBUF).to_le_bytes().to_vec();
        bytes.extend((header.len() as u32).to_le_bytes());
        bytes.extend(header);
        bytes.extend(&self.body);
        bytes
    }
}

pub fn bytes(content: &[u8]) -> Value {
    json!({ "$b": BASE64.encode(content) })
}

pub fn read_bytes(value: &Value) -> Option<Vec<u8>> {
    let text = match value {
        Value::String(text) => text,
        value => value.get("$b")?.as_str()?,
    };
    BASE64.decode(text.as_bytes()).ok()
}

pub fn fields(mut message: &[u8]) -> Option<Vec<(u32, &[u8])>> {
    let mut fields = Vec::new();
    while !message.is_empty() {
        let mut rest = message;
        let tag = number(&mut rest)?;
        match tag & 7 {
            0 => drop(number(&mut rest)?),
            1 => rest = rest.get(8..)?,
            2 => {
                let length = usize::try_from(number(&mut rest)?).ok()?;
                rest = rest.get(length..)?;
            }
            5 => rest = rest.get(4..)?,
            _ => return None,
        }
        fields.push(((tag >> 3) as u32, &message[..message.len() - rest.len()]));
        message = rest;
    }
    Some(fields)
}

fn number(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let (first, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(first & 0x7F) << shift;
        if first & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

pub fn field(number: u32, value: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    for mut value in [u64::from(number) << 3, value] {
        while value >= 0x80 {
            bytes.push(value as u8 | 0x80);
            value >>= 7;
        }
        bytes.push(value as u8);
    }
    bytes
}

pub fn text_field(number: u32, value: &str) -> Vec<u8> {
    let mut bytes = field(number, value.len() as u64);
    bytes[0] |= 2;
    bytes.extend(value.as_bytes());
    bytes
}

pub fn float_field(number: u32, value: f32) -> Vec<u8> {
    let mut bytes = field(number, 0);
    bytes[0] |= 5;
    bytes.pop();
    bytes.extend(value.to_le_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_is_read_as_it_was_written() {
        let letter = Letter {
            kind: 151,
            header: Header {
                method: Some("Player.GetOwnedGames#1".into()),
                job: Some(7),
                ..Default::default()
            },
            body: b"otter".to_vec(),
        };
        assert_eq!(Letter::read(&letter.write()), Some(letter));
    }

    #[test]
    fn a_damaged_letter_is_refused() {
        let good = Letter {
            kind: 1,
            header: Header::default(),
            body: Vec::new(),
        };
        let mut bytes = good.write();
        bytes[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(Letter::read(&bytes), None);
        assert_eq!(Letter::read(b"otter"), None);
        assert_eq!(Letter::read(&[1, 0, 0, 0, 0, 0, 0, 0]), None);
    }

    #[test]
    fn fields_are_cut_without_knowing_them() {
        let mut message = field(28_001, 1);
        message.extend([0x12, 3, b'a', b'b', b'c']);
        message.extend([0x1D, 1, 2, 3, 4]);
        message.extend(field(4, 300));
        let cut = fields(&message).expect("well formed");
        let numbers: Vec<u32> = cut.iter().map(|(number, _)| *number).collect();
        assert_eq!(numbers, [28_001, 2, 3, 4]);
        assert_eq!(cut[1].1, [0x12, 3, b'a', b'b', b'c']);
        let whole: Vec<u8> = cut.iter().flat_map(|(_, bytes)| *bytes).copied().collect();
        assert_eq!(whole, message);
        assert_eq!(fields(&message[..message.len() - 1]), None);
        assert_eq!(fields(&[0x12, 200, 1, 0]), None);
    }

    #[test]
    fn bytes_travel_in_text() {
        assert_eq!(read_bytes(&bytes(&[0, 255])), Some(vec![0, 255]));
        assert_eq!(read_bytes(&json!("AP8=")), Some(vec![0, 255]));
        assert_eq!(read_bytes(&json!("not base64")), None);
        assert_eq!(read_bytes(&json!(12)), None);
    }
}

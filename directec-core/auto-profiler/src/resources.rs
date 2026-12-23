// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What an executable says about itself: its name and its icon.
//!
//! The input is untrusted: every offset is checked, and every size is bounded.

use crate::pe::{u16_at, u32_at, Headers};
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

const ICON: u32 = 3;
const ICON_GROUP: u32 = 14;
const VERSION: u32 = 16;
const LARGEST_RESOURCE: usize = 4 << 20;
const LARGEST_SIDE: usize = 1024;

/// The name of the product, as written by its publisher.
pub fn product_name(executable: &Path) -> Option<String> {
    let mut resources = Resources::open(File::open(executable).ok()?)?;
    let version = resources.find(VERSION, None)?;
    ["ProductName", "FileDescription"]
        .iter()
        .filter_map(|key| version_text(&version, key))
        .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "))
        .find(|name| is_telling(name))
}

/// The largest icon, as a PNG file.
pub fn icon(executable: &Path) -> Option<Vec<u8>> {
    let mut resources = Resources::open(File::open(executable).ok()?)?;
    let group = resources.find(ICON_GROUP, None)?;
    let image = largest_icon(&group)?;
    let image = resources.find(ICON, Some(image))?;
    if image.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(image);
    }
    let picture = Picture::from_bitmap(&image)?;
    Some(picture.to_png())
}

/// Engines and installers put their own name.
fn is_telling(name: &str) -> bool {
    const GENERIC: [&str; 12] = [
        "unreal",
        "ue4",
        "ue5",
        "unity",
        "bootstrap",
        "launcher",
        "microsoft",
        "setup",
        "install",
        "todo",
        "application",
        "electron",
    ];
    let lower = name.to_lowercase();
    name.chars().filter(|c| c.is_alphabetic()).count() >= 2
        && name.chars().count() <= 80
        && !name.contains(char::is_control)
        && !lower.ends_with(".exe")
        && !GENERIC.iter().any(|word| lower.contains(word))
}

struct Resources<F> {
    headers: Headers<F>,
    /// Address of the tree.
    root: u32,
}

impl<F: Read + Seek> Resources<F> {
    fn open(file: F) -> Option<Self> {
        let headers = Headers::parse(file).ok()?;
        let root = headers.directory(2);
        (root != 0).then_some(Self { headers, root })
    }

    fn read(&mut self, address: u32, length: usize) -> Option<Vec<u8>> {
        let offset = self.headers.reader.file_offset(address)?;
        self.headers.reader.read_at(offset, length).ok()
    }

    /// Entries of a level of the tree: identifier, then place of what follows.
    fn level(&mut self, at: u32) -> Option<Vec<(u32, u32)>> {
        const MOST_ENTRIES: usize = 4096;
        let at = self.root.checked_add(at)?;
        let head = self.read(at, 16)?;
        let count = usize::from(u16_at(&head, 12)?) + usize::from(u16_at(&head, 14)?);
        let table = self.read(at.checked_add(16)?, count.min(MOST_ENTRIES) * 8)?;
        let entries = table.chunks_exact(8);
        entries
            .map(|entry| Some((u32_at(entry, 0)?, u32_at(entry, 4)?)))
            .collect()
    }

    /// The first resource of a kind, whatever its language.
    fn find(&mut self, kind: u32, id: Option<u32>) -> Option<Vec<u8>> {
        const BRANCH: u32 = 1 << 31;
        let follow = |entries: Vec<(u32, u32)>, id: Option<u32>| {
            let entry = entries
                .into_iter()
                .find(|(known, _)| id.is_none_or(|id| id == *known));
            entry.map(|(_, at)| at)
        };
        let names = follow(self.level(0)?, Some(kind))?;
        let languages = follow(self.level(names ^ BRANCH)?, id)?;
        let leaf = follow(self.level(languages ^ BRANCH)?, None)?;
        let leaf = self.read(self.root.checked_add(leaf)?, 8)?;
        let length = u32_at(&leaf, 4)? as usize;
        if length > LARGEST_RESOURCE {
            return None;
        }
        self.read(u32_at(&leaf, 0)?, length)
    }
}

/// Identifier of the best image of a group.
fn largest_icon(group: &[u8]) -> Option<u32> {
    let count = usize::from(u16_at(group, 4)?);
    let images = group.get(6..)?.chunks_exact(14).take(count);
    let best = images.max_by_key(|image| {
        // 0 stands for 256.
        let side = u16::from(image[0].wrapping_sub(1)) + 1;
        (side, u16_at(image, 6))
    })?;
    u16_at(best, 12).map(u32::from)
}

/// A value of the block `StringFileInfo` of a version.
fn version_text(version: &[u8], key: &str) -> Option<String> {
    let root = Block::read(version)?;
    root.children()
        .filter(|block| block.key == "StringFileInfo")
        .flat_map(|info| info.children().collect::<Vec<_>>())
        .flat_map(|table| table.children().collect::<Vec<_>>())
        .find(|text| text.key == key)
        .map(|text| utf16(text.value))
}

/// Length, length of the value, kind, key, value, then other blocks.
struct Block<'a> {
    key: String,
    value: &'a [u8],
    rest: &'a [u8],
    length: usize,
}

fn aligned(at: usize) -> usize {
    (at + 3) & !3
}

/// Up to the first zero.
fn utf16(bytes: &[u8]) -> String {
    let units = bytes
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]));
    let text: Vec<u16> = units.take_while(|&unit| unit != 0).collect();
    String::from_utf16_lossy(&text)
}

impl<'a> Block<'a> {
    fn read(bytes: &'a [u8]) -> Option<Self> {
        let length = usize::from(u16_at(bytes, 0)?);
        let is_text = u16_at(bytes, 4)? == 1;
        let value_length = usize::from(u16_at(bytes, 2)?) * if is_text { 2 } else { 1 };
        let block = bytes.get(..length)?;
        let key = utf16(block.get(6..)?);
        let start = aligned(6 + 2 * (key.encode_utf16().count() + 1)).min(length);
        // Some tools count the length of a text in bytes: it ends with a zero anyway.
        let end = (start + value_length).min(length);
        Some(Self {
            key,
            value: &block[start..end],
            rest: block.get(aligned(end)..).unwrap_or_default(),
            length,
        })
    }

    fn children(&self) -> impl Iterator<Item = Block<'a>> {
        let mut rest = self.rest;
        std::iter::from_fn(move || {
            let block = Block::read(rest).filter(|block| block.length >= 6)?;
            rest = rest.get(aligned(block.length)..).unwrap_or_default();
            Some(block)
        })
    }
}

/// Red, green, blue and opacity.
struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Picture {
    /// Icons hold a bitmap without its file header: colours from bottom to top,
    /// then one bit per pixel for what is transparent.
    fn from_bitmap(bytes: &[u8]) -> Option<Self> {
        let header = u32_at(bytes, 0)? as usize;
        let width = u32_at(bytes, 4)? as usize;
        let height = u32_at(bytes, 8)? as usize / 2;
        let depth = usize::from(u16_at(bytes, 14)?);
        let is_plain = u32_at(bytes, 16)? == 0;
        let sides = 1..=LARGEST_SIDE;
        if header < 40 || !is_plain || !sides.contains(&width) || !sides.contains(&height) {
            return None;
        }
        let palette_length = match (depth, u32_at(bytes, 32)? as usize) {
            (1 | 4 | 8, 0) => 1 << depth,
            (1 | 4 | 8, used) => used.min(1 << depth),
            (24 | 32, _) => 0,
            _ => return None,
        };
        let palette = bytes.get(header..)?.get(..palette_length * 4)?;
        let row = (width * depth).div_ceil(32) * 4;
        let mask_row = width.div_ceil(32) * 4;
        let colours = &bytes[header + palette.len()..];
        // The mask is sometimes missing, when the opacity is in the colours.
        let mask = colours.get(row * height..).unwrap_or_default();
        let colours = colours.get(..row * height)?;

        let mut pixels = Vec::with_capacity(width * height * 4);
        for y in (0..height).rev() {
            let line = &colours[y * row..][..row];
            for x in 0..width {
                let [blue, green, red, opacity] = match depth {
                    32 => line[x * 4..][..4].try_into().ok()?,
                    24 => [line[x * 3], line[x * 3 + 1], line[x * 3 + 2], 255],
                    _ => {
                        let shift = 8 - depth - (x * depth) % 8;
                        let index = usize::from(line[x * depth / 8] >> shift) & ((1 << depth) - 1);
                        let colour = palette.get(index * 4..index * 4 + 3).unwrap_or(&[0; 3]);
                        [colour[0], colour[1], colour[2], 255]
                    }
                };
                pixels.extend_from_slice(&[red, green, blue, opacity]);
            }
        }
        // Old icons of 32 bits leave the opacity at zero, and use the mask.
        let has_opacity = depth == 32 && pixels.chunks_exact(4).any(|pixel| pixel[3] != 0);
        if !has_opacity {
            for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
                let (x, y) = (i % width, height - 1 - i / width);
                let byte = mask.get(y * mask_row + x / 8).unwrap_or(&0);
                pixel[3] = if byte >> (7 - x % 8) & 1 == 1 { 0 } else { 255 };
            }
        }
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    /// Without compression: icons are small, and soon replaced by a cover.
    fn to_png(&self) -> Vec<u8> {
        const LARGEST_BLOCK: usize = 0xFFFF;
        let mut lines = Vec::with_capacity(self.pixels.len() + self.height);
        for line in self.pixels.chunks_exact(self.width * 4) {
            lines.push(0);
            lines.extend_from_slice(line);
        }
        let mut data = vec![0x78, 0x01];
        let blocks = lines.chunks(LARGEST_BLOCK);
        let last = blocks.len().saturating_sub(1);
        for (i, block) in blocks.enumerate() {
            let length = block.len() as u16;
            data.push(u8::from(i == last));
            data.extend_from_slice(&length.to_le_bytes());
            data.extend_from_slice(&(!length).to_le_bytes());
            data.extend_from_slice(block);
        }
        data.extend_from_slice(&adler32(&lines).to_be_bytes());

        let mut head = Vec::new();
        head.extend_from_slice(&(self.width as u32).to_be_bytes());
        head.extend_from_slice(&(self.height as u32).to_be_bytes());
        // 8 bits per channel, colours with opacity.
        head.extend_from_slice(&[8, 6, 0, 0, 0]);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        for (name, content) in [(b"IHDR", &head), (b"IDAT", &data), (b"IEND", &Vec::new())] {
            png.extend_from_slice(&(content.len() as u32).to_be_bytes());
            let start = png.len();
            png.extend_from_slice(name);
            png.extend_from_slice(content);
            let sum = crc32(&png[start..]);
            png.extend_from_slice(&sum.to_be_bytes());
        }
        png
    }
}

fn adler32(bytes: &[u8]) -> u32 {
    let (a, b) = bytes.iter().fold((1u32, 0u32), |(a, b), &byte| {
        let a = (a + u32::from(byte)) % 65_521;
        (a, (b + a) % 65_521)
    });
    b << 16 | a
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |sum, &byte| {
        (0..8).fold(sum ^ u32::from(byte), |sum, _| {
            sum >> 1 ^ (0xEDB8_8320 & (sum & 1).wrapping_neg())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_match_their_references() {
        // The values given by the specifications of zlib and of PNG.
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }

    #[test]
    fn names_of_engines_are_not_names_of_games() {
        for name in [
            "Devil May Cry 4 Special Edition",
            "Hollow Knight",
            "原神",
            "Half-Life 2",
        ] {
            assert!(is_telling(name), "{name}");
        }
        for name in [
            "",
            "4",
            "BootstrapPackagedGame",
            "Unity 2019.4",
            "game.exe",
            "UnrealEngine",
            "a\u{1}b",
        ] {
            assert!(!is_telling(name), "{name}");
        }
    }

    fn bitmap(width: u32, height: u32, depth: u16, rest: &[&[u8]]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for field in [
            40,
            width,
            height.wrapping_mul(2),
            1 | u32::from(depth) << 16,
            0,
            0,
            0,
            0,
            0,
            0,
        ] {
            bytes.extend_from_slice(&field.to_le_bytes());
        }
        rest.iter().for_each(|part| bytes.extend_from_slice(part));
        bytes
    }

    #[test]
    fn bitmaps_are_read_from_bottom_to_top() {
        // Two pixels per row; the mask hides the second one of the bottom row.
        let row = |a: [u8; 3], b: [u8; 3]| [a[0], a[1], a[2], b[0], b[1], b[2], 0, 0];
        let bottom = row([1, 2, 3], [4, 5, 6]);
        let top = row([7, 8, 9], [10, 11, 12]);
        let mask = [0b0100_0000, 0, 0, 0, 0, 0, 0, 0];
        let picture = Picture::from_bitmap(&bitmap(2, 2, 24, &[&bottom, &top, &mask])).unwrap();
        assert_eq!(
            picture.pixels,
            [9, 8, 7, 255, 12, 11, 10, 255, 3, 2, 1, 255, 6, 5, 4, 0]
        );

        // A palette of 16 colours, and a missing mask.
        let mut palette = [0u8; 64];
        palette[4 * 15..4 * 15 + 3].copy_from_slice(&[30, 20, 10]);
        let picture =
            Picture::from_bitmap(&bitmap(2, 1, 4, &[&palette, &[0x0F, 0, 0, 0]])).unwrap();
        assert_eq!(picture.pixels, [0, 0, 0, 255, 10, 20, 30, 255]);

        // Opacity comes with the colours, unless it is zero everywhere.
        let see_through = bitmap(1, 1, 32, &[&[3, 2, 1, 128], &[0xFF; 4]]);
        assert_eq!(
            Picture::from_bitmap(&see_through).unwrap().pixels,
            [1, 2, 3, 128]
        );
        let old = bitmap(1, 1, 32, &[&[3, 2, 1, 0], &[0; 4]]);
        assert_eq!(Picture::from_bitmap(&old).unwrap().pixels, [1, 2, 3, 255]);
    }

    #[test]
    fn damaged_bitmaps_are_refused() {
        let whole = bitmap(16, 16, 8, &[&[0; 1024], &[0; 256], &[0; 64]]);
        assert!(Picture::from_bitmap(&whole).is_some());
        for length in 0..1024 + 40 + 256 {
            assert!(Picture::from_bitmap(&whole[..length]).is_none(), "{length}");
        }
        assert!(Picture::from_bitmap(&bitmap(0, 1, 32, &[&[0; 64]])).is_none());
        assert!(Picture::from_bitmap(&bitmap(u32::MAX, u32::MAX, 32, &[])).is_none());
        assert!(Picture::from_bitmap(&bitmap(1, 1, 16, &[&[0; 64]])).is_none());
    }

    #[test]
    fn the_best_image_of_a_group_is_chosen() {
        let mut group = vec![0, 0, 1, 0, 4, 0];
        for (side, depth, id) in [(32, 32, 1), (0, 8, 2), (0, 32, 3), (255, 32, 4)] {
            group.extend_from_slice(&[side, side, 0, 0, 1, 0, depth, 0, 0, 0, 0, 0, id, 0]);
        }
        assert_eq!(largest_icon(&group), Some(3));
        assert_eq!(largest_icon(&group[..7]), None);
    }
}

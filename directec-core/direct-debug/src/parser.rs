// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Line format recognition. Works on borrowed text, without allocation.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Trace,
    Info,
    Fixme,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Wine,
    Dxvk,
    Vkd3d,
    Directec,
    /// Printed by the program itself.
    Program,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line<'a> {
    pub level: Level,
    pub source: Source,
    pub thread: Option<u32>,
    pub channel: &'a str,
    pub text: &'a str,
}

fn level(word: &str) -> Option<Level> {
    Some(match word {
        "err" => Level::Error,
        "warn" => Level::Warning,
        "fixme" => Level::Fixme,
        "info" => Level::Info,
        "trace" | "debug" => Level::Trace,
        _ => return None,
    })
}

fn is_hex_id(field: &str) -> bool {
    (4..=8).contains(&field.len()) && field.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_timestamp(field: &str) -> bool {
    field.contains('.') && field.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

pub fn parse_line(line: &str) -> Line<'_> {
    if let Some(text) = line.strip_prefix("[DirectEC] ") {
        let level = if text.starts_with("error") {
            Level::Error
        } else {
            Level::Info
        };
        return Line {
            level,
            source: Source::Directec,
            thread: None,
            channel: "",
            text,
        };
    }
    if let Some(text) = line.strip_prefix("wine: ") {
        return Line {
            level: Level::Error,
            source: Source::Wine,
            thread: None,
            channel: "",
            text,
        };
    }
    wine_format(line)
        .or_else(|| dxvk_format(line))
        .unwrap_or(Line {
            level: Level::Info,
            source: Source::Program,
            thread: None,
            channel: "",
            text: line.trim(),
        })
}

/// `[seconds:][pid:]tid:class:channel:function message`
fn wine_format(line: &str) -> Option<Line<'_>> {
    let mut rest = line;
    let mut thread = None;
    for _ in 0..4 {
        let (field, after) = rest.split_once(':')?;
        if let Some(level) = level(field) {
            thread?;
            let (channel, text) = after.split_once(':')?;
            let source = if channel.starts_with("vkd3d") {
                Source::Vkd3d
            } else {
                Source::Wine
            };
            return Some(Line {
                level,
                source,
                thread,
                channel,
                text: text.trim(),
            });
        }
        if is_hex_id(field) {
            // The last identifier before the class is the thread.
            thread = u32::from_str_radix(field, 16).ok();
        } else if !is_timestamp(field) {
            return None;
        }
        rest = after;
    }
    None
}

/// `err:   message`, padded to a fixed column by DXVK's logger.
fn dxvk_format(line: &str) -> Option<Line<'_>> {
    let (word, text) = line.split_once(':')?;
    let level = level(word)?;
    text.starts_with(' ').then(|| Line {
        level,
        source: Source::Dxvk,
        thread: None,
        channel: "",
        text: text.trim(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wine_lines_with_every_prefix_combination() {
        for prefix in [
            "0024:",
            "0020:0024:",
            "1234.567:0024:",
            "1234.567:0020:0024:",
        ] {
            let line = format!("{prefix}err:module:import_dll Library x.dll not found");
            let parsed = parse_line(&line);
            assert_eq!(parsed.level, Level::Error, "{prefix}");
            assert_eq!(parsed.thread, Some(0x24));
            assert_eq!(parsed.channel, "module");
            assert_eq!(parsed.text, "import_dll Library x.dll not found");
        }
    }

    #[test]
    fn dxvk_and_vkd3d_lines() {
        let dxvk = parse_line("info:  DXVK: v3.2.1");
        assert_eq!((dxvk.source, dxvk.level), (Source::Dxvk, Level::Info));
        assert_eq!(dxvk.text, "DXVK: v3.2.1");
        let vkd3d = parse_line("0100:err:vkd3d-proton:d3d12_device_caps: missing feature");
        assert_eq!(vkd3d.source, Source::Vkd3d);
    }

    #[test]
    fn program_output_is_left_untouched() {
        for text in [
            "Loading: 50%",
            "err",
            "a:b:c",
            "12:30:15 started",
            "",
            "::::",
        ] {
            assert_eq!(parse_line(text).source, Source::Program, "{text}");
        }
    }
}

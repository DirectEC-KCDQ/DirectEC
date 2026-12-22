// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Editing of Wine registry files (`WINE REGISTRY Version 2`).
//!
//! Wine only reads these files when its server starts, so they are edited
//! between sessions. Everything that is not touched is preserved byte for byte.

use std::io;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    String(String),
    Dword(u32),
}

impl Value {
    fn encode(&self) -> String {
        match self {
            Self::String(s) => format!("\"{}\"", escape(s)),
            Self::Dword(n) => format!("dword:{n:08x}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RegistryFile {
    lines: Vec<String>,
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// `"name"=...` or `@=...`, compared without case like Windows does.
fn is_value_named(line: &str, name: &str) -> bool {
    if name.is_empty() {
        return line.starts_with("@=");
    }
    let quoted = format!("\"{}\"=", escape(name));
    line.get(..quoted.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(&quoted))
}

impl RegistryFile {
    pub fn parse(text: &str) -> Self {
        Self {
            lines: text.lines().map(str::to_owned).collect(),
        }
    }

    pub fn empty() -> Self {
        Self::parse("WINE REGISTRY Version 2\n\n#arch=win64\n")
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => Ok(Self::parse(&String::from_utf8_lossy(&bytes))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::empty()),
            Err(e) => Err(e),
        }
    }

    /// Writes through a temporary file: a truncated registry breaks a prefix.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let temporary = path.with_extension("reg.new");
        std::fs::write(&temporary, self.to_text())?;
        std::fs::rename(temporary, path)
    }

    pub fn to_text(&self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }

    /// Range of the lines following a key header, up to the next header.
    fn section(&self, key: &str) -> Option<(usize, usize)> {
        let header = format!("[{}]", escape(key));
        let start = self.lines.iter().position(|line| {
            line.get(..header.len())
                .is_some_and(|h| h.eq_ignore_ascii_case(&header))
        })? + 1;
        let len = self.lines[start..]
            .iter()
            .position(|line| line.starts_with('['))
            .unwrap_or(self.lines.len() - start);
        Some((start, start + len))
    }

    /// `key` uses single backslashes, for example `Software\Wine\Drivers`.
    /// An empty `name` designates the default value.
    pub fn set(&mut self, key: &str, name: &str, value: &Value) {
        let entry = if name.is_empty() {
            format!("@={}", value.encode())
        } else {
            format!("\"{}\"={}", escape(name), value.encode())
        };
        let Some((start, end)) = self.section(key) else {
            if self.lines.last().is_some_and(|l| !l.is_empty()) {
                self.lines.push(String::new());
            }
            self.lines.push(format!("[{}] 0", escape(key)));
            self.lines.push(entry);
            self.lines.push(String::new());
            return;
        };
        match (start..end).find(|&i| is_value_named(&self.lines[i], name)) {
            Some(first) => {
                let last = self.last_line_of_value(first, end);
                self.lines.splice(first..=last, [entry]);
            }
            None => {
                // After the `#time=` metadata, before the blank separator.
                let at = (start..end)
                    .find(|&i| !self.lines[i].starts_with('#'))
                    .unwrap_or(end);
                self.lines.insert(at, entry);
            }
        }
    }

    pub fn remove(&mut self, key: &str, name: &str) -> bool {
        let Some((start, end)) = self.section(key) else {
            return false;
        };
        let Some(first) = (start..end).find(|&i| is_value_named(&self.lines[i], name)) else {
            return false;
        };
        let last = self.last_line_of_value(first, end);
        self.lines.drain(first..=last);
        true
    }

    /// Binary values continue on the next line after a trailing backslash.
    fn last_line_of_value(&self, first: usize, end: usize) -> usize {
        let mut last = first;
        while last + 1 < end && self.lines[last].ends_with('\\') {
            last += 1;
        }
        last
    }

    #[cfg(test)]
    fn get(&self, key: &str, name: &str) -> Option<&str> {
        let (start, end) = self.section(key)?;
        self.lines[start..end]
            .iter()
            .find(|line| is_value_named(line, name))
            .and_then(|line| line.split_once('='))
            .map(|(_, value)| value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "WINE REGISTRY Version 2\n;; comment\n\n#arch=win64\n\n\
        [Software\\\\Wine\\\\Drivers] 1753725033\n#time=1dbffe81df366d6\n\"Audio\"=\"pulse\"\n\n\
        [Software\\\\Wine\\\\Fonts] 1753725033\n#time=1\n\"Blob\"=hex:00,01,\\\n  02,03\n\"After\"=\"x\"\n";

    #[test]
    fn existing_values_are_replaced_in_place() {
        let mut reg = RegistryFile::parse(SAMPLE);
        reg.set(
            "software\\wine\\drivers",
            "audio",
            &Value::String("alsa".into()),
        );
        assert_eq!(
            reg.get("Software\\Wine\\Drivers", "Audio"),
            Some("\"alsa\"")
        );
        assert_eq!(reg.to_text().matches("udio\"=").count(), 1);
    }

    #[test]
    fn new_values_and_keys_are_added() {
        let mut reg = RegistryFile::parse(SAMPLE);
        reg.set(
            "Software\\Wine\\Drivers",
            "Graphics",
            &Value::String("wayland".into()),
        );
        reg.set("Software\\New Key", "Size", &Value::Dword(96));
        let text = reg.to_text();
        assert!(
            text.contains("#time=1dbffe81df366d6\n\"Graphics\"=\"wayland\"\n\"Audio\"=\"pulse\"")
        );
        assert!(text.ends_with("[Software\\\\New Key] 0\n\"Size\"=dword:00000060\n\n"));
    }

    #[test]
    fn multi_line_values_are_handled_as_a_whole() {
        let mut reg = RegistryFile::parse(SAMPLE);
        assert!(reg.remove("Software\\Wine\\Fonts", "Blob"));
        assert!(!reg.to_text().contains("02,03"));
        assert_eq!(reg.get("Software\\Wine\\Fonts", "After"), Some("\"x\""));
        assert!(!reg.remove("Software\\Wine\\Fonts", "Blob"));
    }

    #[test]
    fn untouched_files_round_trip() {
        assert_eq!(RegistryFile::parse(SAMPLE).to_text(), SAMPLE);
    }

    #[test]
    fn special_characters_are_escaped() {
        let mut reg = RegistryFile::empty();
        reg.set("K", "path", &Value::String("C:\\a \"b\"".into()));
        assert_eq!(reg.get("K", "path"), Some("\"C:\\\\a \\\"b\\\"\""));
    }
}

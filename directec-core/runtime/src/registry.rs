// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    String(String),
    Dword(u32),
    Binary(Vec<u8>),
}

impl Value {
    pub fn encode(&self) -> String {
        match self {
            Self::String(s) => format!("\"{}\"", escape(s)),
            Self::Dword(n) => format!("dword:{n:08x}"),
            Self::Binary(bytes) => {
                let bytes: Vec<_> = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
                format!("hex:{}", bytes.join(","))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct RegistryFile {
    lines: Vec<String>,
}

#[derive(Debug, Clone)]
struct Key {
    name: String,
    head: Vec<String>,
    values: Vec<(String, Vec<String>)>,
}

impl Key {
    fn value(&self, name: &str) -> Option<&Vec<String>> {
        let found = self.values.iter().find(|(other, _)| other == name);
        found.map(|(_, text)| text)
    }

    fn set(&mut self, name: &str, text: &[String]) {
        match self.values.iter_mut().find(|(other, _)| other == name) {
            Some((_, former)) => *former = text.to_vec(),
            None => self.values.push((name.to_owned(), text.to_vec())),
        }
    }
}

fn name_of(line: &str) -> Option<String> {
    if line.starts_with("@=") {
        return Some("@".into());
    }
    let rest = line.strip_prefix('"')?;
    let mut is_escaped = false;
    let end = rest.char_indices().find_map(|(at, letter)| {
        let is_end = letter == '"' && !is_escaped;
        is_escaped = letter == '\\' && !is_escaped;
        is_end.then_some(at)
    })?;
    rest[end + 1..]
        .starts_with('=')
        .then(|| rest[..end].to_ascii_lowercase())
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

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

    pub fn set(&mut self, key: &str, name: &str, value: &Value) {
        self.set_raw(key, name, &value.encode());
    }

    pub fn set_raw(&mut self, key: &str, name: &str, value: &str) {
        let entry = if name.is_empty() {
            format!("@={value}")
        } else {
            format!("\"{}\"={value}", escape(name))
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

    fn last_line_of_value(&self, first: usize, end: usize) -> usize {
        let mut last = first;
        while last + 1 < end && self.lines[last].ends_with('\\') {
            last += 1;
        }
        last
    }

    pub fn moved(base: &Self, former: Option<&Self>, mine: &Self, is_mine: bool) -> Self {
        let mut keys = base.keys();
        let places: HashMap<String, usize> = (keys.iter().enumerate())
            .map(|(place, key)| (key.name.clone(), place))
            .collect();
        let former: Option<HashMap<_, _>> = former.map(|former| {
            let named = |key: Key| (key.name.clone(), key);
            former.keys().into_iter().map(named).collect()
        });
        let mine = mine.keys();
        let mut is_removed = vec![false; keys.len()];
        if let Some(former) = &former {
            let left: HashSet<&str> = mine.iter().map(|key| key.name.as_str()).collect();
            for (name, key) in former.iter().filter(|(name, _)| !left.contains(&***name)) {
                if let Some(&place) = places.get(name) {
                    is_removed[place] = keys[place].values == key.values;
                }
            }
        }
        let mut added = Vec::new();
        for key in &mine {
            let Some(&place) = places.get(&key.name) else {
                let of_windows = former.as_ref().and_then(|former| former.get(&key.name));
                if of_windows.is_none_or(|of_windows| of_windows.values != key.values) {
                    added.push(key.clone());
                }
                continue;
            };
            let known = former.as_ref().and_then(|former| former.get(&key.name));
            let new = &mut keys[place];
            for (name, text) in &key.values {
                let is_changed = match &former {
                    Some(_) => known.and_then(|known| known.value(name)) != Some(text),
                    None => is_mine || new.value(name).is_none(),
                };
                if is_changed {
                    new.set(name, text);
                }
            }
            for (name, text) in known.iter().flat_map(|known| &known.values) {
                if key.value(name).is_none() && new.value(name) == Some(text) {
                    new.values.retain(|(other, _)| other != name);
                }
            }
        }
        let start = base.lines.iter().position(|line| line.starts_with('['));
        let mut lines = base.lines[..start.unwrap_or(base.lines.len())].to_vec();
        let kept = (keys.into_iter().zip(is_removed))
            .filter_map(|(key, is_removed)| (!is_removed).then_some(key));
        for key in kept.chain(added) {
            lines.extend(key.head);
            lines.extend(key.values.into_iter().flat_map(|(_, text)| text));
            lines.push(String::new());
        }
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        Self { lines }
    }

    fn keys(&self) -> Vec<Key> {
        let mut keys: Vec<Key> = Vec::new();
        let mut is_continued = false;
        for line in &self.lines {
            if is_continued {
                if let Some((_, text)) = keys.last_mut().and_then(|key| key.values.last_mut()) {
                    text.push(line.clone());
                }
            } else if line.starts_with('[') {
                let name = line.rsplit_once(']').map_or(&**line, |(name, _)| name);
                keys.push(Key {
                    name: name.to_ascii_lowercase(),
                    head: vec![line.clone()],
                    values: Vec::new(),
                });
            } else if let Some(key) = keys.last_mut().filter(|_| !line.is_empty()) {
                match name_of(line) {
                    Some(name) => key.values.push((name, vec![line.clone()])),
                    None => key.head.push(line.clone()),
                }
            }
            is_continued = line.ends_with('\\') && !line.starts_with('[');
        }
        keys
    }

    pub fn raw(&self, key: &str, name: &str) -> Option<String> {
        let (start, end) = self.section(key)?;
        let first = (start..end).find(|&i| is_value_named(&self.lines[i], name))?;
        let last = self.last_line_of_value(first, end);
        let text: String = (self.lines[first..=last].iter())
            .map(|line| line.trim_start().trim_end_matches('\\'))
            .collect();
        let quoted = if name.is_empty() {
            1
        } else {
            escape(name).len() + 2
        };
        text.get(quoted + 1..).map(str::to_owned)
    }

    pub fn below(&self, key: &str) -> Vec<String> {
        let start = format!("[{}\\\\", escape(key));
        let names = self.lines.iter().filter_map(|line| {
            let is_below = line.get(..start.len())?.eq_ignore_ascii_case(&start);
            let (name, _) = line[start.len()..].rsplit_once(']').filter(|_| is_below)?;
            (!name.contains('\\')).then(|| name.to_owned())
        });
        names.collect()
    }

    pub fn remove_empty(&mut self, key: &str) {
        let Some((start, end)) = self.section(key) else {
            return;
        };
        let is_kept = |line: &String| !line.is_empty() && !line.starts_with('#');
        if !self.lines[start..end].iter().any(is_kept) {
            self.lines.drain(start - 1..end);
        }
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

    fn registry(keys: &str) -> RegistryFile {
        RegistryFile::parse(&format!(
            "WINE REGISTRY Version 2\n;; comment\n\n#arch=win64\n\n{keys}"
        ))
    }

    #[test]
    fn a_game_keeps_what_it_wrote_when_windows_is_replaced() {
        let former = registry(
            "[Software\\\\Wine] 1\n#time=1\n\"Version\"=\"12\"\n\"Gone\"=\"a\"\n\"Kept\"=\"b\"\n\n\
             [Software\\\\Old] 1\n\"Of\"=\"12\"\n\n[Software\\\\Both] 1\n@=\"same\"\n\n\
             [Software\\\\Refused] 1\n\"By\"=\"game\"\n",
        );
        let mine = registry(
            "[Software\\\\Wine] 7\n#time=7\n\"Version\"=\"12\"\n\"kept\"=\"mine\"\n\n\
             [Software\\\\Old] 1\n\"Of\"=\"12\"\n\n[Software\\\\Both] 1\n@=\"same\"\n\n\
             [Software\\\\Game \\\\ [1\\]] 7\n#time=7\n\"Blob\"=hex:00,\\\n  01\n\"A \\\"b\\\"=c\"=\"x\"\n",
        );
        let base = registry(
            "[Software\\\\Wine] 9\n#time=9\n\"Version\"=\"13\"\n\"Gone\"=\"a\"\n\"Kept\"=\"b\"\n\"New\"=\"n\"\n\n\
             [Software\\\\Both] 9\n@=\"same\"\n\n[Software\\\\Refused] 9\n\"By\"=\"game\"\n\n\
             [Software\\\\Added] 9\n\"In\"=\"13\"\n",
        );
        let moved = RegistryFile::moved(&base, Some(&former), &mine, false);
        let expected = registry(
            "[Software\\\\Wine] 9\n#time=9\n\"Version\"=\"13\"\n\"kept\"=\"mine\"\n\"New\"=\"n\"\n\n\
             [Software\\\\Both] 9\n@=\"same\"\n\n[Software\\\\Added] 9\n\"In\"=\"13\"\n\n\
             [Software\\\\Game \\\\ [1\\]] 7\n#time=7\n\"Blob\"=hex:00,\\\n  01\n\"A \\\"b\\\"=c\"=\"x\"\n",
        );
        assert_eq!(moved.to_text(), expected.to_text());
        let again = RegistryFile::moved(&base, Some(&former), &moved, false);
        assert_eq!(again.to_text(), moved.to_text());
        let same = RegistryFile::moved(&base, Some(&former), &former, false);
        assert_eq!(same.to_text(), base.to_text());
    }

    #[test]
    fn without_the_former_windows_a_game_only_adds_to_the_new_one() {
        let base = registry("[Software\\\\Wine] 9\n\"Version\"=\"13\"\n");
        let mine = registry(
            "[software\\\\wine] 1\n\"Version\"=\"12\"\n\"Own\"=\"a\"\n\n[Software\\\\Game] 1\n@=\"g\"\n",
        );
        let of_system = RegistryFile::moved(&base, None, &mine, false);
        assert_eq!(of_system.get("Software\\Wine", "Version"), Some("\"13\""));
        assert_eq!(of_system.get("Software\\Wine", "Own"), Some("\"a\""));
        assert_eq!(of_system.get("Software\\Game", ""), Some("\"g\""));
        let of_player = RegistryFile::moved(&base, None, &mine, true);
        assert_eq!(of_player.get("Software\\Wine", "Version"), Some("\"12\""));
    }
}

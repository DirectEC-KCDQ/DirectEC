// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use std::ops::Range;

const DEEPEST: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Table(Table),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table(Vec<(String, Value)>);

impl Table {
    pub fn parse(text: &str) -> Self {
        Parser {
            rest: text.trim_start_matches('\u{feff}'),
        }
        .table(0)
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value))
    }

    pub fn tables(&self) -> impl Iterator<Item = (&str, &Table)> {
        self.entries().filter_map(|(name, value)| match value {
            Value::Table(table) => Some((name, table)),
            Value::Text(_) => None,
        })
    }

    pub fn parse_binary(bytes: &[u8]) -> Option<Self> {
        binary_table(&mut &bytes[..], 0)
    }

    fn get(&self, name: &str) -> Option<&Value> {
        self.entries()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            Value::Text(text) => Some(text),
            Value::Table(_) => None,
        }
    }

    pub fn number<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.text(name)?.parse().ok()
    }

    pub fn at(&self, path: &[&str]) -> Option<&Table> {
        path.iter()
            .try_fold(self, |table, name| match table.get(name)? {
                Value::Table(table) => Some(table),
                Value::Text(_) => None,
            })
    }
}

fn split<'a>(bytes: &mut &'a [u8], length: usize) -> Option<&'a [u8]> {
    let (first, rest) = bytes.split_at_checked(length)?;
    *bytes = rest;
    Some(first)
}

fn binary_text(bytes: &mut &[u8]) -> Option<String> {
    let length = bytes.iter().position(|byte| *byte == 0)?;
    let text = String::from_utf8_lossy(split(bytes, length)?).into_owned();
    split(bytes, 1)?;
    Some(text)
}

fn binary_table(bytes: &mut &[u8], depth: usize) -> Option<Table> {
    let mut table = Table::default();
    loop {
        let Some(kind) = split(bytes, 1) else {
            return (depth == 0).then_some(table);
        };
        if matches!(kind[0], 8 | 11) {
            return Some(table);
        }
        let name = binary_text(bytes)?;
        let value = match kind[0] {
            0 if depth < DEEPEST => Value::Table(binary_table(bytes, depth + 1)?),
            1 => Value::Text(binary_text(bytes)?),
            2 | 4 | 6 => {
                let number = i32::from_le_bytes(split(bytes, 4)?.try_into().ok()?);
                Value::Text(number.to_string())
            }
            3 => {
                let number = f32::from_le_bytes(split(bytes, 4)?.try_into().ok()?);
                Value::Text(number.to_string())
            }
            7 => {
                let number = u64::from_le_bytes(split(bytes, 8)?.try_into().ok()?);
                Value::Text(number.to_string())
            }
            10 => {
                let number = i64::from_le_bytes(split(bytes, 8)?.try_into().ok()?);
                Value::Text(number.to_string())
            }
            _ => return None,
        };
        table.0.push((name, value));
    }
}

fn place_of(text: &str, path: &[&str]) -> Option<Range<usize>> {
    let (name, tables) = path.split_last()?;
    let mut parser = Parser { rest: text };
    let mut open = 0;
    let mut matched = 0;
    let mut place = None;
    loop {
        let before = parser.rest.trim_start();
        let start = text.len() - before.len();
        match parser.token() {
            None => break,
            Some(Token::Open) => return None,
            Some(Token::Close) => {
                if open == 0 {
                    return None;
                }
                if open == matched && matched == tables.len() && place.is_none() {
                    let end = text.len() - parser.rest.len() - 1;
                    place = Some(end..end);
                }
                open -= 1;
                matched = matched.min(open);
            }
            Some(Token::Text(found)) => match parser.token()? {
                Token::Close => return None,
                Token::Open => {
                    let is_next = open == matched
                        && place.is_none()
                        && tables
                            .get(matched)
                            .is_some_and(|t| t.eq_ignore_ascii_case(&found));
                    open += 1;
                    if is_next {
                        matched = open;
                    }
                }
                Token::Text(_) => {
                    let is_here = open == matched && matched == tables.len() && place.is_none();
                    if is_here && found.eq_ignore_ascii_case(name) {
                        place = Some(start..text.len() - parser.rest.len());
                    }
                }
            },
        }
    }
    place.filter(|_| open == 0)
}

fn line_of(text: &str, place: usize) -> (usize, &str) {
    let start = text[..place].rfind('\n').map_or(0, |at| at + 1);
    (start, &text[start..place])
}

pub fn with_text(text: &str, path: &[&str], value: Option<&str>) -> Option<String> {
    let name = path.last()?;
    let place = place_of(text, path)?;
    let is_new = place.is_empty();
    let mut changed = text.to_owned();
    let (line_start, indent) = line_of(text, place.start);
    let is_alone = indent.trim().is_empty();
    match value {
        Some(value) if is_new && is_alone => {
            let line = format!("{indent}\t\"{name}\"\t\t\"{value}\"\n");
            changed.insert_str(line_start, &line);
        }
        Some(value) => changed.replace_range(place, &format!("\"{name}\"\t\t\"{value}\" ")),
        None if is_new => {}
        None => {
            let after = &text[place.end..];
            let end = after.find('\n').map(|at| place.end + at + 1);
            match end.filter(|end| is_alone && text[place.end..*end].trim().is_empty()) {
                Some(end) => changed.replace_range(line_start..end, ""),
                None => changed.replace_range(place, ""),
            }
        }
    }
    Some(changed)
}

pub fn with_table(text: &str, path: &[&str]) -> Option<String> {
    let mut changed = text.to_owned();
    for depth in 1..=path.len() {
        let table = &path[..depth];
        if Table::parse(&changed).at(table).is_some() {
            continue;
        }
        let name = table[depth - 1];
        if depth == 1 {
            if !changed.is_empty() && !changed.ends_with('\n') {
                changed.push('\n');
            }
            changed.push_str(&format!("\"{name}\"\n{{\n}}\n"));
            continue;
        }
        let place = place_of(&changed, table).filter(Range::is_empty)?.start;
        let (start, indent) = line_of(&changed, place);
        let new = if indent.trim().is_empty() {
            format!("{indent}\t\"{name}\"\n{indent}\t{{\n{indent}\t}}\n")
        } else {
            format!("\"{name}\" {{\n}}\n")
        };
        let at = if indent.trim().is_empty() {
            start
        } else {
            place
        };
        changed.insert_str(at, &new);
    }
    Some(changed)
}

enum Token {
    Text(String),
    Open,
    Close,
}

struct Parser<'a> {
    rest: &'a str,
}

impl Parser<'_> {
    fn table(&mut self, depth: usize) -> Table {
        let mut table = Table::default();
        while let Some(Token::Text(name)) = self.token() {
            match self.token() {
                Some(Token::Text(value)) => table.0.push((name, Value::Text(value))),
                Some(Token::Open) if depth < DEEPEST => {
                    table.0.push((name, Value::Table(self.table(depth + 1))));
                }
                _ => break,
            }
        }
        table
    }

    fn token(&mut self) -> Option<Token> {
        loop {
            self.rest = self.rest.trim_start();
            let first = self.rest.chars().next()?;
            if self.rest.starts_with("//") {
                self.skip_past('\n');
            } else if first == '[' {
                self.skip_past(']');
            } else {
                break;
            }
        }
        match self.rest.as_bytes()[0] {
            b'{' => {
                self.rest = &self.rest[1..];
                Some(Token::Open)
            }
            b'}' => {
                self.rest = &self.rest[1..];
                Some(Token::Close)
            }
            b'"' => Some(Token::Text(self.quoted())),
            _ => {
                let end = self
                    .rest
                    .find(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | '"'))
                    .unwrap_or(self.rest.len());
                let (word, rest) = self.rest.split_at(end);
                self.rest = rest;
                Some(Token::Text(word.to_owned()))
            }
        }
    }

    fn skip_past(&mut self, end: char) {
        self.rest = self.rest.split_once(end).map_or("", |(_, rest)| rest);
    }

    fn quoted(&mut self) -> String {
        let mut text = String::new();
        let mut characters = self.rest[1..].char_indices();
        while let Some((at, character)) = characters.next() {
            match character {
                '"' => {
                    self.rest = &self.rest[at + 2..];
                    return text;
                }
                '\\' => match characters.next() {
                    Some((_, 'n')) => text.push('\n'),
                    Some((_, 't')) => text.push('\t'),
                    Some((_, other)) => text.push(other),
                    None => break,
                },
                other => text.push(other),
            }
        }
        self.rest = "";
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_tables_are_added_without_touching_the_others() {
        let new = with_table("", &["users", "7"]).unwrap();
        assert_eq!(new, "\"users\"\n{\n\t\"7\"\n\t{\n\t}\n}\n");
        assert_eq!(with_table(&new, &["Users", "7"]).unwrap(), new);
        let new = with_text(&new, &["users", "7", "name"], Some("me")).unwrap();
        let both = with_table(&new, &["users", "8"]).unwrap();
        let table = Table::parse(&both);
        assert_eq!(table.at(&["users", "7"]).unwrap().text("name"), Some("me"));
        assert!(table.at(&["users", "8"]).is_some());
        assert!(with_table("\"users\" { \"7\" \"text\" }", &["users", "7"]).is_none());
        let short = with_table("\"users\" { }", &["users", "7"]).unwrap();
        assert!(Table::parse(&short).at(&["users", "7"]).is_some());
        assert!(with_table("\"users\" { ", &["users", "7"]).is_none());
    }

    #[test]
    fn tables_values_comments_and_conditions() {
        let table = Table::parse(
            "\u{feff}// made by hand\n\"AppState\"\n{\n\t\"appid\"\t\t\"329050\"\n\t\"name\" \"a \\\"b\\\"\"\n\
             \"path\" \"C:\\\\Games\" [$WIN32]\n\"UserConfig\" { language french }\n}\n",
        );
        let state = table.at(&["appstate"]).unwrap();
        assert_eq!(state.number::<u32>("AppID"), Some(329_050));
        assert_eq!(state.text("name"), Some("a \"b\""));
        assert_eq!(state.text("path"), Some("C:\\Games"));
        let config = table.at(&["AppState", "UserConfig"]).unwrap();
        assert_eq!(config.text("language"), Some("french"));
        assert_eq!(table.at(&["AppState", "name"]), None);
    }

    #[test]
    fn one_text_is_changed_in_place() {
        let file = "\"a\"\r\n{\r\n\t\"x\"\t\t\"1\"\r\n\t\"b\"\r\n\t{\r\n\t}\r\n}\r\n\"b\" { \"x\" \"2\" }\n";
        assert_eq!(
            with_text(file, &["A", "X"], Some("9")).unwrap(),
            file.replace("\"x\"\t\t\"1\"", "\"X\"\t\t\"9\" ")
        );
        assert_eq!(
            with_text(file, &["a", "x"], None).unwrap(),
            file.replace("\t\"x\"\t\t\"1\"\r\n", "")
        );
        assert_eq!(
            with_text(file, &["a", "b", "x"], Some("3")).unwrap(),
            file.replace("\t}\r", "\t\t\"x\"\t\t\"3\"\n\t}\r")
        );
        let added = with_text(file, &["b", "y"], Some("4")).unwrap();
        let table = Table::parse(&added);
        assert_eq!(table.at(&["b"]).unwrap().text("y"), Some("4"));
        assert_eq!(table.at(&["b"]).unwrap().text("x"), Some("2"));
        assert_eq!(with_text(file, &["a", "none"], None).unwrap(), file);
        for damaged in ["", "\"a\"", "\"a\" {", "\"a\" { } }", "{", "\"b\" { }"] {
            assert_eq!(
                with_text(damaged, &["a", "x"], Some("1")),
                None,
                "{damaged}"
            );
        }
    }

    #[test]
    fn binary_tables_are_bounded() {
        let file = b"\0a\0\x02n\0\xff\xff\xff\xff\x07big\0\x01\0\0\0\0\0\0\0\x01t\0text\0\x08\x08";
        let table = Table::parse_binary(file).unwrap();
        let inner = table.at(&["a"]).unwrap();
        assert_eq!(inner.number::<i32>("n"), Some(-1));
        assert_eq!(inner.number::<u64>("big"), Some(1));
        assert_eq!(inner.text("t"), Some("text"));
        for length in 1..file.len() - 2 {
            assert_eq!(Table::parse_binary(&file[..length]), None, "{length}");
        }
        assert_eq!(Table::parse_binary(b"\x09x\0"), None);
        assert_eq!(Table::parse_binary(&b"\0a\0".repeat(100_000)), None);
    }

    #[test]
    fn damaged_files_give_what_can_be_read() {
        assert_eq!(Table::parse(""), Table::default());
        let cut = Table::parse("\"a\" { \"b\" \"c\" \"d\" \"unfinis");
        assert_eq!(cut.at(&["a"]).unwrap().text("b"), Some("c"));
        for text in [
            "\"", "{", "}", "\"a\"", "\"a\" }", "\"a\\", "[", "é{é", "//",
        ] {
            Table::parse(text);
        }
        Table::parse(&"\"a\"{".repeat(100_000));
    }
}

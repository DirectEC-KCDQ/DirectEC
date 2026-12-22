// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Text files of Valve: nested tables of quoted names and values.
//!
//! Files may be half written, or damaged: whatever could be read is kept.

const DEEPEST: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Table(Table),
}

/// Names are compared without their case, as Steam does.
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

    /// The table found by following names.
    pub fn at(&self, path: &[&str]) -> Option<&Table> {
        path.iter()
            .try_fold(self, |table, name| match table.get(name)? {
                Value::Table(table) => Some(table),
                Value::Text(_) => None,
            })
    }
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
            // Comments, and conditions such as `[$WIN32]`.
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
    fn damaged_files_give_what_can_be_read() {
        assert_eq!(Table::parse(""), Table::default());
        let cut = Table::parse("\"a\" { \"b\" \"c\" \"d\" \"unfinis");
        assert_eq!(cut.at(&["a"]).unwrap().text("b"), Some("c"));
        for text in [
            "\"", "{", "}", "\"a\"", "\"a\" }", "\"a\\", "[", "é{é", "//",
        ] {
            Table::parse(text);
        }
        // No stack overflow either.
        Table::parse(&"\"a\"{".repeat(100_000));
    }
}

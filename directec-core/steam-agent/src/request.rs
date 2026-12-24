// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, PartialEq, Eq, Default)]
pub struct Request {
    pub app: u32,
    pub id: u64,
    pub account: String,
    pub token: String,
    pub option: u32,
    pub arguments: String,
    pub is_offline: bool,
}

impl core::fmt::Debug for Request {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "Request({})", self.app)
    }
}

impl Request {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut request = Self::default();
        for line in core::str::from_utf8(bytes).ok()?.lines() {
            let (word, value) = line.split_once(' ')?;
            match word {
                "app" => request.app = value.parse().ok()?,
                "id" => request.id = value.parse().ok()?,
                "account" => request.account = value.into(),
                "token" => request.token = value.into(),
                "option" => request.option = value.parse().ok()?,
                "arguments" => request.arguments = value.into(),
                "offline" => request.is_offline = value == "1",
                _ => return None,
            }
        }
        let is_whole = request.app != 0
            && request.id != 0
            && !request.account.is_empty()
            && (request.is_offline || !request.token.is_empty());
        is_whole.then_some(request)
    }

    pub fn write(&self) -> Option<Vec<u8>> {
        let mut text = String::new();
        for (word, value) in [
            ("app", alloc::format!("{}", self.app)),
            ("id", alloc::format!("{}", self.id)),
            ("account", self.account.clone()),
            ("token", self.token.clone()),
            ("option", alloc::format!("{}", self.option)),
            ("arguments", self.arguments.clone()),
            ("offline", alloc::format!("{}", u8::from(self.is_offline))),
        ] {
            if value.contains(['\r', '\n', '\0']) {
                return None;
            }
            text.push_str(word);
            text.push(' ');
            text.push_str(&value);
            text.push('\n');
        }
        Some(text.into_bytes())
    }
}

pub const NO_CONTROLLER: &str = "-nojoy";

pub fn argument(line: &str) -> &str {
    let line = line.trim_start();
    let rest = match line.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"').map_or("", |(_, rest)| rest),
        None => line.split_once(' ').map_or("", |(_, rest)| rest),
    };
    let rest = rest.trim();
    let rest = rest.strip_prefix(NO_CONTROLLER).unwrap_or(rest);
    rest.trim().trim_matches('"')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Request {
        Request {
            app: 480,
            id: 76_561_197_960_265_729,
            account: "otter".into(),
            token: "a.b.c".into(),
            option: 2,
            arguments: "-windowed -name \"a b\"".into(),
            is_offline: false,
        }
    }

    #[test]
    fn a_request_is_read_as_it_was_written() {
        let written = request().write().unwrap();
        assert_eq!(Request::read(&written), Some(request()));
        let plain = Request {
            arguments: String::new(),
            ..request()
        };
        assert_eq!(Request::read(&plain.write().unwrap()), Some(plain));
    }

    #[test]
    fn what_is_not_whole_is_refused() {
        let written = request().write().unwrap();
        let text = core::str::from_utf8(&written).unwrap();
        for word in ["app", "id", "account", "token"] {
            let cut: String = (text.lines().filter(|line| !line.starts_with(word)))
                .flat_map(|line| [line, "\n"])
                .collect();
            assert_eq!(Request::read(cut.as_bytes()), None, "{word}");
        }
        assert_eq!(Request::read(b"app 480\nother 1\n"), None);
        let two_lines = Request {
            arguments: "a\ntoken b".into(),
            ..request()
        };
        assert_eq!(two_lines.write(), None);
    }

    #[test]
    fn a_token_is_not_needed_without_network_and_never_shown() {
        let offline = Request {
            token: String::new(),
            is_offline: true,
            ..request()
        };
        assert_eq!(Request::read(&offline.write().unwrap()), Some(offline));
        assert_eq!(alloc::format!("{:?}", request()), "Request(480)");
    }

    #[test]
    fn the_file_is_what_follows_the_program() {
        for line in [
            r#""C:\Program Files (x86)\Steam\steam.exe" "Z:\a b\c""#,
            r#"C:\steam.exe "Z:\a b\c""#,
            r#""C:\steam.exe"  Z:\a b\c "#,
            r#""C:\steam.exe" -nojoy "Z:\a b\c""#,
        ] {
            assert_eq!(argument(line), r"Z:\a b\c", "{line}");
        }
        assert_eq!(argument(r"C:\steam.exe"), "");
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Keeps secrets out of the log.
//!
//! Players share their logs. Steam, the launchers and the games may print
//! tokens, cookies or passwords, so every line goes through [`redact`] before
//! it is kept anywhere. When in doubt, it hides too much rather than too little.

use std::borrow::Cow;
use std::ops::Range;

const HIDDEN: &str = "[hidden]";

/// Whatever follows a name with one of these parts is a secret. Names are
/// compared in lower case, without `_` and `-`. Sorted by first letter: every
/// word of the log is compared.
fn parts(first: u8) -> &'static [(&'static [u8], Name)] {
    match first {
        b'a' => &[
            (b"apikey", Name::Secret),
            (b"authcode", Name::Secret),
            (b"authorization", Name::Secret),
        ],
        b'c' => &[(b"cookie", Name::Secret), (b"credential", Name::Secret)],
        b'e' => &[
            (b"epicaccount", Name::Secret),
            (b"epicuser", Name::Secret),
            (b"exchangecode", Name::Secret),
        ],
        b'g' => &[(b"guardcode", Name::Secret)],
        b'j' => &[(b"jwt", Name::Token)],
        b'm' => &[(b"machineauth", Name::Secret)],
        b'n' => &[(b"nonce", Name::Secret)],
        b'p' => &[
            (b"passphrase", Name::Secret),
            (b"password", Name::Secret),
            (b"passwd", Name::Secret),
            (b"privatekey", Name::Secret),
        ],
        b's' => &[
            (b"secret", Name::Secret),
            (b"sessionid", Name::Secret),
            (b"steamguard", Name::Secret),
            (b"steamlogin", Name::Secret),
        ],
        b't' => &[
            (b"ticket", Name::Secret),
            (b"token", Name::Token),
            (b"twofactor", Name::Secret),
        ],
        b'u' => &[(b"userid", Name::Secret)],
        _ => &[],
    }
}

/// Names of functions of Windows also contain "token": short values are kept.
const SHORTEST_TOKEN: usize = 8;
const LONGEST_NAME: usize = 64;
/// `{"alg":"x"}` in base64.
const SHORTEST_HEADER: usize = 15;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Name {
    /// Followed by one value.
    Secret,
    /// Followed by values up to the end of the line, as in HTTP headers.
    Header,
    Token,
    /// `Bearer <token>`, without any sign.
    Bearer,
    /// `-login <account> <password>`.
    Login,
}

/// The line without its secrets.
pub fn redact(line: &str) -> Cow<'_, str> {
    let bytes = line.as_bytes();
    let mut kept = String::new();
    let mut copied = 0;
    let mut at = 0;
    while at < bytes.len() {
        if !is_word(bytes[at]) {
            at += 1;
            continue;
        }
        let end = end_of(bytes, at, is_word);
        match secret_near(bytes, at..end) {
            Some(secret) => {
                kept.push_str(&line[copied..secret.start]);
                kept.push_str(HIDDEN);
                copied = secret.end;
                at = secret.end;
            }
            None => at = end,
        }
    }
    if copied == 0 {
        return Cow::Borrowed(line);
    }
    kept.push_str(&line[copied..]);
    Cow::Owned(kept)
}

/// The secret announced by a word, or inside of it. Both ends are next to
/// ASCII characters, or are ends of the line.
fn secret_near(bytes: &[u8], word: Range<usize>) -> Option<Range<usize>> {
    classify(bytes, &word)
        .and_then(|name| value_after(bytes, &word, name))
        .or_else(|| web_token(bytes, &word))
        .or_else(|| steam_id(bytes, &word))
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

fn end_of(bytes: &[u8], from: usize, belongs: impl Fn(u8) -> bool) -> usize {
    bytes[from..]
        .iter()
        .position(|&b| !belongs(b))
        .map_or(bytes.len(), |length| from + length)
}

fn classify(bytes: &[u8], word: &Range<usize>) -> Option<Name> {
    let mut name = [0u8; LONGEST_NAME];
    let mut length = 0;
    for byte in &bytes[word.clone()] {
        if matches!(byte, b'_' | b'-') {
            continue;
        }
        *name.get_mut(length)? = byte.to_ascii_lowercase();
        length += 1;
    }
    let name = &name[..length];
    if name == b"login" && is_option(bytes, word) {
        Some(Name::Login)
    } else if name == b"bearer" {
        Some(Name::Bearer)
    } else if name.ends_with(b"authorization") || name.ends_with(b"cookie") {
        Some(Name::Header)
    } else if name == b"pwd" {
        Some(Name::Secret)
    } else {
        let known = |at: usize| {
            parts(name[at])
                .iter()
                .find(|(part, _)| name[at..].starts_with(part))
        };
        let mut found = (0..name.len()).filter_map(known).map(|&(_, name)| name);
        // A secret hides more than a token.
        let first = found.next()?;
        Some(found.find(|&name| name == Name::Secret).unwrap_or(first))
    }
}

/// `-name`, `+name` or `/name`, whose value comes after a space.
fn is_option(bytes: &[u8], word: &Range<usize>) -> bool {
    bytes[word.start] == b'-' || (word.start > 0 && matches!(bytes[word.start - 1], b'+' | b'/'))
}

/// Reads `name=value`, `"name": "value"`, `"name" "value"`, `<name>value<`,
/// `-name value` and the same escaped inside of another text.
fn value_after(bytes: &[u8], word: &Range<usize>, name: Name) -> Option<Range<usize>> {
    let mut at = word.end;
    let is_quoted_name = quote(bytes, &mut at).is_some();
    let spaces = skip_spaces(bytes, &mut at);
    let mut has_sign = false;
    while let Some(length) = sign(&bytes[at..]) {
        at += length;
        has_sign = true;
    }
    skip_spaces(bytes, &mut at);
    let opening = quote(bytes, &mut at);
    let is_value = has_sign
        || (is_quoted_name && opening.is_some())
        || (spaces > 0 && (name == Name::Bearer || is_option(bytes, word)));
    if !is_value {
        return None;
    }
    let start = at;
    let is_list = matches!(bytes.get(start), Some(b'[' | b'{'));
    let end = match (name, opening) {
        (Name::Login, _) => end_of_login(bytes, start),
        (_, Some(opening)) => closing(bytes, start, opening),
        (Name::Header, None) => end_of(bytes, start, |b| !matches!(b, b'"' | b'\'')),
        (_, None) if is_list => bytes.len(),
        _ => end_of(bytes, start, |b| {
            !b.is_ascii_whitespace() && !matches!(b, b'&' | b'"' | b'\'' | b'<')
        }),
    };
    let shortest = match name {
        Name::Token | Name::Bearer => SHORTEST_TOKEN,
        _ => 1,
    };
    (end - start >= shortest || (is_list && end > start)).then_some(start..end)
}

fn skip_spaces(bytes: &[u8], at: &mut usize) -> usize {
    let start = *at;
    *at = end_of(bytes, start, |b| b.is_ascii_whitespace());
    *at - start
}

/// Length of what separates a name from its value, also encoded for a URL.
fn sign(bytes: &[u8]) -> Option<usize> {
    match bytes {
        [b'=' | b':' | b'>', ..] => Some(1),
        [b'%', b'3', b'a' | b'A' | b'd' | b'D', ..] => Some(3),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Quote {
    character: u8,
    is_escaped: bool,
}

fn quote(bytes: &[u8], at: &mut usize) -> Option<Quote> {
    let backslashes = end_of(bytes, *at, |b| b == b'\\') - *at;
    let character = *bytes.get(*at + backslashes)?;
    if !matches!(character, b'"' | b'\'') {
        return None;
    }
    *at += backslashes + 1;
    Some(Quote {
        character,
        is_escaped: backslashes > 0,
    })
}

/// Where a quoted value ends. A quote escaped inside of the value is part of it.
fn closing(bytes: &[u8], start: usize, opening: Quote) -> usize {
    let mut at = start;
    while at < bytes.len() {
        if bytes[at] == opening.character {
            return at;
        }
        if bytes[at] == b'\\' {
            let after = end_of(bytes, at, |b| b == b'\\');
            if opening.is_escaped && bytes.get(after) == Some(&opening.character) {
                return at;
            }
            at = after;
        }
        at += 1;
    }
    bytes.len()
}

/// The account and the password go up to the next option.
fn end_of_login(bytes: &[u8], start: usize) -> usize {
    (start..bytes.len())
        .find(|&at| bytes[at] == b' ' && matches!(bytes.get(at + 1), Some(b'-' | b'+')))
        .unwrap_or(bytes.len())
}

/// A JSON Web Token, such as the ones of Steam, wherever it is.
fn web_token(bytes: &[u8], word: &Range<usize>) -> Option<Range<usize>> {
    if word.len() < SHORTEST_HEADER {
        return None;
    }
    // `{"` or `{ "` in base64.
    let start = (word.start..word.end).find(|&at| {
        let rest = &bytes[at..word.end];
        (rest.starts_with(b"eyJ") || rest.starts_with(b"eyAi")) && is_token_header(rest)
    })?;
    let end = end_of(bytes, start, |b| {
        is_word(b) || matches!(b, b'.' | b'=' | b'+' | b'/')
    });
    Some(start..end)
}

fn is_token_header(encoded: &[u8]) -> bool {
    let mut header = Vec::with_capacity(encoded.len() * 3 / 4);
    for group in encoded.chunks_exact(4) {
        let mut bits = 0u32;
        for &byte in group {
            let value = match byte {
                b'A'..=b'Z' => byte - b'A',
                b'a'..=b'z' => byte - b'a' + 26,
                b'0'..=b'9' => byte - b'0' + 52,
                b'-' => 62,
                _ => 63,
            };
            bits = bits << 6 | u32::from(value);
        }
        header.extend_from_slice(&bits.to_be_bytes()[1..]);
    }
    let has = |name: &[u8]| header.windows(name.len()).any(|part| part == name);
    has(br#""alg""#) || has(br#""typ""#)
}

/// The number of a Steam account.
fn steam_id(bytes: &[u8], word: &Range<usize>) -> Option<Range<usize>> {
    const LENGTH: usize = 17;
    let start = bytes[word.clone()]
        .windows(LENGTH)
        .position(|part| part.starts_with(b"7656119") && part.iter().all(u8::is_ascii_digit))?;
    let start = word.start + start;
    Some(start..start + LENGTH)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the Epic Games launcher starts a game.
    #[test]
    fn the_account_of_epic_is_hidden() {
        let line = "Otter.exe -AUTH_LOGIN=unused -AUTH_PASSWORD=0a1b2c -AUTH_TYPE=exchangecode \
                    -epicapp=Otter -epicenv=Prod -epicusername=\"Some One\" -epicuserid=9f8e7d -x";
        let kept = "Otter.exe -AUTH_LOGIN=unused -AUTH_PASSWORD=[hidden] -AUTH_TYPE=exchangecode \
                    -epicapp=Otter -epicenv=Prod -epicusername=\"[hidden]\" -epicuserid=[hidden] -x";
        assert_eq!(redact(line), kept);
        let address = "https://example.com/data?AppID=Launcher&UserID=6c1a%7C9f8e&Next=1";
        let kept = "https://example.com/data?AppID=Launcher&UserID=[hidden]&Next=1";
        assert_eq!(redact(address), kept);
        assert_eq!(redact("EpicAccountId: 9f8e7d"), "EpicAccountId: [hidden]");
    }

    /// Made up, with the header Steam uses.
    const JWT: &str = "eyAidHlwIjogIkpXVCIsICJhbGciOiAiRWREU0EiIH0.eyAiaXNzIjogInN0ZWFtIiB9.c2lnbmF0dXJlLXNpZ25hdHVyZQ";
    const PLAIN: &str = "A1b2C3d4E5f6G7h8";

    #[test]
    fn secrets_disappear_however_they_are_written() {
        let names = [
            "steamToken",
            "refreshToken",
            "accessToken",
            "access_token",
            "REFRESH-TOKEN",
            "token",
            "password",
            "client_secret",
            "steamLoginSecure",
            "steamguard_code",
            "auth_ticket",
        ];
        let forms = [
            "@=$",
            "@: $",
            "@ = '$'",
            r#"{"@":"$","next":1}"#,
            r#"{ "@" : "$" }"#,
            r#"{\"@\":\"$\",\"next\":1}"#,
            r#"{\\\"@\\\":\\\"$\\\"}"#,
            "\t\"@\"\t\t\"$\"",
            "https://example.com/?a=1&@=$&b=2",
            "https%3A%2F%2Fexample.com%2F%3F@%3D$",
            "<@>$</@>",
            "steam.exe -@ $ -silent",
            "0024:fixme:winhttp:send @=$",
            r#""@": ["$", "$"]"#,
        ];
        for name in names {
            for form in forms {
                for secret in [PLAIN, JWT] {
                    let line = form.replace('@', name).replace('$', secret);
                    let clean = redact(&line);
                    assert!(!clean.contains(secret), "{line} -> {clean}");
                    assert!(clean.contains(HIDDEN), "{line} -> {clean}");
                }
            }
        }
    }

    #[test]
    fn what_surrounds_a_secret_is_kept() {
        for (line, clean) in [
            (
                r#"{"user":"bob","refreshToken":"abcdefghij","retry":3}"#,
                r#"{"user":"bob","refreshToken":"[hidden]","retry":3}"#,
            ),
            (
                "GET /?access_token=abcdefghij&appid=329050",
                "GET /?access_token=[hidden]&appid=329050",
            ),
            (
                "steam.exe -login bob hunter2 -silent",
                "steam.exe -login [hidden] -silent",
            ),
            (
                "Authorization: Bearer abc def, more",
                "Authorization: [hidden]",
            ),
            ("got Bearer abcdefghij from x", "got Bearer [hidden] from x"),
            (r#"password="a\"b c" ok"#, r#"password="[hidden]" ok"#),
            ("Set-Cookie: a=b; c=d", "Set-Cookie: [hidden]"),
            ("logged on 76561198000000001 ok", "logged on [hidden] ok"),
            (
                "mot de passe é password: é€ fin",
                "mot de passe é password: [hidden] fin",
            ),
        ] {
            assert_eq!(redact(line), clean);
        }
    }

    #[test]
    fn tokens_without_a_name_are_found() {
        for line in [
            JWT.to_owned(),
            format!("sent {JWT} to the server"),
            format!("76561198000000001%7C%7C{JWT}"),
            // Cut before its first dot.
            JWT[..40].to_owned(),
        ] {
            let clean = redact(&line);
            assert!(!clean.contains("eyA"), "{line} -> {clean}");
        }
    }

    #[test]
    fn diagnostics_are_left_alone() {
        for line in [
            "0024:err:module:import_dll Library MSVCR100.dll (which is needed by L\"C:\\\\g.exe\") not found",
            "0024:fixme:ntdll:NtQuerySystemInformation info_class SYSTEM_PERFORMANCE_INFORMATION",
            "0024:fixme:advapi:NtQueryInformationToken: stub",
            "0024:fixme:advapi:OpenProcessToken 0x1234 0xdeadbeef",
            "info:  DXVK: v3.2.1",
            "KeyJoystickConfigurationManager.SomeLongMethodName.AnotherLongMethodName",
            "render pass: shadow, 765611 draws",
            "login succeeded",
            "",
            "é€𝄞",
        ] {
            assert!(matches!(redact(line), Cow::Borrowed(_)), "{line} -> {}", redact(line));
        }
    }

    #[test]
    fn any_text_is_accepted() {
        // Every pair of awkward characters after a name, then alone.
        let characters = [
            '"', '\'', '\\', '=', ':', '%', '3', 'D', ' ', '[', '<', '-', 'é', '\0',
        ];
        for a in characters {
            for b in characters {
                for c in characters {
                    redact(&format!("token{a}{b}{c}"));
                    redact(&format!("{a}-login{b}{c}"));
                    redact(&format!("{a}password{b}é{c}"));
                }
            }
        }
    }
}

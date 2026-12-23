// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Texts that Windows programs copy, for Android.

use std::io::Read;

/// Android refuses longer ones, about a megabyte in all for a program.
const LONGEST_COPY: u64 = 256 << 10;

/// The whole text of `pipe`, unless it is empty or too long.
pub fn read_copy(pipe: impl Read) -> Option<String> {
    let mut bytes = Vec::new();
    pipe.take(LONGEST_COPY + 1).read_to_end(&mut bytes).ok()?;
    let is_right = !bytes.is_empty() && bytes.len() as u64 <= LONGEST_COPY;
    is_right.then(|| String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_texts_are_copied() {
        assert_eq!(read_copy("Épée".as_bytes()).as_deref(), Some("Épée"));
        assert_eq!(read_copy(&b""[..]), None);
        assert_eq!(read_copy(std::io::repeat(b'a')), None);
        let longest = std::io::repeat(b'a').take(LONGEST_COPY);
        assert_eq!(read_copy(longest).map(|text| text.len()), Some(256 << 10));
    }
}

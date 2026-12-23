// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Words of a text, and how close two texts are.

/// Found in any message: they tell nothing.
const COMMON: [&str; 26] = [
    "error", "errors", "err", "warn", "failed", "failure", "fail", "could", "cannot", "unable",
    "not", "the", "for", "with", "from", "and", "this", "that", "are", "was", "none", "null",
    "status", "code", "les", "des",
];

/// Lower case, without what changes from one run to the next: numbers and addresses.
pub fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= 3)
        .map(str::to_lowercase)
        .filter(|word| !COMMON.contains(&word.as_str()))
        .filter(|word| !is_number(word))
}

/// `c0000005` or `0x7b01`, but not `d3d11`, `face` nor `added`.
fn is_number(word: &str) -> bool {
    let digits = word.strip_prefix("0x").unwrap_or(word);
    digits.bytes().all(|b| b.is_ascii_hexdigit())
        && digits.bytes().any(|b| b.is_ascii_digit())
        && !word.starts_with("d3d")
}

/// Sorted and without repetition, which makes two of them quick to compare.
pub type Sketch = Vec<u32>;

/// Enough to tell errors apart. Limits what is remembered of each.
const LONGEST: usize = 256;

pub fn sketch<'a>(words: impl IntoIterator<Item = &'a String>) -> Sketch {
    let mut sketch: Sketch = words.into_iter().map(|word| hash(word)).collect();
    sketch.sort_unstable();
    sketch.dedup();
    sketch.truncate(LONGEST);
    sketch
}

/// FNV-1a: the same on every version of DirectEC, unlike the one of the standard library.
fn hash(word: &str) -> u32 {
    word.bytes().fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// Share of the words found in both: 1 for the same, 0 for nothing in common.
pub fn likeness(a: &[u32], b: &[u32]) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let common = a
        .iter()
        .filter(|word| b.binary_search(word).is_ok())
        .count();
    common as f32 / (a.len() + b.len() - common) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> Vec<String> {
        words(text).collect()
    }

    #[test]
    fn what_changes_at_each_run_is_left_out() {
        assert_eq!(
            of("err:d3d11:Failed to map 0x7ffe1200 at C0000005, thread 0024"),
            ["d3d11", "map", "thread"]
        );
    }

    #[test]
    fn the_same_error_is_recognised_elsewhere() {
        let first = sketch(&of("Presenter: Failed to create Vulkan swapchain: 12"));
        let again = sketch(&of("Presenter: Failed to create Vulkan swapchain: 9f3"));
        let other = sketch(&of("out of memory for allocation, base 0x0"));
        assert_eq!(likeness(&first, &again), 1.0);
        assert_eq!(likeness(&first, &other), 0.0);
        assert_eq!(likeness(&first, &[]), 0.0);
    }
}

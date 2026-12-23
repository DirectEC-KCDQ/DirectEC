// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Copies windows drawn by the processor.

/// Converts B, G, R, A lines to R, G, B, A. Strides are in bytes.
///
/// Lines missing from either side are left alone. Without `has_alpha`, the
/// fourth byte of the source is undefined and becomes opaque.
pub fn convert(
    source: &[u8],
    source_stride: usize,
    has_alpha: bool,
    target: &mut [u8],
    target_stride: usize,
    width: usize,
) {
    let opaque = if has_alpha { 0 } else { 0xff00_0000 };
    let line = width * 4;
    if line == 0 || source_stride < line || target_stride < line {
        return;
    }
    for (from, to) in source
        .chunks(source_stride)
        .zip(target.chunks_mut(target_stride))
    {
        let (Some(from), Some(to)) = (from.get(..line), to.get_mut(..line)) else {
            return;
        };
        for (from, to) in from.chunks_exact(4).zip(to.chunks_exact_mut(4)) {
            let pixel = u32::from_le_bytes([from[0], from[1], from[2], from[3]]);
            let swapped = (pixel & 0xff00_ff00) | (pixel >> 16 & 0xff) | (pixel & 0xff) << 16;
            to.copy_from_slice(&(swapped | opaque).to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_reordered_and_padding_is_kept() {
        // Two lines of one pixel, followed by padding on both sides.
        let source = [1, 2, 3, 4, 99, 99, 99, 99, 5, 6, 7, 8];
        let mut target = [0; 16];
        convert(&source, 8, true, &mut target, 8, 1);
        assert_eq!(target, [3, 2, 1, 4, 0, 0, 0, 0, 7, 6, 5, 8, 0, 0, 0, 0]);
    }

    #[test]
    fn undefined_alpha_becomes_opaque() {
        let mut target = [0; 4];
        convert(&[1, 2, 3, 0], 4, false, &mut target, 4, 1);
        assert_eq!(target, [3, 2, 1, 255]);
    }

    #[test]
    fn short_buffers_and_strides_are_harmless() {
        let mut target = [0; 4];
        convert(&[1; 8], 4, true, &mut target, 4, 2);
        convert(&[1; 3], 4, true, &mut target, 4, 1);
        convert(&[1; 4], 4, true, &mut target, 4, 0);
        assert_eq!(target, [0; 4]);
    }
}

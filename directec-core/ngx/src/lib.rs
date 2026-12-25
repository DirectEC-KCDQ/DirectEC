// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![cfg_attr(all(windows, panic = "abort"), no_std)]

extern crate alloc;

pub mod frame;
pub mod parameters;

#[cfg(all(windows, panic = "abort"))]
mod windows;

#[cfg(test)]
mod tests {
    fn digest(source: &str) -> u64 {
        let lines = source.lines().filter_map(|line| line.split("//").next());
        let bytes = lines
            .flat_map(str::bytes)
            .filter(|b| !b.is_ascii_whitespace());
        bytes.fold(0xcbf2_9ce4_8422_2325, |all, byte| {
            (all ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    #[test]
    fn the_shaders_were_compiled_from_their_source() {
        let source = include_str!("../shaders/sgsr2.hlsl");
        let compiled = include_str!("../shaders/sgsr2.digest").trim();
        assert_eq!(
            format!("{:016x}", digest(source)),
            compiled,
            "run tools/build_ngx_shaders.sh"
        );
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Speculative store bypass, SSBS on ARM: always allowed to games.
//!
//! A processor may read memory before the writes that precede are finished, and start
//! again if it was wrong. A kernel can forbid it, which protects programs that run code
//! they do not trust, and makes all the others slower.

use libc::{c_int, c_ulong};

// linux/prctl.h
const PR_SET_SPECULATION_CTRL: c_int = 53;
const PR_SPEC_STORE_BYPASS: c_ulong = 0;
const PR_SPEC_ENABLE: c_ulong = 1 << 1;
const PR_SPEC_DISABLE: c_ulong = 1 << 2;

/// Threads and processes started later inherit the choice. Nothing changes where the
/// kernel does not leave it to programs.
pub fn allow(is_allowed: bool) {
    let wanted = if is_allowed {
        PR_SPEC_ENABLE
    } else {
        PR_SPEC_DISABLE
    };
    let zero: c_ulong = 0;
    // SAFETY: this call only takes numbers.
    unsafe {
        libc::prctl(
            PR_SET_SPECULATION_CTRL,
            PR_SPEC_STORE_BYPASS,
            wanted,
            zero,
            zero,
        )
    };
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    const PR_GET_SPECULATION_CTRL: c_int = 52;
    const PR_SPEC_PRCTL: c_int = 1;

    fn state() -> c_int {
        let zero: c_ulong = 0;
        // SAFETY: this call only takes numbers.
        unsafe {
            libc::prctl(
                PR_GET_SPECULATION_CTRL,
                PR_SPEC_STORE_BYPASS,
                zero,
                zero,
                zero,
            )
        }
    }

    #[test]
    fn the_choice_is_applied_and_inherited() {
        std::thread::spawn(|| {
            if state() < 0 || state() & PR_SPEC_PRCTL == 0 {
                eprintln!("this kernel does not leave the choice to programs");
                return;
            }
            for (is_allowed, expected) in [(false, PR_SPEC_DISABLE), (true, PR_SPEC_ENABLE)] {
                allow(is_allowed);
                let inherited = std::thread::spawn(state).join().unwrap();
                for found in [state(), inherited] {
                    assert_ne!(found as c_ulong & expected, 0, "{found}");
                }
            }
        })
        .join()
        .unwrap();
    }
}

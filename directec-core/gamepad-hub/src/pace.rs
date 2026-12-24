// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::protocol::{Pad, SLOTS};
use std::time::{Duration, Instant};

const MOVES: Duration = Duration::from_millis(250);

#[derive(Clone, Copy)]
struct Told {
    buttons: u32,
    is_at_rest: bool,
    at: Instant,
}

pub struct Pace([Option<Told>; SLOTS]);

impl Pace {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self([None; SLOTS])
    }

    pub fn lets(&mut self, slot: usize, pad: &Pad, now: Instant) -> bool {
        let Some(last) = self.0.get_mut(slot) else {
            return false;
        };
        let told = Told {
            buttons: pad.buttons,
            is_at_rest: pad.axes.iter().all(|&axis| axis == 0),
            at: now,
        };
        let is_known = last.is_some_and(|last| {
            last.buttons == told.buttons
                && last.is_at_rest == told.is_at_rest
                && (told.is_at_rest || now.duration_since(last.at) < MOVES)
        });
        if !is_known {
            *last = Some(told);
        }
        !is_known
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(buttons: u32, x: i16) -> Pad {
        let mut pad = Pad {
            buttons,
            ..Pad::default()
        };
        pad.axes[0] = x;
        pad
    }

    #[test]
    fn no_press_is_lost_and_moves_do_not_fill_the_file() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut pace = Pace::new();
        assert!(pace.lets(0, &pad(0, 0), at(0)));
        assert!(!pace.lets(0, &pad(0, 0), at(900)));
        assert!(pace.lets(0, &pad(0, 40), at(901)));
        let moves = (0..1000).filter(|ms| pace.lets(0, &pad(0, 41), at(902 + ms)));
        assert_eq!(moves.count(), 4);
        assert!(pace.lets(0, &pad(1, 41), at(1903)));
        assert!(pace.lets(0, &pad(0, 41), at(1904)));
        assert!(pace.lets(0, &pad(0, 0), at(1905)));
        assert!(pace.lets(1, &pad(0, 0), at(1905)));
        assert!(!pace.lets(SLOTS, &pad(1, 0), at(1905)));
    }
}

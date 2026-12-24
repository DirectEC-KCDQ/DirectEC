// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::Result;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const LATE: u32 = 3;
const NOT_LATE: Duration = Duration::from_millis(250);
const LOOK_EVERY: Duration = Duration::from_millis(50);

#[derive(Debug, Default)]
struct Pieces {
    count: usize,
    next: usize,
    running: Vec<Running>,
    placed: u32,
    time: Duration,
}

#[derive(Debug)]
struct Running {
    at: usize,
    since: Instant,
    is_again: bool,
}

#[derive(Debug)]
pub struct Turn {
    pub at: usize,
    pub is_again: bool,
    since: Instant,
}

#[derive(Debug)]
pub struct Queue {
    pieces: Mutex<Pieces>,
    asks_again: bool,
}

impl Queue {
    pub fn new(pieces: usize, asks_again: bool) -> Self {
        Self {
            pieces: Mutex::new(Pieces {
                count: pieces,
                ..Pieces::default()
            }),
            asks_again,
        }
    }

    fn pieces(&self) -> std::sync::MutexGuard<'_, Pieces> {
        self.pieces.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn next(&self, go_on: &dyn Fn() -> Result<()>) -> Result<Option<Turn>> {
        loop {
            go_on()?;
            {
                let mut pieces = self.pieces();
                if let Some(turn) = pieces.take(self.asks_again) {
                    return Ok(Some(turn));
                }
                if !self.asks_again || pieces.is_over() {
                    return Ok(None);
                }
            }
            std::thread::sleep(LOOK_EVERY);
        }
    }

    pub fn placed(&self, turn: &Turn) -> bool {
        let pieces = &mut *self.pieces();
        let Some(place) = pieces.running.iter().position(|piece| piece.at == turn.at) else {
            return false;
        };
        pieces.running.swap_remove(place);
        pieces.placed += 1;
        pieces.time += turn.since.elapsed();
        true
    }

    pub fn is_placed(&self, at: usize) -> bool {
        self.pieces().running.iter().all(|piece| piece.at != at)
    }

    pub fn is_empty(&self) -> bool {
        self.pieces().is_over()
    }
}

impl Pieces {
    fn is_over(&self) -> bool {
        self.next == self.count && self.running.is_empty()
    }

    fn take(&mut self, asks_again: bool) -> Option<Turn> {
        let since = Instant::now();
        if self.next < self.count {
            let at = self.next;
            self.next += 1;
            self.running.push(Running {
                at,
                since,
                is_again: false,
            });
            return Some(Turn {
                at,
                is_again: false,
                since,
            });
        }
        let late = (LATE * self.time.checked_div(self.placed)?).max(NOT_LATE);
        let piece = (self.running.iter_mut())
            .find(|piece| !piece.is_again && piece.since.elapsed() > late)
            .filter(|_| asks_again)?;
        piece.is_again = true;
        Some(Turn {
            at: piece.at,
            is_again: true,
            since,
        })
    }
}

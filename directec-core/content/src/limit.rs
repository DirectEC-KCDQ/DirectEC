// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Progress, Result};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

pub struct Limit {
    bytes_per_second: Option<u64>,
    free_at: Mutex<Instant>,
}

impl Limit {
    pub fn new(bytes_per_second: Option<u64>) -> Self {
        Self {
            bytes_per_second: bytes_per_second.filter(|limit| *limit > 0),
            free_at: Mutex::new(Instant::now()),
        }
    }

    pub fn take(&self, bytes: u64, progress: &Progress) -> Result<()> {
        let Some(limit) = self.bytes_per_second else {
            return progress.go_on();
        };
        let start = {
            let mut free_at = self.free_at.lock().unwrap_or_else(PoisonError::into_inner);
            let start = (*free_at).max(Instant::now());
            *free_at = start + Duration::from_secs_f64(bytes as f64 / limit as f64);
            start
        };
        loop {
            progress.go_on()?;
            let left = start.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            std::thread::sleep(left.min(Duration::from_millis(100)));
        }
    }
}

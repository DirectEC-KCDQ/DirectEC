// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{is_on, tell, Value};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const LONGEST: usize = 64;
const PERIOD: Duration = Duration::from_millis(250);

pub struct Series<const N: usize> {
    kind: &'static str,
    names: [&'static str; N],
    waiting: Vec<[i64; N]>,
    since: Instant,
}

impl<const N: usize> Series<N> {
    pub fn new(kind: &'static str, names: [&'static str; N]) -> Self {
        Self {
            kind,
            names,
            waiting: Vec::new(),
            since: Instant::now(),
        }
    }

    pub fn push(&mut self, values: [i64; N]) {
        if !is_on() {
            return;
        }
        if self.waiting.is_empty() {
            self.since = Instant::now();
        }
        self.waiting.push(values);
        if self.waiting.len() >= LONGEST || self.since.elapsed() >= PERIOD {
            self.flush();
        }
    }

    fn flush(&mut self) {
        if self.waiting.is_empty() {
            return;
        }
        let mut columns = Vec::with_capacity(N);
        for column in 0..N {
            let mut text = String::from("[");
            for (at, values) in self.waiting.iter().enumerate() {
                let comma = if at > 0 { "," } else { "" };
                let _ = write!(text, "{comma}{}", values[column]);
            }
            text.push(']');
            columns.push(text);
        }
        self.waiting.clear();
        let fields: Vec<_> = (self.names.iter().zip(&columns))
            .map(|(name, column)| (*name, Value::Raw(column)))
            .collect();
        crate::__tell(self.kind, &fields);
    }
}

impl<const N: usize> Drop for Series<N> {
    fn drop(&mut self) {
        if is_on() {
            self.flush();
        }
    }
}

#[derive(Default)]
pub struct Meter {
    calls: AtomicU64,
    nanos: AtomicU64,
    worst: AtomicU64,
}

impl Meter {
    pub const fn new() -> Self {
        Self {
            calls: AtomicU64::new(0),
            nanos: AtomicU64::new(0),
            worst: AtomicU64::new(0),
        }
    }

    pub fn measure<T>(&self, call: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let result = call();
        let nanos = start.elapsed().as_nanos() as u64;
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.nanos.fetch_add(nanos, Ordering::Relaxed);
        self.worst.fetch_max(nanos, Ordering::Relaxed);
        result
    }

    pub fn report(&self, name: &str) {
        let calls = self.calls.swap(0, Ordering::Relaxed);
        let nanos = self.nanos.swap(0, Ordering::Relaxed);
        let worst = self.worst.swap(0, Ordering::Relaxed);
        if calls > 0 {
            tell!(
                "calls",
                of = name,
                count = calls,
                us = nanos / 1000,
                worst_us = worst / 1000
            );
        }
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Direct Debug.
//!
//! Wine writes its diagnostics to standard error. A game can emit tens of
//! thousands of lines per second, and a reader that falls behind blocks the
//! game on a full pipe. This crate drains the pipe with bounded memory:
//! repeated lines are folded into a counter, old events are overwritten, and
//! only the raw bytes that fit in the size budget reach the log file.
//!
//! [`diagnosis`] turns the events that matter into advice for the player.

#![forbid(unsafe_code)]

mod diagnosis;
mod parser;

pub use diagnosis::{Action, Finding, Severity};
pub use parser::{parse_line, Level, Line, Source};

use serde::Serialize;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

/// How much Wine should say. Values are passed verbatim in `WINEDEBUG`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verbosity {
    /// Nothing but crashes. No measurable cost.
    Silent,
    /// Errors and missing modules: enough for every diagnosis in this crate.
    Essential,
    /// Adds exceptions and module loads.
    Detailed,
}

impl Verbosity {
    pub fn winedebug(self) -> &'static str {
        match self {
            Self::Silent => "-all",
            Self::Essential => "-all,err+all,warn+module",
            Self::Detailed => "-all,err+all,warn+module,fixme+all,+seh,+loaddll,+timestamp,+pid",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    /// Position in the stream; gaps mean that events were overwritten.
    pub seq: u64,
    /// Milliseconds since capture started.
    pub at_ms: u64,
    pub level: Level,
    pub source: Source,
    pub thread: Option<u32>,
    pub channel: String,
    pub text: String,
    /// Consecutive or nearby occurrences folded into this event.
    pub repeats: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub lines: u64,
    pub bytes: u64,
    pub errors: u64,
    pub folded: u64,
    pub overwritten: u64,
}

struct State {
    events: VecDeque<Event>,
    findings: Vec<Finding>,
    totals: Totals,
    next_seq: u64,
    log: Option<BoundedLog>,
}

struct BoundedLog {
    file: Box<dyn Write + Send>,
    remaining: u64,
}

impl BoundedLog {
    fn write(&mut self, line: &[u8]) {
        let len = line.len() as u64;
        if self.remaining < len {
            if self.remaining > 0 {
                // Losing the notice is harmless, the log is best effort.
                let _ = self.file.write_all(b"[DirectEC] log size limit reached\n");
                self.remaining = 0;
            }
            return;
        }
        if self.file.write_all(line).is_ok() {
            self.remaining -= len;
        } else {
            self.remaining = 0;
        }
    }
}

/// Shared, thread-safe capture buffer.
#[derive(Clone)]
pub struct Capture {
    state: Arc<Mutex<State>>,
    capacity: usize,
    started: Instant,
}

impl Capture {
    /// Number of recent events compared when folding repetitions. Interleaved
    /// threads often alternate between two or three identical messages.
    const FOLD_WINDOW: usize = 8;
    const MAX_LINE: usize = 4096;

    pub fn new(capacity: usize) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                events: VecDeque::with_capacity(capacity),
                findings: Vec::new(),
                totals: Totals::default(),
                next_seq: 1,
                log: None,
            })),
            capacity: capacity.max(1),
            started: Instant::now(),
        }
    }

    /// Also writes raw lines to `file`, up to `max_bytes`.
    pub fn with_log(self, file: impl Write + Send + 'static, max_bytes: u64) -> Self {
        self.lock().log = Some(BoundedLog {
            file: Box::new(file),
            remaining: max_bytes,
        });
        self
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic while holding the lock cannot leave broken invariants here.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Drains `input` until end of file. Run it on its own thread.
    pub fn pump(&self, input: impl Read) -> std::io::Result<()> {
        let mut reader = BufReader::with_capacity(64 * 1024, input);
        let mut raw = Vec::with_capacity(512);
        loop {
            raw.clear();
            // `take` bounds memory if a program writes without line breaks.
            let n = (&mut reader)
                .take(Self::MAX_LINE as u64)
                .read_until(b'\n', &mut raw)?;
            if n == 0 {
                return Ok(());
            }
            self.push(&raw);
        }
    }

    pub fn push(&self, raw: &[u8]) {
        let at_ms = self.started.elapsed().as_millis() as u64;
        let text = String::from_utf8_lossy(raw);
        let line = parse_line(text.trim_end_matches(['\r', '\n']));

        let mut state = self.lock();
        state.totals.lines += 1;
        state.totals.bytes += raw.len() as u64;
        if let Some(log) = &mut state.log {
            log.write(raw);
        }
        if line.text.is_empty() {
            return;
        }
        if line.level == Level::Error {
            state.totals.errors += 1;
        }
        if let Some(finding) = diagnosis::diagnose(&line) {
            match state.findings.iter_mut().find(|f| f.id == finding.id) {
                Some(known) => known.occurrences += 1,
                None => state.findings.push(finding),
            }
        }
        let folded = state
            .events
            .iter_mut()
            .rev()
            .take(Self::FOLD_WINDOW)
            .find(|e| e.level == line.level && e.channel == line.channel && e.text == line.text);
        if let Some(event) = folded {
            event.repeats += 1;
            state.totals.folded += 1;
            return;
        }
        if state.events.len() == self.capacity {
            state.events.pop_front();
            state.totals.overwritten += 1;
        }
        let seq = state.next_seq;
        state.next_seq += 1;
        state.events.push_back(Event {
            seq,
            at_ms,
            level: line.level,
            source: line.source,
            thread: line.thread,
            channel: line.channel.to_owned(),
            text: line.text.to_owned(),
            repeats: 1,
        });
    }

    /// Events newer than `after`, at most `limit`, oldest first.
    pub fn events_after(&self, after: u64, limit: usize) -> Vec<Event> {
        let state = self.lock();
        let start = state.events.partition_point(|e| e.seq <= after);
        state
            .events
            .iter()
            .skip(start)
            .take(limit)
            .cloned()
            .collect()
    }

    /// Findings, most severe first.
    pub fn findings(&self) -> Vec<Finding> {
        let mut findings = self.lock().findings.clone();
        findings.sort_by_key(|f| std::cmp::Reverse(f.severity));
        findings
    }

    pub fn totals(&self) -> Totals {
        self.lock().totals
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flood_is_folded_and_memory_stays_bounded() {
        let capture = Capture::new(100);
        let mut input = Vec::new();
        for i in 0..50_000 {
            input.extend_from_slice(b"0024:fixme:d3d9:stub called\n");
            if i % 100 == 0 {
                input.extend_from_slice(format!("0024:err:ole:failure {i}\n").as_bytes());
            }
        }
        capture.pump(&input[..]).unwrap();
        let totals = capture.totals();
        assert_eq!(totals.lines, 50_500);
        assert_eq!(totals.errors, 500);
        assert!(totals.folded > 49_000);
        assert!(capture.events_after(0, usize::MAX).len() <= 100);
    }

    #[test]
    fn a_line_without_end_does_not_grow_memory() {
        let capture = Capture::new(10);
        capture.pump(&vec![b'x'; 1 << 20][..]).unwrap();
        let events = capture.events_after(0, 10);
        assert!(events.iter().all(|e| e.text.len() <= Capture::MAX_LINE));
        assert_eq!(capture.totals().bytes, 1 << 20);
    }

    #[test]
    fn readers_resume_where_they_stopped() {
        let capture = Capture::new(10);
        for i in 0..5 {
            capture.push(format!("line {i}").as_bytes());
        }
        let first = capture.events_after(0, 3);
        assert_eq!(first.len(), 3);
        let rest = capture.events_after(first[2].seq, 10);
        assert_eq!(rest.len(), 2);
        assert_eq!(rest[1].text, "line 4");
    }

    #[test]
    fn the_log_file_respects_its_budget() {
        #[derive(Clone, Default)]
        struct Shared(Arc<Mutex<Vec<u8>>>);
        impl Write for Shared {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let sink = Shared::default();
        let capture = Capture::new(10).with_log(sink.clone(), 100);
        for i in 0..1000 {
            capture.push(format!("message number {i}\n").as_bytes());
        }
        assert!(sink.0.lock().unwrap().len() < 160);
    }

    #[test]
    fn findings_are_unique_and_sorted() {
        let capture = Capture::new(10);
        let missing =
            br#"0024:err:module:import_dll Library MSVCR100.dll (which is needed by L"C:\\g.exe") not found"#;
        capture.push(missing);
        capture.push(missing);
        capture.push(b"wine: Unhandled page fault on read access to 0000 at address 7B01 (thread 0024), starting debugger...");
        let findings = capture.findings();
        assert_eq!(findings.len(), 2);
        assert!(findings[0].severity >= findings[1].severity);
        assert!(findings.iter().any(|f| f.occurrences == 2));
    }
}

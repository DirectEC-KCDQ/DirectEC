// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![forbid(unsafe_code)]

mod diagnosis;
mod parser;
mod redact;

pub use diagnosis::{module_of, Action, Finding, Severity, Watcher, PHASE, RUNNING};
pub use parser::{parse_line, Level, Line, Source};
pub use redact::redact;

use serde::Serialize;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const SURVIVED: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verbosity {
    Silent,
    Essential,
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
    pub seq: u64,
    pub at_ms: u64,
    pub level: Level,
    pub source: Source,
    pub thread: Option<u32>,
    pub channel: String,
    pub text: String,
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
    watcher: Watcher,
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

#[derive(Clone)]
pub struct Capture {
    state: Arc<Mutex<State>>,
    capacity: usize,
    started: Instant,
}

impl Capture {
    const FOLD_WINDOW: usize = 8;
    const MAX_LINE: usize = 4096;

    pub fn new(capacity: usize) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                events: VecDeque::with_capacity(capacity),
                watcher: Watcher::default(),
                findings: Vec::new(),
                totals: Totals::default(),
                next_seq: 1,
                log: None,
            })),
            capacity: capacity.max(1),
            started: Instant::now(),
        }
    }

    pub fn with_log(self, file: impl Write + Send + 'static, max_bytes: u64) -> Self {
        self.lock().log = Some(BoundedLog {
            file: Box::new(file),
            remaining: max_bytes,
        });
        self
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn pump(&self, input: impl Read) -> std::io::Result<()> {
        let mut reader = BufReader::with_capacity(64 * 1024, input);
        let mut raw = Vec::with_capacity(512);
        loop {
            raw.clear();
            let n = (&mut reader)
                .take(Self::MAX_LINE as u64)
                .read_until(b'\n', &mut raw)?;
            if n == 0 {
                return Ok(());
            }
            self.push(&raw);
            if n == Self::MAX_LINE && !raw.ends_with(b"\n") {
                self.skip_line(&mut reader)?;
            }
        }
    }

    fn skip_line(&self, reader: &mut impl BufRead) -> std::io::Result<()> {
        loop {
            let buffer = reader.fill_buf()?;
            let end = buffer.iter().position(|&b| b == b'\n');
            let n = end.map_or(buffer.len(), |end| end + 1);
            reader.consume(n);
            self.lock().totals.bytes += n as u64;
            if n == 0 || end.is_some() {
                return Ok(());
            }
        }
    }

    pub fn push(&self, raw: &[u8]) {
        let at_ms = self.started.elapsed().as_millis() as u64;
        let visible: Vec<u8> = raw.iter().copied().filter(|&b| b != 0).collect();
        let text = String::from_utf8_lossy(&visible);
        let text = redact(text.trim_end_matches(['\r', '\n']));
        #[cfg(unix)]
        directec_flux::tell!("log", line = &*text);
        let line = parse_line(&text);

        let mut state = self.lock();
        state.totals.lines += 1;
        state.totals.bytes += raw.len() as u64;
        if let Some(log) = &mut state.log {
            log.write(format!("{text}\n").as_bytes());
        }
        if line.text.is_empty() {
            return;
        }
        if line.level == Level::Error {
            state.totals.errors += 1;
        }
        if let Some(finding) = state.watcher.examine(&line) {
            match state.findings.iter_mut().find(|f| f.id == finding.id) {
                Some(known) => {
                    let occurrences = known.occurrences + 1;
                    let severity = known.severity.max(finding.severity);
                    let program = finding.program.or(known.program.take());
                    *known = Finding {
                        severity,
                        occurrences,
                        program,
                        at_ms,
                        ..finding
                    };
                }
                None => state.findings.push(Finding { at_ms, ..finding }),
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

    pub fn findings(&self) -> Vec<Finding> {
        self.findings_after(self.started.elapsed())
    }

    fn findings_after(&self, elapsed: Duration) -> Vec<Finding> {
        let mut findings = self.lock().findings.clone();
        for finding in &mut findings {
            let age = elapsed.saturating_sub(Duration::from_millis(finding.at_ms));
            let is_one_program = finding.id == "crash"
                || finding.id == "illegal-instruction"
                || finding.id.starts_with("missing-");
            if is_one_program && age > SURVIVED {
                finding.severity = finding.severity.min(Severity::Degraded);
            }
        }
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

    #[test]
    fn secrets_reach_neither_the_file_nor_the_screen() {
        const SECRET: &str = "A1b2C3d4E5f6G7h8";
        let named = format!("0024:err:steam:login refreshToken={SECRET}\n");
        let wide: Vec<u8> = named.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let cut_value = format!("{}token={SECRET}\n", " ".repeat(Capture::MAX_LINE - 15));
        let cut_name = format!("{}token={SECRET}\n", " ".repeat(Capture::MAX_LINE - 3));
        for input in [
            named.clone().into_bytes(),
            wide,
            cut_value.into_bytes(),
            cut_name.into_bytes(),
        ] {
            let sink = Shared::default();
            let capture = Capture::new(10).with_log(sink.clone(), 1 << 20);
            capture.pump(&input[..]).unwrap();
            capture.push(b"next");
            let file = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
            let events = format!("{:?}", capture.events_after(0, 10));
            for kept in [&file, &events] {
                assert!(kept.contains("next"));
                assert!(!kept.contains(&SECRET[..8]), "{kept}");
                assert!(!kept.contains(&SECRET[8..]), "{kept}");
            }
        }
    }

    #[test]
    fn the_log_file_respects_its_budget() {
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

    #[test]
    fn a_game_that_goes_on_did_not_fall() {
        let capture = Capture::new(10);
        capture.push(b"wine: Unhandled page fault on read access to 0000 at address 7B01 (thread 0024), starting debugger...");
        capture
            .push(b"err:   DxvkSubmissionQueue: Command submission failed: VK_ERROR_DEVICE_LOST");
        let severity = |seconds| {
            let findings = capture.findings_after(Duration::from_secs(seconds));
            let of = |id: &str| findings.iter().find(|f| f.id == id).unwrap().severity;
            (of("crash"), of("device-lost"))
        };
        assert_eq!(severity(100), (Severity::Fatal, Severity::Fatal));
        assert_eq!(severity(200), (Severity::Degraded, Severity::Fatal));
    }
}

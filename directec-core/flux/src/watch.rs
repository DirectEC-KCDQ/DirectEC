// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{is_on, tell, Value};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const PERIOD: Duration = Duration::from_millis(500);
const LEAST_SHARE: u64 = 1;
const PROCESSORS: &str = "/sys/devices/system/cpu/cpufreq";
const ZONES: &str = "/sys/class/thermal";
const GRAPHICS: &str = "/sys/class/kgsl/kgsl-3d0/gpubusy";

pub struct Watch {
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    pub fn start(processes: impl Fn() -> Vec<i32> + Send + 'static) -> Self {
        let (stop, stopped) = channel();
        let thread = std::thread::Builder::new()
            .name("directec-watch".into())
            .spawn(move || {
                let mut watched = Watched::new();
                while stopped.recv_timeout(PERIOD) == Err(RecvTimeoutError::Timeout) && is_on() {
                    watched.look(&processes());
                }
            });
        Self {
            stop: Some(stop),
            thread: thread.ok(),
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Thread {
    name: String,
    state: char,
    used: u64,
    nice: i64,
    processor: u64,
}

fn parse(stat: &str) -> Option<Thread> {
    let (before, after) = stat.rsplit_once(')')?;
    let fields: Vec<&str> = after.split_ascii_whitespace().collect();
    let number = |at: usize| fields.get(at)?.parse::<u64>().ok();
    Some(Thread {
        name: before.split_once('(')?.1.to_owned(),
        state: fields.first()?.chars().next()?,
        used: number(11)? + number(12)?,
        nice: fields.get(16)?.parse().ok()?,
        processor: number(36)?,
    })
}

struct Watched {
    used: HashMap<(i32, i32), u64>,
    waited: HashMap<(i32, i32), u64>,
    looked: Instant,
    zones: Vec<(String, PathBuf)>,
    clocks: Vec<(String, PathBuf)>,
}

fn children(folder: &str, prefix: &str) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut paths: Vec<_> = (entries.map(|entry| entry.path()))
        .filter(|path| {
            (path.file_name().and_then(|name| name.to_str()))
                .is_some_and(|name| name.starts_with(prefix))
        })
        .collect();
    paths.sort_unstable();
    paths
}

fn number(path: &Path) -> Option<i64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn member(object: &mut String, name: &str, value: impl std::fmt::Display) {
    let comma = if object.len() > 1 { "," } else { "" };
    let name = name.replace(['"', '\\'], "");
    let _ = write!(object, "{comma}\"{name}\":{value}");
}

impl Watched {
    fn new() -> Self {
        let zones = (children(ZONES, "thermal_zone").into_iter())
            .filter_map(|zone| {
                let kind = fs::read_to_string(zone.join("type")).ok()?;
                let kind = kind.trim().to_owned();
                let is_useful = ["cpu", "gpu", "skin", "battery", "ddr", "shell", "xo"]
                    .iter()
                    .any(|part| kind.to_ascii_lowercase().contains(part));
                is_useful.then(|| (kind, zone.join("temp")))
            })
            .collect();
        let clocks = (children(PROCESSORS, "policy").into_iter())
            .filter_map(|policy| {
                let name = policy.file_name()?.to_str()?.replace("policy", "cpu");
                Some((name, policy.join("scaling_cur_freq")))
            })
            .collect();
        Self {
            used: HashMap::new(),
            waited: HashMap::new(),
            looked: Instant::now(),
            zones,
            clocks,
        }
    }

    fn look(&mut self, processes: &[i32]) {
        let elapsed = self.looked.elapsed();
        self.looked = Instant::now();
        let mut used = HashMap::new();
        let mut waited = HashMap::new();
        let mut threads = String::from("[");
        for &process in processes {
            for (id, thread) in threads_of(process) {
                let before = self.used.get(&(process, id)).copied();
                used.insert((process, id), thread.used);
                let share = share(before.unwrap_or(thread.used), thread.used, elapsed);
                if share < LEAST_SHARE {
                    continue;
                }
                let queue = fs::read_to_string(format!("/proc/{process}/task/{id}/schedstat"))
                    .ok()
                    .and_then(|times| waiting(&times))
                    .unwrap_or(0);
                waited.insert((process, id), queue);
                let former = self.waited.get(&(process, id)).copied().unwrap_or(queue);
                let starved =
                    u128::from(queue.saturating_sub(former)) * 100 / elapsed.as_nanos().max(1);
                let comma = if threads.len() > 1 { "," } else { "" };
                let _ = write!(
                    threads,
                    "{comma}[{process},{id},\"{}\",{share},{},\"{}\",{},{starved}]",
                    thread.name.replace(['"', '\\'], ""),
                    thread.processor,
                    thread.state,
                    thread.nice
                );
            }
        }
        threads.push(']');
        self.used = used;
        self.waited = waited;
        tell!("threads", all = Value::Raw(&threads));
        self.machine(processes);
    }

    fn machine(&self, processes: &[i32]) {
        let mut clocks = String::from("{");
        for (name, path) in &self.clocks {
            if let Some(khz) = number(path) {
                member(&mut clocks, name, khz / 1000);
            }
        }
        clocks.push('}');
        let mut heat = String::from("{");
        for (kind, path) in &self.zones {
            if let Some(degrees) = number(path).filter(|heat| (1..200_000).contains(heat)) {
                member(
                    &mut heat,
                    kind,
                    format_args!("{:.1}", degrees as f64 / 1000.0),
                );
            }
        }
        heat.push('}');
        let memory: i64 = (processes.iter())
            .filter_map(|id| fs::read_to_string(format!("/proc/{id}/status")).ok())
            .filter_map(|status| kilobytes(&status, "RssAnon:"))
            .sum();
        let left = fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|about| kilobytes(&about, "MemAvailable:"))
            .unwrap_or(0);
        tell!(
            "machine",
            mhz = Value::Raw(&clocks),
            heat = Value::Raw(&heat),
            gpu = busy(&fs::read_to_string(GRAPHICS).unwrap_or_default()).unwrap_or(-1),
            memory_mb = memory / 1024,
            left_mb = left / 1024,
        );
    }
}

fn busy(text: &str) -> Option<i64> {
    let mut numbers = text.split_ascii_whitespace().map(str::parse::<i64>);
    let (busy, total) = (numbers.next()?.ok()?, numbers.next()?.ok()?);
    (total > 0).then(|| busy * 100 / total)
}

fn waiting(times: &str) -> Option<u64> {
    times.split_ascii_whitespace().nth(1)?.parse().ok()
}

fn kilobytes(text: &str, name: &str) -> Option<i64> {
    let line = text.lines().find_map(|line| line.strip_prefix(name))?;
    line.trim().strip_suffix("kB")?.trim().parse().ok()
}

fn share(before: u64, after: u64, elapsed: Duration) -> u64 {
    let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as u64;
    let elapsed = (elapsed.as_millis() as u64).max(1);
    after.saturating_sub(before) * 1000 * 100 / ticks / elapsed
}

fn threads_of(process: i32) -> Vec<(i32, Thread)> {
    let entries = fs::read_dir(format!("/proc/{process}/task"));
    (entries.into_iter().flatten().flatten())
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.parse().ok()?;
            let stat = fs::read(entry.path().join("stat")).ok()?;
            Some((id, parse(&String::from_utf8_lossy(&stat))?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_is_read_from_what_the_system_says() {
        let stat = "24182 (dxvk (cs)) S 1 2 3 4 5 6 7 8 9 10 700 80 0 0 20 -10 51 0 99 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 17 6 0 0";
        let thread = parse(stat).unwrap();
        assert_eq!(thread.name, "dxvk (cs)");
        assert_eq!((thread.state, thread.used), ('S', 780));
        assert_eq!((thread.nice, thread.processor), (-10, 6));
        assert_eq!(parse("nothing"), None);
        assert_eq!(waiting("2631093 2302711 18\n"), Some(2_302_711));
        assert_eq!(waiting(""), None);
    }

    #[test]
    fn a_share_is_that_of_one_processor() {
        let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as u64;
        assert_eq!(
            share(ticks, ticks + ticks / 4, Duration::from_millis(500)),
            50
        );
        assert_eq!(share(5, 0, Duration::ZERO), 0);
    }

    #[test]
    fn the_graphics_processor_may_keep_its_load_to_itself() {
        assert_eq!(busy(" 250000 1000000\n"), Some(25));
        assert_eq!(busy("0 0"), None);
        assert_eq!(busy(""), None);
    }

    #[test]
    fn this_very_process_has_threads() {
        let own = threads_of(std::process::id() as i32);
        assert!(own.iter().any(|(_, thread)| !thread.name.is_empty()));
    }
}

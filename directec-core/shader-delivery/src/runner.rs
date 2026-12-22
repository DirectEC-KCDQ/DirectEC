// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Compiles the recipes of a game before it starts.
//!
//! The driver works in another process, `directec-replay`: whatever a pipeline does to it,
//! only this process ends, and it is started again without that pipeline.

use crate::foz::Key;
use crate::library::{Stack, State};
use crate::recipes::Collection;
use crate::{Error, Result};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How often the player may stop the work.
const TICK: Duration = Duration::from_millis(100);
/// How often what was done is saved.
const SAVE: Duration = Duration::from_secs(5);
/// A driver that crashes more often is left alone.
const MOST_CRASHES: usize = 10;
/// The phone may have stopped with the driver: this is not tried a third time.
const MOST_INTERRUPTIONS: u32 = 2;

pub struct Runner<'a> {
    pub program: &'a Path,
    /// Before the name of the job.
    pub arguments: &'a [String],
    /// Those of the game, so that it finds what is compiled here.
    pub environment: &'a BTreeMap<String, String>,
    /// Where the job is written.
    pub folder: &'a Path,
    /// Names the driver and its version.
    pub driver: &'a str,
    pub threads: usize,
    /// Name of the process of the game, unless a session already told it.
    pub process: &'a str,
    /// A driver that needs longer for one pipeline is considered lost.
    pub patience: Duration,
}

pub trait Observer {
    fn is_cancelled(&self) -> bool;
    fn progress(&self, done: usize, total: usize);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Complete,
    Cancelled,
    /// Too many crashes, now or before.
    Unstable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Begin(usize, usize),
    End(usize, usize, Outcome),
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Compiled,
    Refused,
}

enum Exit {
    Done,
    Cancelled,
    /// With what the driver was working on.
    Lost(Vec<Key>),
}

fn parse(line: &str) -> Option<Event> {
    let mut words = line.split_ascii_whitespace();
    let event = words.next()?;
    if event == "done" {
        return Some(Event::Done);
    }
    let thread = words.next()?.parse().ok()?;
    let index = words.next()?.parse().ok()?;
    match event {
        "begin" => Some(Event::Begin(thread, index)),
        "end" => Some(Event::End(
            thread,
            index,
            match words.next()? {
                "compiled" => Outcome::Compiled,
                _ => Outcome::Refused,
            },
        )),
        _ => None,
    }
}

/// Never survives this structure.
struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Work<'a, O> {
    observer: &'a O,
    stack: &'a Stack,
    state: State,
    saved: Instant,
    done: usize,
    total: usize,
}

impl<O: Observer> Work<'_, O> {
    fn finish(&mut self, key: Key, outcome: Outcome) -> Result<()> {
        match outcome {
            Outcome::Compiled => self.state.compiled.insert(key),
            Outcome::Refused => self.state.refused.insert(key),
        };
        self.advance()
    }

    fn block(&mut self, key: Key) -> Result<()> {
        self.state.blocked.insert(key);
        self.advance()
    }

    fn advance(&mut self) -> Result<()> {
        self.done += 1;
        self.observer.progress(self.done, self.total);
        if self.saved.elapsed() > SAVE {
            self.saved = Instant::now();
            self.stack.save(&self.state)?;
        }
        Ok(())
    }
}

impl Runner<'_> {
    /// Compiles what this driver did not compile yet.
    pub fn prepare(&self, stack: &Stack, observer: &impl Observer) -> Result<Ending> {
        let archives = stack.archives()?;
        let mut collection = Collection::open(&archives)?;
        let mut state = stack.state(self.driver);
        let wanted: Vec<Key> = (collection.pipelines().iter())
            .filter(|key| !state.is_known(key))
            .copied()
            .collect();
        if wanted.is_empty() {
            return Ok(Ending::Complete);
        }
        if state.interrupted >= MOST_INTERRUPTIONS {
            return Ok(Ending::Unstable);
        }
        state.interrupted += 1;
        stack.save(&state)?;
        let mut work = Work {
            observer,
            stack,
            state,
            saved: Instant::now(),
            done: 0,
            total: wanted.len(),
        };
        observer.progress(0, work.total);
        // Devices are created as each program did.
        let applications = collection.applications();
        let mut groups: Vec<(Option<Key>, Vec<Key>)> = Vec::new();
        for key in wanted {
            let application = applications.get(&key).map(|(application, _)| *application);
            match groups.iter_mut().find(|(other, _)| *other == application) {
                Some((_, keys)) => keys.push(key),
                None => groups.push((application, vec![key])),
            }
        }
        let program = stack.device().map(|device| device.program);
        let program = program
            .filter(|program| !program.is_empty())
            .unwrap_or_else(|| self.process.into());
        let ending = self.compile(&program, &archives, groups, &mut work);
        work.state.interrupted = 0;
        stack.save(&work.state)?;
        ending
    }

    fn compile(
        &self,
        program: &str,
        archives: &[PathBuf],
        groups: Vec<(Option<Key>, Vec<Key>)>,
        work: &mut Work<'_, impl Observer>,
    ) -> Result<Ending> {
        let mut crashes = 0;
        for (application, mut keys) in groups {
            // Those a crash may come from are tried again one by one.
            let mut suspects: Vec<Key> = Vec::new();
            while !keys.is_empty() {
                let is_careful = !suspects.is_empty();
                let (batch, threads) = if is_careful {
                    (&suspects, 1)
                } else {
                    (&keys, self.threads)
                };
                let mut job = String::new();
                for line in program.lines().take(1) {
                    let _ = writeln!(job, "program {line}");
                }
                let _ = writeln!(job, "threads {threads}");
                for archive in archives {
                    let _ = writeln!(job, "archive {}", archive.display());
                }
                if let Some(application) = application {
                    let _ = writeln!(job, "application {:016x}", application.hash);
                }
                for key in batch {
                    let _ = writeln!(job, "pipeline {key}");
                }
                let exit = self.run(&job, batch, work)?;
                let mut in_progress = match exit {
                    Exit::Done => Vec::new(),
                    Exit::Cancelled => return Ok(Ending::Cancelled),
                    Exit::Lost(keys) => {
                        crashes += 1;
                        keys
                    }
                };
                if is_careful || in_progress.len() == 1 {
                    for key in in_progress.drain(..) {
                        work.block(key)?;
                    }
                }
                keys.retain(|key| !work.state.is_known(key));
                suspects.retain(|key| !work.state.is_known(key));
                if suspects.is_empty() {
                    suspects = in_progress;
                }
                if crashes >= MOST_CRASHES {
                    return Ok(Ending::Unstable);
                }
            }
        }
        Ok(Ending::Complete)
    }

    /// Runs the program once. An error means that it did not even begin.
    fn run(&self, job: &str, keys: &[Key], work: &mut Work<'_, impl Observer>) -> Result<Exit> {
        let path = self.folder.join("shaders.job");
        fs::create_dir_all(self.folder)?;
        fs::write(&path, job)?;
        let failed = |error: std::io::Error| Error::NoDriver(error.to_string());
        let mut process = Command::new(self.program)
            .args(self.arguments)
            .arg(&path)
            .env_clear()
            .envs(self.environment)
            .env("DIRECTEC_SHADER_REPLAY", "1")
            // What is compiled here is already recorded.
            .env_remove("DIRECTEC_SHADERS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map(Process)
            .map_err(failed)?;
        let output = process.0.stdout.take().map(BufReader::new);
        let (sender, events) = mpsc::channel();
        let reader = std::thread::Builder::new()
            .name("directec-shaders".into())
            .spawn(move || {
                for line in output.into_iter().flat_map(BufRead::lines) {
                    let Ok(line) = line else { break };
                    let is_lost = parse(&line).is_some_and(|event| sender.send(event).is_err());
                    if is_lost {
                        break;
                    }
                }
            })
            .map_err(failed)?;
        let exit = self.follow(&mut process, &events, keys, work);
        drop(process);
        let _ = reader.join();
        let _ = fs::remove_file(&path);
        exit
    }

    fn follow(
        &self,
        process: &mut Process,
        events: &Receiver<Event>,
        keys: &[Key],
        work: &mut Work<'_, impl Observer>,
    ) -> Result<Exit> {
        let mut busy: HashMap<usize, (Key, Instant)> = HashMap::new();
        let mut last = Instant::now();
        let mut has_begun = false;
        let mut is_done = false;
        let mut cancelled: Option<Instant> = None;
        loop {
            match events.recv_timeout(TICK) {
                Ok(event) => {
                    last = Instant::now();
                    match event {
                        Event::Begin(thread, index) => {
                            let key = *keys.get(index).ok_or(Error::UnknownFormat)?;
                            busy.insert(thread, (key, last));
                            has_begun = true;
                        }
                        Event::End(thread, _, outcome) => {
                            if let Some((key, _)) = busy.remove(&thread) {
                                work.finish(key, outcome)?;
                            }
                        }
                        Event::Done => is_done = true,
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if cancelled.is_none() && work.observer.is_cancelled() {
                // It ends by itself, and keeps what it compiled.
                drop(process.0.stdin.take());
                cancelled = Some(Instant::now());
            }
            let is_late = |since: &Instant| since.elapsed() > self.patience;
            let is_stuck = busy.values().any(|(_, since)| is_late(since));
            let is_silent = busy.is_empty() && is_late(&last);
            let is_awaited = cancelled.is_none_or(|since| since.elapsed() < self.patience / 6);
            if is_stuck || is_silent || !is_awaited {
                break;
            }
        }
        if cancelled.is_some() {
            return Ok(Exit::Cancelled);
        }
        if is_done {
            // What it does not mention would be asked again for ever.
            for key in keys
                .iter()
                .filter(|key| !work.state.is_known(key))
                .copied()
                .collect::<Vec<_>>()
            {
                work.finish(key, Outcome::Refused)?;
            }
            return Ok(Exit::Done);
        }
        if !has_begun {
            return Err(Error::NoDriver("the driver did not start".into()));
        }
        // Between two pipelines, all that is known is that it came from the last ones.
        Ok(Exit::Lost(busy.into_values().map(|(key, _)| key).collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;
    use crate::recipes::tests::{archive, key};
    use std::cell::Cell;
    use std::io::Read;

    /// Stands for `directec-replay` when a test below starts this program again.
    #[test]
    fn stand_in() {
        let Ok(plan) = std::env::var("STAND_IN") else {
            return;
        };
        let job = std::env::args().next_back().unwrap();
        let job = fs::read_to_string(job).unwrap();
        assert!(job.contains("application 00000000000000aa\n"));
        assert!(job.starts_with("program game.exe\n"));
        assert!(std::env::var_os("DIRECTEC_SHADERS").is_none());
        let threads = if job.contains("threads 1\n") { 1 } else { 2 };
        let keys: Vec<&str> = (job.lines())
            .filter_map(|line| line.strip_prefix("pipeline "))
            .collect();
        for (start, pair) in keys.chunks(threads).enumerate() {
            for thread in 0..pair.len() {
                println!("\nbegin {thread} {}", start * threads + thread);
            }
            for (thread, key) in pair.iter().enumerate() {
                let what = plan.split(',').find_map(|rule| {
                    let (number, what) = rule.split_once('=')?;
                    key.ends_with(number).then_some(what)
                });
                match what {
                    Some("crash") => std::process::exit(1),
                    Some("hang") => std::thread::sleep(Duration::from_secs(60)),
                    Some("wait") => {
                        let _ = std::io::stdin().read(&mut [0]);
                        std::process::exit(0);
                    }
                    what => println!(
                        "\nend {thread} {} {}",
                        start * threads + thread,
                        what.unwrap_or("compiled")
                    ),
                }
            }
        }
        println!("\ndone");
    }

    struct Player {
        cancels: bool,
        last: Cell<(usize, usize)>,
    }

    impl Observer for Player {
        fn is_cancelled(&self) -> bool {
            self.cancels
        }
        fn progress(&self, done: usize, total: usize) {
            self.last.set((done, total));
        }
    }

    struct Bench {
        folder: tempfile::TempDir,
        stack: Stack,
    }

    impl Bench {
        fn new(count: u32) -> Self {
            let folder = tempfile::tempdir().unwrap();
            let stack = Library::new(folder.path()).stack("dxvk-3.2.1").unwrap();
            let shaders = folder.path().join("shaders/dxvk-3.2.1");
            fs::create_dir_all(&shaders).unwrap();
            archive(shaders.join("recorded.foz"), 1..=count);
            Self { folder, stack }
        }

        fn run(&self, plan: &str, cancels: bool) -> (Result<Ending>, (usize, usize)) {
            let player = Player {
                cancels,
                last: Cell::default(),
            };
            let mut environment: BTreeMap<String, String> = std::env::vars().collect();
            environment.insert("STAND_IN".into(), plan.into());
            environment.insert("DIRECTEC_SHADERS".into(), "x".into());
            let arguments = ["--exact", "runner::tests::stand_in", "--nocapture"];
            let runner = Runner {
                program: &std::env::current_exe().unwrap(),
                arguments: &arguments.map(String::from),
                environment: &environment,
                folder: self.folder.path(),
                driver: "one",
                threads: 2,
                process: "game.exe",
                patience: Duration::from_secs(3),
            };
            let result = runner.prepare(&self.stack, &player);
            (result, player.last.get())
        }
    }

    #[test]
    fn everything_is_compiled_once() {
        let bench = Bench::new(5);
        let (result, progress) = bench.run("3=unsupported", false);
        assert_eq!((result.unwrap(), progress), (Ending::Complete, (5, 5)));
        let state = bench.stack.state("one");
        assert_eq!(state.compiled.len(), 4);
        assert!(state.refused.contains(&key("7.0000000000000003")));
        assert_eq!(state.interrupted, 0);
        // The program is not even started again.
        let (result, progress) = bench.run("1=crash", false);
        assert_eq!((result.unwrap(), progress), (Ending::Complete, (0, 0)));
    }

    #[test]
    fn only_the_pipelines_that_crash_the_driver_are_left_out() {
        let bench = Bench::new(8);
        let (result, progress) = bench.run("2=crash,5=crash,6=hang", false);
        assert_eq!((result.unwrap(), progress), (Ending::Complete, (8, 8)));
        let state = bench.stack.state("one");
        let blocked: Vec<u64> = state.blocked.iter().map(|key| key.hash).collect();
        assert_eq!(blocked, [2, 5, 6]);
        assert_eq!(state.compiled.len(), 5);
    }

    #[test]
    fn a_driver_that_always_crashes_is_left_alone() {
        let bench = Bench::new(40);
        let plan: Vec<String> = (0..10).map(|digit| format!("{digit:x}=crash")).collect();
        let (result, _) = bench.run(&plan.join(","), false);
        assert_eq!(result.unwrap(), Ending::Unstable);
        // The phone stopped twice in a row.
        let mut state = bench.stack.state("one");
        state.interrupted = MOST_INTERRUPTIONS;
        bench.stack.save(&state).unwrap();
        let (result, progress) = bench.run("", false);
        assert_eq!((result.unwrap(), progress), (Ending::Unstable, (0, 0)));
        // Another driver deserves another chance.
        assert_eq!(bench.stack.state("two").interrupted, 0);
    }

    #[test]
    fn the_player_does_not_have_to_wait() {
        let bench = Bench::new(4);
        let (result, _) = bench.run("3=wait", true);
        assert_eq!(result.unwrap(), Ending::Cancelled);
        let state = bench.stack.state("one");
        assert!(state.compiled.len() <= 2 && state.blocked.is_empty());
        assert_eq!(state.interrupted, 0);
    }

    #[test]
    fn a_missing_driver_is_told() {
        let bench = Bench::new(1);
        let environment = BTreeMap::new();
        let runner = Runner {
            program: Path::new("/nowhere/replay"),
            arguments: &[],
            environment: &environment,
            folder: bench.folder.path(),
            driver: "one",
            threads: 1,
            process: "game.exe",
            patience: Duration::from_secs(1),
        };
        let player = Player {
            cancels: false,
            last: Cell::default(),
        };
        let result = runner.prepare(&bench.stack, &player);
        assert!(matches!(result, Err(Error::NoDriver(_))));
    }
}

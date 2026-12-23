// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Tells Android which threads make the images of the game, how long they take and how
//! long they may take. It then chooses the processors and their speeds for that, instead of
//! finding out after a late image.
//!
//! Android only accepts the threads of the process that calls, so this happens here, in the
//! game. A thread of ours does it all: the game never waits for the answers of the system.

use directec_frame_pacer::Nanos;
use std::collections::HashMap;
use std::fs;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How often the threads are looked at again.
const LOOK: Duration = Duration::from_secs(2);
/// The share of a processor below which a thread does not make the image late, in percent.
const LEAST_SHARE: u64 = 5;
const MOST_THREADS: usize = 8;
/// Longer than any image: the game was loading.
const LONGEST_WORK: Nanos = 500_000_000;

/// An image that the game has just made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    /// The thread that hands it over.
    pub thread: i32,
    pub took: Nanos,
    /// What it may take to be on time.
    pub target: Nanos,
}

/// The interface of Android.
pub trait System {
    /// Speaks of these threads from now on. `false` if the system refuses them.
    fn follow(&mut self, threads: &[i32], target: Nanos) -> bool;
    fn aim(&mut self, target: Nanos);
    fn report(&mut self, took: Nanos);
}

pub struct Hints {
    works: Option<SyncSender<Work>>,
    thread: Option<JoinHandle<()>>,
    /// When the game last went on, or handed an image over.
    since: Option<Nanos>,
}

impl Hints {
    /// `None` when the player prefers the battery, or where Android has no such interface.
    pub fn new() -> Option<Self> {
        let is_wanted = std::env::var_os("DIRECTEC_CORES").is_some_and(|value| value == "1");
        is_wanted.then(|| Self::with(android::open)).flatten()
    }

    fn with<S: System>(open: impl FnOnce() -> Option<S> + Send + 'static) -> Option<Self> {
        // A few images wait at most: a late report is of no use.
        let (works, received) = sync_channel(4);
        let thread = std::thread::Builder::new()
            .name("directec-hints".into())
            .spawn(move || {
                crate::platform::block_signals();
                if let Some(system) = open() {
                    run(system, &received, usage);
                }
            })
            .ok()?;
        Some(Self {
            works: Some(works),
            thread: Some(thread),
            since: None,
        })
    }

    /// The game goes on, after it waited for the screen.
    pub fn resume(&mut self, time: Nanos) {
        self.since = Some(time);
    }

    /// The game hands an image over.
    pub fn present(&mut self, time: Nanos, target: Nanos) {
        let took = self.since.replace(time).map(|since| time - since);
        let Some(took) = took.filter(|took| (1..LONGEST_WORK).contains(took)) else {
            return;
        };
        // SAFETY: only reads the number of this thread.
        let thread = unsafe { libc::syscall(libc::SYS_gettid) } as i32;
        if let Some(works) = &self.works {
            // When it is full, or when there is no interface, nothing is lost.
            let _ = works.try_send(Work {
                thread,
                took,
                target,
            });
        }
    }
}

impl Drop for Hints {
    fn drop(&mut self) {
        self.works = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Time of processor used by each thread, in the ticks of the system.
type Usage = HashMap<i32, u64>;

fn run(mut system: impl System, works: &Receiver<Work>, usage: impl Fn() -> Usage) {
    let mut before = usage();
    let mut looked = Instant::now();
    let mut followed: Vec<i32> = Vec::new();
    let mut target = 0;
    while let Ok(work) = works.recv() {
        let elapsed = looked.elapsed();
        if elapsed >= LOOK {
            let after = usage();
            let threads = busiest(&before, &after, elapsed, work.thread);
            if threads != followed && system.follow(&threads, work.target) {
                followed = threads;
                target = work.target;
            }
            before = after;
            looked = Instant::now();
        }
        if followed.is_empty() {
            continue;
        }
        if work.target != target {
            system.aim(work.target);
            target = work.target;
        }
        system.report(work.took);
    }
}

/// The threads that work the most, and always the one that hands the images over. In the
/// order of their numbers.
fn busiest(before: &Usage, after: &Usage, elapsed: Duration, presenter: i32) -> Vec<i32> {
    // Android counts a hundred ticks per second, as every Linux does for programs.
    let least = elapsed.as_millis() as u64 / 10 * LEAST_SHARE / 100;
    let mut threads: Vec<(u64, i32)> = (after.iter())
        .filter(|&(&thread, _)| thread != presenter)
        .map(|(&thread, &used)| {
            let former = before.get(&thread).copied().unwrap_or(0);
            (used.saturating_sub(former), thread)
        })
        .filter(|&(used, _)| used > least)
        .collect();
    threads.sort_unstable_by(|a, b| b.cmp(a));
    threads.truncate(MOST_THREADS - 1);
    let mut threads: Vec<i32> = threads.into_iter().map(|(_, thread)| thread).collect();
    threads.push(presenter);
    threads.sort_unstable();
    threads
}

/// Reads the threads of this process.
fn usage() -> Usage {
    let Ok(folder) = fs::read_dir("/proc/self/task") else {
        return Usage::new();
    };
    folder
        .flatten()
        .filter_map(|entry| {
            let thread = entry.file_name().to_str()?.parse().ok()?;
            let text = fs::read_to_string(entry.path().join("stat")).ok()?;
            Some((thread, ticks(&text)?))
        })
        .collect()
}

/// Time used according to a file `stat`. The name of the thread, between brackets, may hold
/// anything.
fn ticks(stat: &str) -> Option<u64> {
    let mut fields = stat.rsplit_once(')')?.1.split_ascii_whitespace().skip(11);
    let mut next = || fields.next()?.parse::<u64>().ok();
    Some(next()? + next()?)
}

#[cfg(not(target_os = "android"))]
mod android {
    use super::System;
    use directec_frame_pacer::Nanos;

    pub enum Nothing {}

    impl System for Nothing {
        fn follow(&mut self, _: &[i32], _: Nanos) -> bool {
            false
        }
        fn aim(&mut self, _: Nanos) {}
        fn report(&mut self, _: Nanos) {}
    }

    pub fn open() -> Option<Nothing> {
        None
    }
}

/// Follows `android/performance_hint.h` of the NDK. Looked up when it runs: the interface
/// came with Android 13, and changing threads with Android 14.
#[cfg(target_os = "android")]
mod android {
    use super::System;
    use directec_frame_pacer::Nanos;
    use std::ffi::{c_int, c_void, CStr};
    use std::mem::transmute;
    use std::ptr::NonNull;

    type Session = NonNull<c_void>;
    type GetManager = unsafe extern "C" fn() -> *mut c_void;
    type Create = unsafe extern "C" fn(*mut c_void, *const i32, usize, i64) -> *mut c_void;
    type Tell = unsafe extern "C" fn(*mut c_void, i64) -> c_int;
    type Close = unsafe extern "C" fn(*mut c_void);
    type Change = unsafe extern "C" fn(*mut c_void, *const i32, usize) -> c_int;

    pub struct Android {
        manager: NonNull<c_void>,
        session: Option<Session>,
        create: Create,
        aim: Tell,
        report: Tell,
        close: Close,
        change: Option<Change>,
    }

    pub fn open() -> Option<Android> {
        // SAFETY: a library of the system, never closed.
        let library = unsafe { libc::dlopen(c"libandroid.so".as_ptr(), libc::RTLD_NOW) };
        let library = NonNull::new(library)?;
        let find = |name: &CStr| {
            // SAFETY: the library stays open.
            NonNull::new(unsafe { libc::dlsym(library.as_ptr(), name.as_ptr()) })
        };
        type Function = NonNull<c_void>;
        // SAFETY: each function has the type that the NDK declares.
        unsafe {
            let manager = find(c"APerformanceHint_getManager")?;
            let manager = transmute::<Function, GetManager>(manager);
            let create = find(c"APerformanceHint_createSession")?;
            let aim = find(c"APerformanceHint_updateTargetWorkDuration")?;
            let report = find(c"APerformanceHint_reportActualWorkDuration")?;
            let close = find(c"APerformanceHint_closeSession")?;
            let change = find(c"APerformanceHint_setThreads");
            Some(Android {
                create: transmute::<Function, Create>(create),
                aim: transmute::<Function, Tell>(aim),
                report: transmute::<Function, Tell>(report),
                close: transmute::<Function, Close>(close),
                change: change.map(|change| transmute::<Function, Change>(change)),
                manager: NonNull::new(manager())?,
                session: None,
            })
        }
    }

    impl System for Android {
        fn follow(&mut self, threads: &[i32], target: Nanos) -> bool {
            let (first, count) = (threads.as_ptr(), threads.len());
            // SAFETY: the session is open and the threads are `count` numbers.
            unsafe {
                if let (Some(session), Some(change)) = (self.session, self.change) {
                    if change(session.as_ptr(), first, count) != 0 {
                        return false;
                    }
                    self.aim(target);
                    return true;
                }
                let new = (self.create)(self.manager.as_ptr(), first, count, target);
                let Some(new) = NonNull::new(new) else {
                    return false;
                };
                if let Some(former) = self.session.replace(new) {
                    (self.close)(former.as_ptr());
                }
            }
            true
        }

        fn aim(&mut self, target: Nanos) {
            if let Some(session) = self.session {
                // SAFETY: the session is open.
                unsafe { (self.aim)(session.as_ptr(), target) };
            }
        }

        fn report(&mut self, took: Nanos) {
            if let Some(session) = self.session {
                // SAFETY: the session is open.
                unsafe { (self.report)(session.as_ptr(), took) };
            }
        }
    }

    impl Drop for Android {
        fn drop(&mut self) {
            if let Some(session) = self.session.take() {
                // SAFETY: the session is open, and not used after this call.
                unsafe { (self.close)(session.as_ptr()) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn the_name_of_a_thread_may_hold_anything() {
        let stat = "71 (a) b (c) S 1 71 71 0 -1 4194304 1 2 3 4 250 30 5 6 20 0 9 0 88";
        assert_eq!(ticks(stat), Some(280));
        assert_eq!(ticks("71 (a) S 1"), None);
        // SAFETY: only reads a number.
        let process = unsafe { libc::getpid() };
        assert!(usage().contains_key(&process));
    }

    #[test]
    fn only_the_threads_that_work_are_followed() {
        let before = Usage::from([(1, 100), (2, 100), (3, 100)]);
        // In two seconds: 1 used half a processor, 2 almost nothing. 4 is new.
        let after = Usage::from([(1, 200), (2, 105), (3, 100), (4, 90)]);
        let elapsed = Duration::from_secs(2);
        assert_eq!(busiest(&before, &after, elapsed, 3), [1, 3, 4]);
        let many: Usage = (0..40).map(|thread| (thread, 20 + thread as u64)).collect();
        let threads = busiest(&Usage::new(), &many, elapsed, 0);
        assert_eq!(threads, [0, 33, 34, 35, 36, 37, 38, 39]);
    }

    struct Fake(Arc<Mutex<Vec<String>>>);

    impl Fake {
        fn note(&self, text: String) {
            self.0.lock().unwrap().push(text);
        }
    }

    impl System for Fake {
        fn follow(&mut self, threads: &[i32], target: Nanos) -> bool {
            self.note(format!("follow {} for {target}", threads.len()));
            true
        }
        fn aim(&mut self, target: Nanos) {
            self.note(format!("aim {target}"));
        }
        fn report(&mut self, took: Nanos) {
            self.note(format!("report {took}"));
        }
    }

    #[test]
    fn the_system_hears_of_each_image() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let fake = Fake(log.clone());
        let mut hints = Hints::with(move || Some(fake)).unwrap();
        let work = |hints: &mut Hints, start, took, target| {
            hints.resume(start);
            hints.present(start + took, target);
            std::thread::sleep(Duration::from_millis(20));
        };
        // Nothing is known of the threads yet.
        work(&mut hints, 0, 5, 16);
        std::thread::sleep(LOOK);
        work(&mut hints, 100, 7, 16);
        work(&mut hints, 200, 8, 33);
        // The game was loading.
        work(&mut hints, 300, LONGEST_WORK, 33);
        drop(hints);
        let log = log.lock().unwrap();
        assert!(log[0].starts_with("follow ") && log[0].ends_with(" for 16"));
        assert_eq!(log[1..], ["report 7", "aim 33", "report 8"]);
    }
}

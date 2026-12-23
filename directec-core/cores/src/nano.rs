// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The Nano Engine: gives the threads of the game their place, and tells Android how long its
//! images take and may take. Android then chooses the processors and their speeds for that,
//! instead of finding out after a late image.
//!
//! Android only accepts the threads of the process that calls, so this happens in the game. A
//! thread of ours does it all: the game never waits for the answers of the system.

use crate::threads::role;
use crate::{adpf, Power};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Time on `CLOCK_MONOTONIC`, or a duration, in nanoseconds.
pub type Nanos = i64;

/// How often the threads are looked at again.
const LOOK: Duration = Duration::from_secs(2);
/// The share of a processor below which a thread does not make the image late, in percent.
const LEAST_SHARE: u64 = 5;
const MOST_THREADS: usize = 8;
/// Longer than any image: the game was loading, or behind another application.
const LONGEST_WORK: Nanos = 500_000_000;
/// How long the end of the game may wait for the engine.
const PATIENCE: Duration = Duration::from_millis(50);
/// Shaders compiled in less time are found in a cache.
const COMPILATION: Duration = Duration::from_millis(3);
/// Android ignores a program that warns it all the time.
const WARNING_PERIOD: Duration = Duration::from_millis(500);

/// An image that the game has just made.
#[derive(Debug)]
pub struct Image {
    /// The thread that hands it over.
    thread: i32,
    start: Nanos,
    end: Nanos,
    /// What it may take to be on time.
    target: Nanos,
    /// Signalled by the graphics processor when it is drawn.
    drawn: Option<OwnedFd>,
}

/// What an image took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    pub start: Nanos,
    /// Until it was drawn.
    pub total: Nanos,
    pub cpu: Nanos,
    pub gpu: Option<Nanos>,
}

/// How the next images differ from the last ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// They get heavier, or have less time.
    More,
    /// One of them does.
    Once,
    /// Nothing is known of them.
    Other,
}

/// The interface of Android.
pub trait System {
    /// Speaks of these threads from now on. `false` if the system refuses them.
    fn follow(&mut self, threads: &[i32], target: Nanos) -> bool;
    fn aim(&mut self, target: Nanos);
    fn report(&mut self, work: &Work);
    fn warn(&mut self, change: Change);
}

enum News {
    Image(Image),
    Compiled,
}

/// The engines of this process with their numbers, for [`compiled`]: one for each window.
static RUNNING: Mutex<Vec<(u64, SyncSender<News>)>> = Mutex::new(Vec::new());
static NEXT: AtomicU64 = AtomicU64::new(0);

fn running() -> MutexGuard<'static, Vec<(u64, SyncSender<News>)>> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The game compiled shaders, from any of its threads.
pub fn compiled(took: Duration) {
    if took < COMPILATION {
        return;
    }
    for (_, news) in &*running() {
        let _ = news.try_send(News::Compiled);
    }
}

pub struct Nano {
    number: u64,
    news: Option<SyncSender<News>>,
    thread: Option<JoinHandle<()>>,
    is_closing: Arc<AtomicBool>,
    /// When the game last went on, or handed an image over.
    since: Option<Nanos>,
}

impl Nano {
    /// `prepare` runs first in the thread of the engine.
    pub fn new(prepare: fn()) -> Self {
        Self::with(prepare, || adpf::open(Power::from_environment()))
    }

    fn with<S: System>(prepare: fn(), open: impl FnOnce() -> Option<S> + Send + 'static) -> Self {
        // A few images wait at most: a late report is of no use.
        let (news, received) = sync_channel(4);
        let is_closing = Arc::new(AtomicBool::new(false));
        let closing = is_closing.clone();
        let thread = std::thread::Builder::new()
            .name("directec-nano".into())
            .spawn(move || {
                prepare();
                run(open(), &received, &closing);
            })
            .ok();
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        running().push((number, news.clone()));
        Self {
            number,
            news: Some(news),
            thread,
            is_closing,
            since: None,
        }
    }

    /// The game goes on, after it waited for the screen.
    pub fn resume(&mut self, time: Nanos) {
        self.since = Some(time);
    }

    /// The game hands an image over, to be drawn when `drawn` is signalled.
    pub fn present(&mut self, end: Nanos, target: Nanos, drawn: Option<OwnedFd>) {
        let Some(start) = self.since.replace(end).filter(|&start| start < end) else {
            return;
        };
        // SAFETY: only reads the number of this thread.
        let thread = unsafe { libc::syscall(libc::SYS_gettid) } as i32;
        if let Some(news) = &self.news {
            // When it is full, nothing is lost.
            let _ = news.try_send(News::Image(Image {
                thread,
                start,
                end,
                target,
                drawn,
            }));
        }
    }
}

impl Drop for Nano {
    fn drop(&mut self) {
        // The thread ends once nobody can tell it anything.
        self.is_closing.store(true, Ordering::Relaxed);
        running().retain(|(number, _)| *number != self.number);
        self.news = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Name of each thread, and the time of processor it used, in the ticks of the system.
type Usage = HashMap<i32, (String, u64)>;

struct Engine<S> {
    system: Option<S>,
    followed: Vec<i32>,
    target: Nanos,
    /// When the last image was drawn.
    drawn: Nanos,
    warned: Option<Instant>,
    /// The threads that were given a place. The player may change it afterwards.
    placed: HashSet<i32>,
    may_place: bool,
}

fn run<S: System>(system: Option<S>, news: &Receiver<News>, is_closing: &AtomicBool) {
    if system.is_none() {
        eprintln!("directec-cores: this phone takes no advice on its speed");
    }
    let mut engine = Engine {
        system,
        followed: Vec::new(),
        target: 0,
        drawn: 0,
        warned: None,
        placed: HashSet::new(),
        may_place: true,
    };
    let mut before = usage();
    engine.place(&before, &raise);
    let mut looked = Instant::now();
    while let Ok(news) = news.recv() {
        let image = match news {
            News::Image(image) => image,
            News::Compiled => {
                engine.warn(Change::Once);
                continue;
            }
        };
        let elapsed = looked.elapsed();
        if elapsed >= LOOK {
            let after = usage();
            engine.place(&after, &raise);
            engine.follow(
                busiest(&before, &after, elapsed, image.thread),
                image.target,
            );
            before = after;
            looked = Instant::now();
        }
        let drawn = (image.drawn.as_ref()).and_then(|drawn| wait_for(drawn, is_closing));
        engine.report(&image, drawn);
    }
}

impl<S: System> Engine<S> {
    /// Gives the threads whose role is known their priority. The usual one is kept where it
    /// is higher already.
    fn place(&mut self, threads: &Usage, raise: &dyn Fn(i32, i32) -> bool) {
        self.placed.retain(|thread| threads.contains_key(thread));
        for (&thread, (name, _)) in threads {
            let Some(role) = role(name).filter(|_| self.may_place) else {
                continue;
            };
            if self.placed.insert(thread) {
                self.may_place = raise(thread, role.nice());
            }
        }
    }

    fn follow(&mut self, threads: Vec<i32>, target: Nanos) {
        let Some(system) = &mut self.system else {
            return;
        };
        if threads != self.followed && system.follow(&threads, target) {
            if self.followed.is_empty() {
                let count = threads.len();
                eprintln!("directec-cores: Android follows {count} threads of the game");
            }
            self.followed = threads;
            self.target = target;
        }
    }

    fn report(&mut self, image: &Image, drawn: Option<Nanos>) {
        let cpu = image.end - image.start;
        let former = std::mem::replace(&mut self.drawn, drawn.unwrap_or(image.end));
        if self.followed.is_empty() {
            return;
        }
        if cpu >= LONGEST_WORK {
            // The scene that comes has nothing in common with the last one.
            self.warn(Change::Other);
            return;
        }
        if image.target != self.target {
            if image.target < self.target {
                self.warn(Change::More);
            }
            self.target = image.target;
            self.system
                .iter_mut()
                .for_each(|system| system.aim(image.target));
        }
        let end = drawn.unwrap_or(image.end).max(image.end);
        let work = Work {
            start: image.start,
            total: end - image.start,
            cpu,
            // Before the last one was drawn, the graphics processor worked for it.
            gpu: drawn.map(|drawn| (drawn - former.max(image.start)).max(1)),
        };
        self.system
            .iter_mut()
            .for_each(|system| system.report(&work));
    }

    fn warn(&mut self, change: Change) {
        let is_recent = (self.warned).is_some_and(|warned| warned.elapsed() < WARNING_PERIOD);
        if is_recent || self.followed.is_empty() {
            return;
        }
        self.warned = Some(Instant::now());
        self.system
            .iter_mut()
            .for_each(|system| system.warn(change));
    }
}

/// When the graphics processor signalled the end of an image. `None` if it takes too long, or
/// if the game ends.
fn wait_for(drawn: &OwnedFd, is_closing: &AtomicBool) -> Option<Nanos> {
    let mut wait = libc::pollfd {
        fd: drawn.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let limit = now() + LONGEST_WORK;
    while !is_closing.load(Ordering::Relaxed) && now() < limit {
        // SAFETY: one descriptor, open during the call.
        if unsafe { libc::poll(&mut wait, 1, PATIENCE.as_millis() as i32) } == 1 {
            return Some(now());
        }
    }
    None
}

fn now() -> Nanos {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: writes to the structure only.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) };
    #[allow(clippy::unnecessary_cast)] // 32 bits on some targets.
    let (seconds, nanos) = (time.tv_sec as Nanos, time.tv_nsec as Nanos);
    seconds * 1_000_000_000 + nanos
}

/// Gives a thread of this process at least this priority. `false` when the system refuses:
/// it will not change its mind.
fn raise(thread: i32, nice: i32) -> bool {
    // SAFETY: only reads and changes the priority of a thread of ours.
    unsafe {
        // -1 is also a priority. A thread that is gone changes nothing either.
        if libc::getpriority(libc::PRIO_PROCESS, thread as _) <= nice {
            return true;
        }
        libc::setpriority(libc::PRIO_PROCESS, thread as _, nice) == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    }
}

/// The threads that work the most, and always the one that hands the images over. In the
/// order of their numbers.
fn busiest(before: &Usage, after: &Usage, elapsed: Duration, presenter: i32) -> Vec<i32> {
    // Android counts a hundred ticks per second, as every Linux does for programs.
    let least = elapsed.as_millis() as u64 / 10 * LEAST_SHARE / 100;
    let mut threads: Vec<(u64, i32)> = (after.iter())
        .filter(|&(&thread, _)| thread != presenter)
        .map(|(&thread, &(_, used))| {
            let former = before.get(&thread).map_or(0, |&(_, used)| used);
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
            let stat = fs::read(entry.path().join("stat")).ok()?;
            Some((thread, read_stat(&String::from_utf8_lossy(&stat))?))
        })
        .collect()
}

/// Name of a thread and time it used, according to a file `stat`. The name, between brackets,
/// may hold anything.
fn read_stat(stat: &str) -> Option<(String, u64)> {
    let (start, end) = stat.rsplit_once(')')?;
    let (_, name) = start.split_once('(')?;
    let mut fields = end.split_ascii_whitespace().skip(11);
    let mut next = || fields.next()?.parse::<u64>().ok();
    Some((name.to_owned(), next()? + next()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    #[test]
    fn the_name_of_a_thread_may_hold_anything() {
        let stat = "71 (a) b (c) S 1 71 71 0 -1 4194304 1 2 3 4 250 30 5 6 20 0 9 0 88";
        assert_eq!(read_stat(stat), Some(("a) b (c".into(), 280)));
        assert_eq!(read_stat("71 (a) S 1"), None);
        // SAFETY: only reads a number.
        let process = unsafe { libc::getpid() };
        assert!(usage().contains_key(&process));
    }

    fn used(threads: impl IntoIterator<Item = (i32, u64)>) -> Usage {
        let named = |(thread, used)| (thread, (String::from("game"), used));
        threads.into_iter().map(named).collect()
    }

    #[test]
    fn only_the_threads_that_work_are_followed() {
        let before = used([(1, 100), (2, 100), (3, 100)]);
        // In two seconds: 1 used half a processor, 2 almost nothing. 4 is new.
        let after = used([(1, 200), (2, 105), (3, 100), (4, 90)]);
        let elapsed = Duration::from_secs(2);
        assert_eq!(busiest(&before, &after, elapsed, 3), [1, 3, 4]);
        let many = used((0..40).map(|thread| (thread, 20 + thread as u64)));
        let threads = busiest(&Usage::new(), &many, elapsed, 0);
        assert_eq!(threads, [0, 33, 34, 35, 36, 37, 38, 39]);
    }

    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<Vec<String>>>);

    impl Fake {
        fn note(&self, text: String) {
            self.0.lock().unwrap().push(text);
        }

        fn take(&self) -> Vec<String> {
            std::mem::take(&mut *self.0.lock().unwrap())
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
        fn report(&mut self, work: &Work) {
            self.note(format!("report {} {} {:?}", work.total, work.cpu, work.gpu));
        }
        fn warn(&mut self, change: Change) {
            self.note(format!("warn {change:?}"));
        }
    }

    fn engine(fake: &Fake) -> Engine<Fake> {
        Engine {
            system: Some(fake.clone()),
            followed: vec![1],
            target: 16,
            drawn: 0,
            warned: None,
            placed: HashSet::new(),
            may_place: true,
        }
    }

    fn image(start: Nanos, end: Nanos, target: Nanos) -> Image {
        Image {
            thread: 1,
            start,
            end,
            target,
            drawn: None,
        }
    }

    #[test]
    fn a_program_without_images_ends_well() {
        let fake = Fake::default();
        let system = fake.clone();
        let nano = Nano::with(|| (), move || Some(system));
        let number = nano.number;
        assert!(running().iter().any(|(running, _)| *running == number));
        drop(nano);
        assert!(!running().iter().any(|(running, _)| *running == number));
        assert!(fake.take().is_empty());
    }

    #[test]
    fn the_system_hears_of_each_image() {
        let fake = Fake::default();
        let system = fake.clone();
        let mut nano = Nano::with(|| (), move || Some(system));
        let work = |nano: &mut Nano, start, took, target| {
            nano.resume(start);
            nano.present(start + took, target, None);
            std::thread::sleep(Duration::from_millis(20));
        };
        // Nothing is known of the threads yet.
        work(&mut nano, 1, 5, 16);
        std::thread::sleep(LOOK);
        work(&mut nano, 100, 7, 16);
        work(&mut nano, 200, 8, 33);
        drop(nano);
        let log = fake.take();
        assert!(log[0].starts_with("follow ") && log[0].ends_with(" for 16"));
        assert_eq!(log[1..], ["report 7 7 None", "aim 33", "report 8 8 None"]);
    }

    #[test]
    fn android_is_warned_but_not_all_the_time() {
        let fake = Fake::default();
        let mut engine = engine(&fake);
        // The game was loading.
        engine.report(&image(1, 1 + LONGEST_WORK, 16), None);
        assert_eq!(fake.take(), ["warn Other"]);
        // The player wants more images, but a warning was just given.
        engine.report(&image(10, 15, 8), None);
        assert_eq!(fake.take(), ["aim 8", "report 5 5 None"]);
        engine.warned = None;
        engine.report(&image(20, 25, 4), None);
        assert_eq!(fake.take(), ["warn More", "aim 4", "report 5 5 None"]);
        engine.warned = None;
        engine.report(&image(30, 35, 16), None);
        assert_eq!(fake.take(), ["aim 16", "report 5 5 None"]);
        engine.warn(Change::Once);
        engine.warn(Change::Once);
        assert_eq!(fake.take(), ["warn Once"]);
    }

    #[test]
    fn the_graphics_processor_is_measured_apart() {
        let fake = Fake::default();
        let mut engine = engine(&fake);
        // The last image kept the graphics processor until 30.
        engine.drawn = 30;
        engine.report(&image(20, 25, 16), Some(50));
        // This one had the graphics processor for itself.
        engine.report(&image(60, 65, 16), Some(90));
        // Nobody knows when this one was drawn.
        engine.report(&image(100, 105, 16), None);
        assert_eq!(
            fake.take(),
            [
                "report 30 5 Some(20)",
                "report 30 5 Some(30)",
                "report 5 5 None"
            ]
        );
    }

    #[test]
    fn the_end_of_a_drawing_is_waited_for_unless_the_game_ends() {
        let is_closing = AtomicBool::new(false);
        let (drawn, mut signal) = UnixStream::pair().unwrap();
        let drawn = OwnedFd::from(drawn);
        let start = now();
        let drawing = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            signal.write_all(&[1]).unwrap();
            signal
        });
        let end = wait_for(&drawn, &is_closing).unwrap();
        assert!((80_000_000..LONGEST_WORK).contains(&(end - start)));
        drop(drawing.join().unwrap());

        let (hung, _signal) = UnixStream::pair().unwrap();
        is_closing.store(true, Ordering::Relaxed);
        let start = Instant::now();
        assert_eq!(wait_for(&hung.into(), &is_closing), None);
        assert!(start.elapsed() < PATIENCE);
    }

    #[test]
    fn each_thread_is_placed_once_and_a_refusal_is_final() {
        let fake = Fake::default();
        let mut engine = engine(&fake);
        let threads = |names: &[(i32, &str)]| -> Usage {
            let named = |&(thread, name): &(i32, &str)| (thread, (name.to_owned(), 0));
            names.iter().map(named).collect()
        };
        let raised = RefCell::new(Vec::new());
        let accept = |thread, nice| {
            raised.borrow_mut().push((thread, nice));
            true
        };
        engine.place(&threads(&[(1, "game"), (2, "dxvk-submit")]), &accept);
        assert_eq!(raised.take(), [(2, -10)]);
        // The first one has a name now. The second one may have been changed by the player.
        let named = threads(&[(1, "GameThread"), (2, "dxvk-submit")]);
        engine.place(&named, &accept);
        assert_eq!(raised.take(), [(1, -10)]);
        // The number of a thread that ended may serve again.
        engine.place(&threads(&[(1, "GameThread")]), &accept);
        engine.place(&named, &accept);
        assert_eq!(raised.take(), [(2, -10)]);
        let refuse = |thread, nice| !accept(thread, nice);
        engine.place(&threads(&[(3, "RenderThread")]), &refuse);
        engine.place(&threads(&[(4, "RenderThread")]), &refuse);
        assert_eq!(raised.take(), [(3, -10)]);
    }

    #[test]
    fn a_priority_is_only_raised() {
        let place = || {
            // SAFETY: only reads the number and the priority of this thread.
            unsafe {
                let thread = libc::syscall(libc::SYS_gettid) as i32;
                (thread, libc::getpriority(libc::PRIO_PROCESS, thread as _))
            }
        };
        let (thread, nice) = place();
        assert!(raise(thread, nice + 5));
        assert_eq!(place(), (thread, nice));
    }
}

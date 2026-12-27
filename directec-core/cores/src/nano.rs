// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::places::{Load, Places};
use crate::threads::role;
use crate::{adpf, Power};
use directec_flux::{tell, Series, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub type Nanos = i64;

const LOOK: Duration = Duration::from_secs(2);
const LEAST_SHARE: u64 = 5;
const MOST_THREADS: usize = 8;
const LONGEST_WORK: Nanos = 500_000_000;
const PATIENCE: Duration = Duration::from_millis(50);
const COMPILATION: Duration = Duration::from_millis(3);
const WORTH_TELLING: Duration = Duration::from_millis(1);
const PROOF: u32 = 30;
const WARNING_PERIOD: Duration = Duration::from_millis(500);

#[derive(Debug)]
pub struct Image {
    thread: i32,
    start: Nanos,
    end: Nanos,
    target: Nanos,
    drawn: Option<Arc<OwnedFd>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    pub start: Nanos,
    pub total: Nanos,
    pub cpu: Nanos,
    pub gpu: Option<Nanos>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    More,
    Once,
    Other,
}

pub trait System {
    fn follow(&mut self, threads: &[i32], target: Nanos) -> bool;
    fn aim(&mut self, target: Nanos);
    fn report(&mut self, work: &Work);
    fn warn(&mut self, change: Change);
}

enum News {
    Image(Image),
    Compiled,
}

static RUNNING: Mutex<Vec<(u64, SyncSender<News>)>> = Mutex::new(Vec::new());
static NEXT: AtomicU64 = AtomicU64::new(0);

fn running() -> MutexGuard<'static, Vec<(u64, SyncSender<News>)>> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn compiled(took: Duration) {
    if took >= WORTH_TELLING {
        tell!("compiled", us = took.as_micros() as u64);
    }
    if took < COMPILATION {
        return;
    }
    for (_, news) in &*running() {
        let _ = news.try_send(News::Compiled);
    }
}

thread_local! {
    static THREAD: i32 = unsafe { libc::syscall(libc::SYS_gettid) } as i32;
}

pub struct Nano {
    number: u64,
    news: Option<SyncSender<News>>,
    thread: Option<JoinHandle<()>>,
    is_closing: Arc<AtomicBool>,
    since: Option<Nanos>,
}

impl Nano {
    pub fn new(prepare: fn()) -> Self {
        Self::with(prepare, || adpf::open(Power::from_environment()))
    }

    fn with<S: System>(prepare: fn(), open: impl FnOnce() -> Option<S> + Send + 'static) -> Self {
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

    pub fn resume(&mut self, time: Nanos) {
        self.since = Some(time);
    }

    pub fn present(&mut self, end: Nanos, target: Nanos, drawn: Option<Arc<OwnedFd>>) {
        if let Some(image) = self.made(end, target) {
            self.follow(image, drawn);
        }
    }

    pub fn made(&mut self, end: Nanos, target: Nanos) -> Option<Image> {
        let start = self.since.replace(end).filter(|&start| start < end)?;
        Some(Image {
            thread: THREAD.with(|thread| *thread),
            start,
            end,
            target,
            drawn: None,
        })
    }

    pub fn follow(&self, image: Image, drawn: Option<Arc<OwnedFd>>) {
        if let Some(news) = &self.news {
            let _ = news.try_send(News::Image(Image { drawn, ..image }));
        }
    }
}

impl Drop for Nano {
    fn drop(&mut self) {
        self.is_closing.store(true, Ordering::Relaxed);
        running().retain(|(number, _)| *number != self.number);
        self.news = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

const LATE: Nanos = 110;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Task {
    name: String,
    used: u64,
    processor: usize,
}

type Usage = HashMap<i32, Task>;

struct Engine<S> {
    system: Option<S>,
    followed: Vec<i32>,
    target: Nanos,
    drawn: Nanos,
    warned: Option<Instant>,
    placed: HashSet<i32>,
    may_place: bool,
    last: Nanos,
    images: Series<4>,
    held_back: u32,
    pace: Nanos,
    worked: HashMap<i32, Nanos>,
    clock: fn(i32) -> Option<Nanos>,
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
        last: 0,
        images: images(),
        held_back: 0,
        pace: 0,
        worked: HashMap::new(),
        clock: worked,
    };
    let mut places = Places::new(Power::from_environment());
    let mut before = usage();
    engine.place(&before, &raise);
    let mut looked = Instant::now();
    let mut made = 0;
    while let Ok(news) = news.recv() {
        let image = match news {
            News::Image(image) => image,
            News::Compiled => {
                engine.warn(Change::Once);
                continue;
            }
        };
        if image.end <= engine.last {
            continue;
        }
        let elapsed = looked.elapsed();
        made += 1;
        if elapsed >= LOOK {
            let after = usage();
            engine.place(&after, &raise);
            let loads = loads(&before, &after, elapsed);
            places.arrange(&loads, are_late(made, elapsed, image.target));
            made = 0;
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
    fn place(&mut self, threads: &Usage, raise: &dyn Fn(i32, i32) -> bool) {
        self.placed.retain(|thread| threads.contains_key(thread));
        for (&thread, Task { name, .. }) in threads {
            let Some(role) = role(name).filter(|_| self.may_place) else {
                continue;
            };
            if self.placed.insert(thread) {
                self.may_place = raise(thread, role.nice());
                tell!(
                    "placed",
                    thread = thread,
                    name = name,
                    nice = role.nice(),
                    done = self.may_place
                );
            }
        }
    }

    fn follow(&mut self, threads: Vec<i32>, target: Nanos) {
        let target = if self.is_held_back() {
            self.target
        } else {
            target
        };
        let Some(system) = &mut self.system else {
            return;
        };
        if threads != self.followed && system.follow(&threads, target) {
            if self.followed.is_empty() {
                let count = threads.len();
                eprintln!("directec-cores: Android follows {count} threads of the game");
            }
            tell!(
                "followed",
                threads = Value::Raw(&format!("{threads:?}")),
                target_us = target / 1000
            );
            self.followed = threads;
            self.target = target;
        }
    }

    fn is_held_back(&self) -> bool {
        self.held_back >= PROOF
    }

    fn work(&mut self) -> Option<Nanos> {
        let clock = self.clock;
        let threads = self.followed.iter();
        let now: HashMap<_, _> = threads.filter_map(|&id| Some((id, clock(id)?))).collect();
        let before = std::mem::replace(&mut self.worked, now);
        (self.worked.iter())
            .filter_map(|(thread, now)| Some(now - before.get(thread)?))
            .filter(|&time| time >= 0)
            .max()
    }

    fn report(&mut self, image: &Image, drawn: Option<Nanos>) {
        let cpu = image.end - image.start;
        let former = std::mem::replace(&mut self.drawn, drawn.unwrap_or(image.end));
        let step = image.end - std::mem::replace(&mut self.last, image.end);
        self.images.push([
            step / 1000,
            cpu / 1000,
            drawn.map_or(-1, |drawn| (drawn - former.max(image.start)).max(0) / 1000),
            drawn.map_or(-1, |drawn| (drawn - image.end).max(0) / 1000),
        ]);
        if self.followed.is_empty() {
            return;
        }
        if cpu >= LONGEST_WORK {
            self.held_back = 0;
            self.warn(Change::Other);
            return;
        }
        let busy = self.work();
        let gpu = drawn.map(|drawn| (drawn - former.max(image.start)).max(1));
        let was_held_back = self.is_held_back();
        self.held_back = match (busy, gpu) {
            (Some(_), Some(gpu)) if former >= image.end && gpu > image.target => {
                self.pace = (self.pace * 7 + gpu) / 8;
                self.held_back.saturating_add(1)
            }
            _ => {
                self.pace = gpu.unwrap_or(0);
                0
            }
        };
        if self.is_held_back() != was_held_back {
            tell!(
                "held_back",
                now = !was_held_back,
                pace_us = self.pace / 1000
            );
        }
        let wanted = self.pace * 11 / 10;
        let target = match self.is_held_back() {
            true if (wanted - self.target).abs() * 10 <= wanted => self.target,
            true => wanted,
            false => image.target,
        };
        if target != self.target {
            if target < self.target {
                self.warn(Change::More);
            }
            self.target = target;
            self.system.iter_mut().for_each(|system| system.aim(target));
        }
        let end = drawn.unwrap_or(image.end).max(image.end);
        let work = match (busy, gpu) {
            (Some(busy), Some(gpu)) if self.is_held_back() => Work {
                start: image.start,
                total: (busy * 4 / 3).max(gpu),
                cpu: (busy * 4 / 3).max(1),
                gpu: Some(gpu),
            },
            _ => Work {
                start: image.start,
                total: end - image.start,
                cpu,
                gpu,
            },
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
        tell!("warned", change = &format!("{change:?}"));
        self.system
            .iter_mut()
            .for_each(|system| system.warn(change));
    }
}

fn images() -> Series<4> {
    Series::new("images", ["step", "cpu", "gpu", "late"])
}

fn wait_for(drawn: &OwnedFd, is_closing: &AtomicBool) -> Option<Nanos> {
    let mut wait = libc::pollfd {
        fd: drawn.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let limit = now() + LONGEST_WORK;
    while !is_closing.load(Ordering::Relaxed) && now() < limit {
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
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) };
    #[allow(clippy::unnecessary_cast)]
    let (seconds, nanos) = (time.tv_sec as Nanos, time.tv_nsec as Nanos);
    seconds * 1_000_000_000 + nanos
}

fn worked(thread: i32) -> Option<Nanos> {
    let clock = (!(thread as libc::clockid_t) << 3) | 6;
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if unsafe { libc::clock_gettime(clock, &mut time) } != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    let (seconds, nanos) = (time.tv_sec as Nanos, time.tv_nsec as Nanos);
    Some(seconds * 1_000_000_000 + nanos)
}

fn raise(thread: i32, nice: i32) -> bool {
    unsafe {
        if libc::getpriority(libc::PRIO_PROCESS, thread as _) <= nice {
            return true;
        }
        libc::setpriority(libc::PRIO_PROCESS, thread as _, nice) == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    }
}

fn are_late(images: Nanos, elapsed: Duration, target: Nanos) -> bool {
    elapsed.as_nanos() as Nanos * 100 > images * target * LATE
}

fn loads(before: &Usage, after: &Usage, elapsed: Duration) -> Vec<Load> {
    let ticks = (elapsed.as_millis() as u64 / 10).max(1);
    (after.iter())
        .map(|(&thread, task)| {
            let former = before.get(&thread).map_or(0, |former| former.used);
            Load {
                thread,
                share: task.used.saturating_sub(former) * 100 / ticks,
                role: role(&task.name),
                processor: task.processor,
            }
        })
        .collect()
}

fn busiest(before: &Usage, after: &Usage, elapsed: Duration, presenter: i32) -> Vec<i32> {
    let least = elapsed.as_millis() as u64 / 10 * LEAST_SHARE / 100;
    let mut threads: Vec<(u64, i32)> = (after.iter())
        .filter(|&(&thread, _)| thread != presenter)
        .map(|(&thread, task)| {
            let former = before.get(&thread).map_or(0, |former| former.used);
            (task.used.saturating_sub(former), thread)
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

fn read_stat(stat: &str) -> Option<Task> {
    let (start, end) = stat.rsplit_once(')')?;
    let (_, name) = start.split_once('(')?;
    let mut fields = end.split_ascii_whitespace();
    let mut number = |skipped| fields.nth(skipped)?.parse::<u64>().ok();
    Some(Task {
        name: name.to_owned(),
        used: number(11)? + number(0)?,
        processor: number(23)? as usize,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::threads::Role;
    use std::cell::{Cell, RefCell};
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    #[test]
    fn the_name_of_a_thread_may_hold_anything() {
        let stat = "71 (a) b (c) S 1 71 71 0 -1 4194304 1 2 3 4 250 30 5 6 20 0 9 0 88 \
                    100 200 1 2 3 4 5 6 0 0 0 0 0 0 0 17 6 0 0";
        assert_eq!(read_stat(stat), Some(task("a) b (c", 280, 6)));
        assert_eq!(read_stat("71 (a) S 1"), None);
        let process = unsafe { libc::getpid() };
        assert!(usage().contains_key(&process));
    }

    fn task(name: &str, used: u64, processor: usize) -> Task {
        Task {
            name: name.into(),
            used,
            processor,
        }
    }

    #[test]
    fn images_are_late_when_too_few_of_them_come() {
        let two = Duration::from_secs(2);
        assert!(are_late(200, two, 8_333_333));
        assert!(!are_late(225, two, 8_333_333));
        assert!(!are_late(300, two, 8_333_333));
        assert!(!are_late(120, two, 16_666_667));
    }

    fn used(threads: impl IntoIterator<Item = (i32, u64)>) -> Usage {
        let named = |(thread, used)| (thread, task("game", used, 0));
        threads.into_iter().map(named).collect()
    }

    #[test]
    fn only_the_threads_that_work_are_followed() {
        let before = used([(1, 100), (2, 100), (3, 100)]);
        let after = used([(1, 200), (2, 105), (3, 100), (4, 90)]);
        let elapsed = Duration::from_secs(2);
        assert_eq!(busiest(&before, &after, elapsed, 3), [1, 3, 4]);
        let many = used((0..40).map(|thread| (thread, 20 + thread as u64)));
        let threads = busiest(&Usage::new(), &many, elapsed, 0);
        assert_eq!(threads, [0, 33, 34, 35, 36, 37, 38, 39]);
    }

    #[test]
    fn the_share_of_a_thread_is_the_one_of_these_last_seconds() {
        let before = Usage::from([(1, task("dxvk-cs", 900, 0)), (2, task("game", 50, 1))]);
        let after = Usage::from([
            (1, task("dxvk-cs", 1060, 7)),
            (2, task("game", 50, 1)),
            (3, task("game", 20, 2)),
        ]);
        let mut loads = loads(&before, &after, Duration::from_secs(2));
        loads.sort_unstable_by_key(|load| load.thread);
        let shares: Vec<_> = (loads.iter())
            .map(|load| (load.share, load.role, load.processor))
            .collect();
        assert_eq!(
            shares,
            [(80, Some(Role::Image), 7), (0, None, 1), (10, None, 2)]
        );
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
            last: 0,
            images: images(),
            held_back: 0,
            pace: 0,
            worked: HashMap::new(),
            clock: |_| None,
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
    fn an_image_keeps_its_own_times_until_the_graphics_processor_has_its_work() {
        let fake = Fake::default();
        let system = fake.clone();
        let mut nano = Nano::with(|| (), move || Some(system));
        nano.resume(1);
        nano.present(6, 16, None);
        std::thread::sleep(LOOK + Duration::from_millis(20));
        nano.resume(100);
        let first = nano.made(107, 16).unwrap();
        nano.resume(120);
        let second = nano.made(129, 33).unwrap();
        nano.follow(first, None);
        nano.follow(second, None);
        std::thread::sleep(Duration::from_millis(20));
        drop(nano);
        let log = fake.take();
        assert_eq!(log[1..], ["report 7 7 None", "aim 33", "report 9 9 None"]);
    }

    #[test]
    fn an_image_that_comes_after_a_newer_one_is_left_out() {
        let fake = Fake::default();
        let system = fake.clone();
        let mut nano = Nano::with(|| (), move || Some(system));
        nano.resume(1);
        nano.present(6, 16, None);
        std::thread::sleep(LOOK + Duration::from_millis(20));
        nano.resume(100);
        let first = nano.made(107, 16).unwrap();
        nano.resume(120);
        let second = nano.made(129, 33).unwrap();
        nano.follow(second, None);
        std::thread::sleep(LOOK + Duration::from_millis(20));
        nano.follow(first, None);
        std::thread::sleep(Duration::from_millis(20));
        drop(nano);
        let log = fake.take();
        assert!(log[0].ends_with(" for 33"), "{log:?}");
        assert_eq!(log[1..], ["report 9 9 None"]);
    }

    #[test]
    fn android_is_warned_but_not_all_the_time() {
        let fake = Fake::default();
        let mut engine = engine(&fake);
        engine.report(&image(1, 1 + LONGEST_WORK, 16), None);
        assert_eq!(fake.take(), ["warn Other"]);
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
        engine.drawn = 30;
        engine.report(&image(20, 25, 16), Some(50));
        engine.report(&image(60, 65, 16), Some(90));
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

    fn play(engine: &mut Engine<Fake>, images: std::ops::Range<Nanos>) {
        for image in images {
            let end = 100 + image * 38;
            engine.report(&self::image(end - 38, end, 16), Some(end + 53));
        }
    }

    #[test]
    fn processors_that_wait_for_the_graphics_one_may_slow_down() {
        thread_local!(static TIME: RefCell<Nanos> = const { RefCell::new(0) });
        let fake = Fake::default();
        let mut engine = engine(&fake);
        engine.clock = |_| Some(TIME.with(|time| time.replace_with(|time| *time + 25)));
        play(&mut engine, 0..Nanos::from(PROOF));
        assert!(fake
            .take()
            .iter()
            .all(|told| told == "report 91 38 Some(38)" || told == "report 91 38 Some(91)"));
        play(&mut engine, Nanos::from(PROOF)..60);
        let log = fake.take();
        assert_eq!(log[0], "aim 41", "{log:?}");
        assert!(
            log[1..].iter().all(|told| told == "report 38 33 Some(38)"),
            "{log:?}"
        );
        engine.follow(vec![1, 2], 16);
        assert_eq!(fake.take(), ["follow 2 for 41"]);
        engine.report(&image(3_000, 3_038, 16), Some(3_060));
        assert_eq!(
            fake.take(),
            ["warn More", "aim 16", "report 60 38 Some(60)"]
        );
    }

    #[test]
    fn a_game_on_time_changes_nothing() {
        let fake = Fake::default();
        let mut engine = engine(&fake);
        engine.clock = |_| Some(0);
        for number in 0..100 {
            let end = 100 + number * 16;
            engine.report(&image(end - 16, end, 16), Some(end + 20));
        }
        assert!(!engine.is_held_back());
        assert!(fake.take().iter().all(|told| told.starts_with("report ")));
    }

    #[test]
    fn a_game_that_waits_for_its_own_processor_is_not_slowed_down() {
        thread_local!(static TIME: Cell<Nanos> = const { Cell::new(0) });
        let fake = Fake::default();
        let mut engine = engine(&fake);
        engine.clock = |_| {
            TIME.set(TIME.get() + 35);
            Some(TIME.get())
        };
        for number in 0..100 {
            let end = 100 + number * 38;
            engine.report(&image(end - 38, end, 16), Some(end + 20));
        }
        assert!(!engine.is_held_back());
        assert!(fake.take().iter().all(|told| told.starts_with("report ")));
    }

    #[test]
    fn a_new_thread_with_an_old_number_did_not_work_backwards() {
        thread_local!(static AGE: Cell<Nanos> = const { Cell::new(0) });
        let fake = Fake::default();
        let mut engine = engine(&fake);
        engine.followed = vec![1];
        engine.clock = |_| Some([90, 95, 10][AGE.get() as usize]);
        assert_eq!(engine.work(), None);
        AGE.set(1);
        assert_eq!(engine.work(), Some(5));
        AGE.set(2);
        assert_eq!(engine.work(), None);
    }

    #[test]
    fn the_clock_of_a_thread_only_counts_its_work() {
        let thread = unsafe { libc::syscall(libc::SYS_gettid) } as i32;
        let start = worked(thread).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let slept = worked(thread).unwrap() - start;
        assert!((0..100_000_000).contains(&slept), "{slept}");
        while worked(thread).unwrap() - start < 20_000_000 {
            std::hint::black_box(0);
        }
        assert_eq!(worked(i32::MAX - 1), None);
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
            let named = |&(thread, name): &(i32, &str)| (thread, task(name, 0, 0));
            names.iter().map(named).collect()
        };
        let raised = RefCell::new(Vec::new());
        let accept = |thread, nice| {
            raised.borrow_mut().push((thread, nice));
            true
        };
        engine.place(&threads(&[(1, "game"), (2, "dxvk-submit")]), &accept);
        assert_eq!(raised.take(), [(2, -10)]);
        let named = threads(&[(1, "GameThread"), (2, "dxvk-submit")]);
        engine.place(&named, &accept);
        assert_eq!(raised.take(), [(1, -10)]);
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
        let place = || unsafe {
            let thread = libc::syscall(libc::SYS_gettid) as i32;
            (thread, libc::getpriority(libc::PRIO_PROCESS, thread as _))
        };
        let (thread, nice) = place();
        assert!(raise(thread, nice + 5));
        assert_eq!(place(), (thread, nice));
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::places::{Load, Places};
use crate::threads::{background, parallel, role, Role};
use crate::{adpf, thermal, Power};
use directec_flux::{tell, Series, Value};
use std::collections::HashMap;
use std::fs;
use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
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

struct Unlimited<S> {
    system: S,
    target: Nanos,
    unlimited: Arc<AtomicI64>,
    heat: fn() -> i32,
    looked: Option<Instant>,
    is_hot: bool,
}

impl<S> Unlimited<S> {
    fn is_hot(&mut self) -> bool {
        if self.looked.is_none_or(|looked| looked.elapsed() >= LOOK) {
            self.looked = Some(Instant::now());
            self.is_hot = (self.heat)() > 0;
        }
        self.is_hot
    }
}

impl<S: System> System for Unlimited<S> {
    fn follow(&mut self, threads: &[i32], target: Nanos) -> bool {
        self.target = target;
        self.system.follow(threads, target)
    }

    fn aim(&mut self, target: Nanos) {
        self.target = target;
        self.system.aim(target);
    }

    fn report(&mut self, work: &Work) {
        let has_no_limit = self.target == self.unlimited.load(Ordering::Relaxed);
        if !has_no_limit || work.total >= self.target || self.is_hot() {
            self.system.report(work);
        }
    }

    fn warn(&mut self, change: Change) {
        self.system.warn(change);
    }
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
    unlimited: Arc<AtomicI64>,
}

impl Nano {
    pub fn new(prepare: fn()) -> Self {
        let unlimited = Arc::new(AtomicI64::new(0));
        let told = unlimited.clone();
        let open = || {
            Some(Unlimited {
                system: adpf::open(Power::from_environment())?,
                target: 0,
                unlimited: told,
                heat: thermal::status,
                looked: None,
                is_hot: false,
            })
        };
        let mut nano = Self::with(prepare, open);
        nano.unlimited = unlimited;
        nano
    }

    pub fn set_unlimited(&self, target: Option<Nanos>) {
        self.unlimited.store(target.unwrap_or(0), Ordering::Relaxed);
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
            unlimited: Arc::default(),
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
    nice: i32,
    started: u64,
    waiting: Option<u64>,
    processor: usize,
}

type Usage = HashMap<i32, Task>;

struct Engine<S> {
    system: Option<S>,
    followed: Vec<i32>,
    target: Nanos,
    drawn: Nanos,
    warned: Option<Instant>,
    placed: HashMap<i32, u64>,
    may_place: bool,
    performance: bool,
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
    let power = Power::from_environment();
    let mut engine = Engine {
        system,
        followed: Vec::new(),
        target: 0,
        drawn: 0,
        warned: None,
        placed: HashMap::new(),
        may_place: true,
        performance: power == Power::Performance,
        last: 0,
        images: images(),
        held_back: 0,
        pace: 0,
        worked: HashMap::new(),
        clock: worked,
    };
    let mut workers = Workers::default();
    let mut places = Places::new(power);
    let mut before = usage();
    let main = unsafe { libc::getpid() };
    if let Some(task) = before.get(&main) {
        tell!(
            "inherited",
            thread = main,
            nice = task.nice,
            mode = power.name()
        );
    }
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
            if engine.followed.iter().any(|id| {
                before
                    .get(id)
                    .zip(after.get(id))
                    .is_none_or(|(a, b)| !same_thread(a, b))
            }) {
                engine.followed.clear();
                engine.worked.clear();
                engine.held_back = 0;
            }
            engine.place(&after, &raise);
            if power == Power::Performance {
                workers.sample(&before, &after, elapsed, main, image.thread, &set_worker);
            }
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
        self.placed
            .retain(|thread, started| threads.get(thread).is_some_and(|t| t.started == *started));
        for (&thread, Task { name, .. }) in threads {
            let Some(role) = role(name).filter(|_| self.may_place) else {
                continue;
            };
            if role == Role::Helper && self.performance {
                continue;
            }
            if self
                .placed
                .insert(thread, threads[&thread].started)
                .is_none()
            {
                self.may_place = raise(thread, role.nice());
                tell!(
                    "placed",
                    thread = thread,
                    name = name,
                    nice = role.nice(),
                    inherited = threads[&thread].nice,
                    obtained = task_stat(thread).map_or(20, |task| task.nice),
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
        if threads != self.followed {
            self.worked.clear();
            if !system.follow(&threads, target) {
                self.followed.clear();
                self.held_back = 0;
                return;
            }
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
        match unsafe { libc::poll(&mut wait, 1, PATIENCE.as_millis() as i32) } {
            0 => continue,
            1 if wait.revents & libc::POLLIN != 0
                && wait.revents & (libc::POLLERR | libc::POLLNVAL) == 0 =>
            {
                return Some(now())
            }
            -1 if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted => {
                continue
            }
            _ => return None,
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
            let former = before.get(&thread).map_or(0, |former| {
                if same_thread(former, task) {
                    former.used
                } else {
                    task.used
                }
            });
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
        .filter(|&(&thread, task)| thread != presenter && !background(&task.name))
        .map(|(&thread, task)| {
            let former = before.get(&thread).map_or(0, |former| {
                if same_thread(former, task) {
                    former.used
                } else {
                    task.used
                }
            });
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
            let mut task = read_stat(&String::from_utf8_lossy(&stat))?;
            if parallel(&task.name) {
                task.waiting = fs::read_to_string(entry.path().join("schedstat"))
                    .ok()
                    .and_then(|line| line.split_ascii_whitespace().nth(1)?.parse().ok());
            }
            Some((thread, task))
        })
        .collect()
}

fn read_stat(stat: &str) -> Option<Task> {
    let (start, end) = stat.rsplit_once(')')?;
    let (_, name) = start.split_once('(')?;
    let mut fields = end.split_ascii_whitespace();
    let user = fields.nth(11)?.parse::<u64>().ok()?;
    let kernel = fields.next()?.parse::<u64>().ok()?;
    let nice = fields.nth(3)?.parse::<i32>().ok()?;
    let started = fields.nth(2)?.parse().ok()?;
    let processor = fields.nth(16)?.parse().ok()?;
    Some(Task {
        name: name.to_owned(),
        used: user.saturating_add(kernel),
        nice,
        started,
        waiting: None,
        processor,
    })
}

fn task_stat(thread: i32) -> Option<Task> {
    let bytes = fs::read(format!("/proc/self/task/{thread}/stat")).ok()?;
    read_stat(&String::from_utf8_lossy(&bytes))
}

fn same_thread(a: &Task, b: &Task) -> bool {
    a.started == b.started && a.name == b.name
}

fn set_worker(thread: i32, sample: &Task, wanted: i32) -> Option<i32> {
    let current = task_stat(thread)?;
    if !same_thread(sample, &current) || current.nice != sample.nice || !parallel(&current.name) {
        return None;
    }
    let status = unsafe { libc::setpriority(libc::PRIO_PROCESS, thread as _, wanted) };
    let error = if status == 0 {
        0
    } else {
        std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
    };
    let actual = task_stat(thread)?;
    if !same_thread(sample, &actual) {
        return None;
    }
    tell!(
        "worker_priority",
        thread = thread,
        requested = wanted,
        obtained = actual.nice,
        errno = error
    );
    Some(actual.nice)
}

const PERFORMANCE_BASE: i32 = Power::PERFORMANCE_NICE;

struct History {
    inherited: i32,
    expected: i32,
    hot: u8,
    quiet: u8,
    blocked: bool,
}

#[derive(Default)]
struct Workers(HashMap<i32, History>);

impl Workers {
    fn sample(
        &mut self,
        before: &Usage,
        after: &Usage,
        elapsed: Duration,
        main: i32,
        presenter: i32,
        change: &dyn Fn(i32, &Task, i32) -> Option<i32>,
    ) {
        self.0.retain(|id, _| {
            before.get(id).zip(after.get(id)).is_some_and(|(a, b)| {
                *id != main && *id != presenter && same_thread(a, b) && parallel(&b.name)
            })
        });
        if elapsed < LOOK {
            return;
        }
        let nanos = elapsed.as_nanos();
        for (&id, task) in after {
            if id <= 0 || id == main || id == presenter || !parallel(&task.name) {
                continue;
            }
            let Some(old) = before.get(&id).filter(|old| same_thread(old, task)) else {
                continue;
            };
            let state = self.0.entry(id).or_insert_with(|| {
                tell!(
                    "worker_inherited",
                    thread = id,
                    name = &task.name,
                    nice = old.nice
                );
                History {
                    inherited: old.nice,
                    expected: old.nice,
                    hot: 0,
                    quiet: 0,
                    blocked: false,
                }
            });
            if state.expected != task.nice
                || state.inherited > 0
                || state.inherited <= PERFORMANCE_BASE
            {
                state.blocked = true;
            }
            if state.blocked {
                continue;
            }
            let Some(wait) = task
                .waiting
                .zip(old.waiting)
                .and_then(|(a, b)| a.checked_sub(b))
            else {
                state.hot = 0;
                state.quiet = 0;
                continue;
            };
            let load = u128::from(task.used.saturating_sub(old.used)) * 1_000_000_000 / nanos;
            let delay = u128::from(wait) * 100 / nanos;
            let busy = load >= 35 && delay >= 2 && elapsed <= LOOK * 2;
            state.hot = if busy { state.hot.saturating_add(1) } else { 0 };
            state.quiet = if load < 15 {
                state.quiet.saturating_add(1)
            } else {
                0
            };
            let wanted = if state.hot >= 2 {
                (task.nice - 2).max(PERFORMANCE_BASE)
            } else if state.quiet >= 3 {
                (task.nice + 2).min(state.inherited)
            } else {
                continue;
            };
            if wanted == task.nice {
                continue;
            }
            let result = change(id, task, wanted);
            tell!(
                "worker",
                thread = id,
                name = &task.name,
                inherited = state.inherited,
                previous = task.nice,
                requested = wanted,
                obtained = result.unwrap_or(20),
                cpu_pct = load.min(100) as u64,
                wait_pct = delay.min(100) as u64,
                done = result == Some(wanted)
            );
            if result == Some(wanted) {
                state.expected = wanted;
            } else {
                state.blocked = true;
            }
        }
    }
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
            nice: 0,
            started: 88,
            waiting: None,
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
            placed: HashMap::new(),
            may_place: true,
            performance: false,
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
    fn android_never_slows_down_a_game_that_nothing_limits() {
        let fake = Fake::default();
        let unlimited = Arc::new(AtomicI64::new(16));
        let mut system = Unlimited {
            system: fake.clone(),
            target: 0,
            unlimited: unlimited.clone(),
            heat: || 0,
            looked: None,
            is_hot: false,
        };
        let work = |total| Work {
            start: 0,
            total,
            cpu: 4,
            gpu: None,
        };
        assert!(system.follow(&[1], 16));
        fake.take();
        system.report(&work(5));
        assert!(fake.take().is_empty());
        system.report(&work(17));
        assert_eq!(fake.take(), ["report 17 4 None"]);
        system.aim(30);
        system.report(&work(20));
        assert_eq!(fake.take(), ["aim 30", "report 20 4 None"]);
        system.aim(16);
        unlimited.store(0, Ordering::Relaxed);
        system.report(&work(5));
        assert_eq!(fake.take(), ["aim 16", "report 5 4 None"]);
    }

    #[test]
    fn a_phone_that_gets_hot_may_slow_down_after_all() {
        static HEAT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
        let fake = Fake::default();
        let mut system = Unlimited {
            system: fake.clone(),
            target: 16,
            unlimited: Arc::new(AtomicI64::new(16)),
            heat: || HEAT.load(Ordering::Relaxed),
            looked: None,
            is_hot: false,
        };
        let work = Work {
            start: 0,
            total: 5,
            cpu: 4,
            gpu: None,
        };
        system.report(&work);
        assert!(fake.take().is_empty());
        HEAT.store(1, Ordering::Relaxed);
        system.report(&work);
        assert!(fake.take().is_empty());
        system.looked = Instant::now().checked_sub(LOOK);
        system.report(&work);
        assert_eq!(fake.take(), ["report 5 4 None"]);
        HEAT.store(0, Ordering::Relaxed);
        system.looked = Instant::now().checked_sub(LOOK);
        system.report(&work);
        assert!(fake.take().is_empty());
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

    #[test]
    fn replay_parallel_workers_without_touching_the_presenter_or_cache() {
        let series: [[(u64, u64); 7]; 130] = include!("worker_samples.in");
        let ids = [2360, 2361, 2362, 2363, 2364, 2365, 2367];
        let mut before = Usage::new();
        for (i, id) in ids.iter().enumerate() {
            before.insert(*id, task(&format!("redDispatcher{}", i + 1), 0, 0));
        }
        for (id, name, nice) in [
            (2148, "GameThread", -10),
            (2159, "FEX:DiskCache", 19),
            (10, "AudioWorker", 0),
            (11, "InputWorker", 0),
            (12, "PresentWorker", 0),
            (13, "Background Work", 0),
            (14, "ShaderWorker", 0),
            (15, "Worker", 0),
            (16, "DiskWorker", 0),
            (17, "Worker", 19),
            (18, "FEX:disk$0", 19),
        ] {
            let mut item = task(name, 0, 0);
            item.nice = nice;
            before.insert(id, item);
        }
        for t in before.values_mut() {
            t.waiting = Some(0);
        }
        let mut workers = Workers::default();
        for (window, samples) in series.chunks(4).enumerate() {
            let mut after = before.clone();
            for (&id, t) in &mut after {
                let (load, wait) = if let Some(i) = ids.iter().position(|v| *v == id) {
                    samples
                        .iter()
                        .fold((0, 0), |(a, b), s| (a + s[i].0, b + s[i].1))
                } else {
                    (260, 40)
                };
                t.used += load / 2;
                t.waiting = Some(t.waiting.unwrap() + wait * 5_000_000);
            }
            let changes = RefCell::new(Vec::new());
            workers.sample(
                &before,
                &after,
                Duration::from_millis(samples.len() as u64 * 500),
                2148,
                15,
                &|id, old, nice| {
                    assert!(window > 0 && ids.contains(&id));
                    assert_eq!(nice, old.nice - 2);
                    changes.borrow_mut().push((id, nice));
                    Some(nice)
                },
            );
            for (id, nice) in changes.into_inner() {
                after.get_mut(&id).unwrap().nice = nice;
            }
            before = after;
        }
        for id in ids {
            assert_eq!(before[&id].nice, -8);
        }
        assert_eq!(before[&2148].nice, -10);
        assert_eq!(before[&2159].nice, 19);
    }

    #[test]
    fn worker_denial_is_local_and_reused_ids_have_no_history() {
        let mut workers = Workers::default();
        let mut before = Usage::from([(1, task("Job.Worker", 0, 0)), (2, task("TaskGraph", 0, 0))]);
        let calls = RefCell::new(Vec::new());
        for i in 0..5 {
            let mut after = before.clone();
            for t in after.values_mut() {
                t.used += 100;
                t.waiting = Some(100_000_000 * (i + 1));
            }
            if i == 3 {
                after.get_mut(&2).unwrap().started += 1;
            }
            workers.sample(&before, &after, LOOK, 8, 9, &|id, _, nice| {
                calls.borrow_mut().push(id);
                if id == 1 {
                    None
                } else {
                    Some(nice)
                }
            });
            before = after;
        }
        let mut calls = calls.into_inner();
        calls.sort_unstable();
        assert_eq!(calls, [1, 2]);
        assert!(!parallel("CacheWorker"));
        assert!(!parallel("AudioDispatcher"));
        assert!(parallel("PoolWorker"));
    }
}

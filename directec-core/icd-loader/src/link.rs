// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::calls;
use crate::images::Presented;
use crate::platform::{block_signals, Buffer};
use crate::swapchain::Shared;
use ash::vk;
use directec_buffer_protocol::client::{
    directec_buffer_manager_v1::DirectecBufferManagerV1,
    directec_surface_sync_v1::{self, DirectecSurfaceSyncV1},
};
use directec_buffer_protocol::{join_time, split_time};
use directec_cores::nano::{Image, Nano};
use directec_cores::pico::RenderAhead;
use directec_cores::Power;
use directec_frame_pacer::{Nanos, Pacer, PacerConfig, PresentPlan};
use directec_npu::FLOWS;
use rustix::event::{eventfd, poll, EventfdFlags, PollFd, PollFlags, Timespec};
use rustix::net::{socketpair, AddressFamily, SocketFlags, SocketType};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::JoinHandle;
use std::time::Duration;
use wayland_backend::client::{Backend, ObjectId, WaylandError};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_buffer, wl_output, wl_registry, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};

pub struct ImageRef {
    pub swapchain: Weak<Shared>,
    pub index: usize,
}

pub struct Submission<'a> {
    pub buffer: &'a wl_buffer::WlBuffer,
    pub size: (i32, i32),
    pub rendered: Option<Arc<OwnedFd>>,
    pub present_id: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum When {
    Planned(PresentPlan),
    Now,
    From(Nanos),
}

pub struct Chosen {
    pub when: When,
    pub made: Option<Image>,
}

pub struct Moment {
    pub when: When,
    pub time: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub images: u32,
    pub flow: usize,
}

impl Choice {
    pub fn from(read: impl Fn(&str) -> Option<String>) -> Self {
        let number = |name| read(name)?.trim().parse::<u32>().ok();
        Self::new(
            number("DIRECTEC_FRAMEGEN").unwrap_or(1),
            number("DIRECTEC_FLOW").unwrap_or(60),
        )
    }

    fn new(images: u32, flow: u32) -> Self {
        let far = |index: &usize| (FLOWS[*index] * 100.0).round() as u32;
        let closest = (0..FLOWS.len()).min_by_key(|index| far(index).abs_diff(flow));
        Self {
            images: images.clamp(1, MOST),
            flow: closest.unwrap_or(0),
        }
    }

    pub fn is_any(&self) -> bool {
        self.images > 1
    }
}

const MOST: u32 = 3;

fn limit_from(value: Option<&str>) -> u32 {
    value
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0)
}

fn share_of(rate: u32, choice: Choice) -> Option<f64> {
    (rate > 0).then_some(f64::from(rate) / f64::from(choice.images))
}

const MOST_UNDRAWN: usize = 2;
const HANG: Timespec = Timespec {
    tv_sec: 1,
    tv_nsec: 0,
};

fn suits_screen(config: &PacerConfig) -> bool {
    let is_shown = |rate: f64| 1e9 / rate >= config.refresh_period as f64 * 0.98;
    config.target_fps.is_some_and(is_shown)
}

fn waits_for_screen(mode: Option<&str>) -> bool {
    matches!(mode.map(str::trim), Some("fifo" | "relaxed"))
}

const FREE_PACE: Nanos = 8_333_333;

fn time_for(refresh_period: Nanos, target_fps: Option<f64>, images: u32) -> Nanos {
    let limit = target_fps.map_or(0, |rate| (1e9 / rate) as Nanos);
    let shown = match images {
        1 => refresh_period.min(FREE_PACE),
        _ => refresh_period * Nanos::from(images),
    };
    limit.max(shown)
}

fn is_unlimited(power: Power, follows_screen: bool, limit: u32) -> bool {
    power == Power::Performance && !follows_screen && limit == 0
}

fn backlogged(queue: &VecDeque<Arc<OwnedFd>>) -> bool {
    if queue.len() != MOST_UNDRAWN {
        return false;
    }
    let mut fds = [
        PollFd::new(&queue[0], PollFlags::IN),
        PollFd::new(&queue[1], PollFlags::IN),
    ];
    matches!(poll(&mut fds, Some(&Timespec::default())), Ok(0))
}

struct Timeline {
    pacer: Pacer,
    planned: VecDeque<(u32, u64)>,
    presented: Presented,
    commits: u32,
    is_lost: bool,
    choice: Choice,
    limit: u32,
    nano: Nano,
    power: Power,
    is_free: bool,
    turn: Option<Nanos>,
    undrawn: VecDeque<Arc<OwnedFd>>,
    pico: RenderAhead,
}

impl Timeline {
    fn resume(&mut self) {
        let time = now();
        self.pacer.on_resume(time);
        self.nano.resume(time);
    }

    fn follows_screen(&self, waits: bool) -> bool {
        let shown = PacerConfig {
            target_fps: (self.limit > 0).then_some(f64::from(self.limit)),
            ..*self.pacer.config()
        };
        waits || suits_screen(&shown)
    }

    fn made(&mut self, time: Nanos, follows_screen: bool, choice: Choice) -> Option<Image> {
        if self.pacer.queued() >= 256 || self.planned.len() >= 256 {
            self.pacer.on_surface_lost();
            self.planned.clear();
        }
        let config = self.pacer.config();
        let images = if follows_screen { choice.images } else { 1 };
        let target = time_for(config.refresh_period, share_of(self.limit, choice), images);
        calls::report();
        let is_unlimited = is_unlimited(self.power, follows_screen, self.limit);
        self.nano.set_unlimited(is_unlimited.then_some(target));
        self.nano.made(time, target)
    }

    fn pass(&mut self, time: Nanos, rendered: Option<&Arc<OwnedFd>>) -> Option<Arc<OwnedFd>> {
        self.take_turn(time);
        self.undrawn.extend(rendered.cloned());
        let is_full = self.undrawn.len() > MOST_UNDRAWN;
        is_full.then(|| self.undrawn.pop_front()).flatten()
    }

    fn take_turn(&mut self, time: Nanos) {
        let step = (self.pacer.config().target_fps).map(|rate| (1e9 / rate) as Nanos);
        self.turn = step.map(|step| (self.turn.unwrap_or(time) + step).max(time));
    }

    fn reconfigure(&mut self, change: impl FnOnce(&mut PacerConfig)) {
        let mut config = *self.pacer.config();
        config.target_fps = share_of(self.limit, self.choice);
        change(&mut config);
        self.pacer.reconfigure(config);
    }
}

struct Common {
    timeline: Mutex<Timeline>,
    changed: Condvar,
}

impl Common {
    fn timeline(&self) -> MutexGuard<'_, Timeline> {
        self.timeline.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Link {
    connection: Connection,
    queue: QueueHandle<Events>,
    surface: WlSurface,
    manager: DirectecBufferManagerV1,
    output: wl_output::WlOutput,
    sync: DirectecSurfaceSyncV1,
    common: Arc<Common>,
    stop: Arc<OwnedFd>,
    thread: Option<JoinHandle<()>>,
    waits: bool,
}

fn now() -> Nanos {
    let time = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    time.tv_sec * 1_000_000_000 + time.tv_nsec
}

impl Link {
    pub unsafe fn new(display: *mut c_void, surface: *mut c_void) -> Result<Self, String> {
        let backend = unsafe { Backend::from_foreign_display(display.cast()) };
        let connection = Connection::from_backend(backend);
        let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.cast()) }
            .map_err(|error| error.to_string())?;
        let surface = WlSurface::from_id(&connection, id).map_err(|error| error.to_string())?;
        let (globals, mut queue) =
            registry_queue_init::<Events>(&connection).map_err(|error| error.to_string())?;
        let handle = queue.handle();
        let stop = Arc::new(eventfd(0, EventfdFlags::CLOEXEC).map_err(|error| error.to_string())?);
        let manager: DirectecBufferManagerV1 = globals
            .bind(&handle, 5..=7, ())
            .map_err(|error| format!("not running under DirectEC: {error}"))?;
        let output: wl_output::WlOutput = match globals.bind(&handle, 3..=3, ()) {
            Ok(output) => output,
            Err(error) => {
                manager.destroy();
                let _ = connection.flush();
                return Err(error.to_string());
            }
        };
        let mut choice = Choice::from(|name| std::env::var(name).ok());
        if manager.version() < 6 {
            choice.images = 1;
        }
        let limit = limit_from(std::env::var("DIRECTEC_FPS_CAP").ok().as_deref());
        let common = Arc::new(Common {
            timeline: Mutex::new(Timeline {
                pacer: Pacer::new(PacerConfig {
                    target_fps: share_of(limit, choice),
                    ..Default::default()
                }),
                planned: VecDeque::new(),
                presented: Presented::default(),
                commits: 0,
                is_lost: false,
                choice,
                limit,
                nano: Nano::new(block_signals),
                power: Power::from_environment(),
                is_free: false,
                turn: None,
                undrawn: VecDeque::new(),
                pico: RenderAhead::default(),
            }),
            changed: Condvar::new(),
        });
        let mut events = Events {
            common: common.clone(),
        };
        let sync = manager.get_surface_sync(&surface, &handle, ());
        let mut link = Self {
            connection,
            queue: handle,
            surface,
            manager,
            output,
            sync,
            common,
            stop,
            thread: None,
            waits: waits_for_screen(std::env::var("MESA_VK_WSI_PRESENT_MODE").ok().as_deref()),
        };
        queue
            .roundtrip(&mut events)
            .map_err(|error| error.to_string())?;
        let stop = Arc::clone(&link.stop);
        link.thread = Some(
            std::thread::Builder::new()
                .name("directec-present".into())
                .spawn(move || run(queue, events, &stop))
                .map_err(|error| error.to_string())?,
        );
        Ok(link)
    }

    pub fn create_buffer(
        &self,
        buffer: &Buffer,
        colours: vk::ColorSpaceKHR,
        (width, height): (i32, i32),
        image: ImageRef,
    ) -> io::Result<wl_buffer::WlBuffer> {
        let (ours, theirs) = socketpair(
            AddressFamily::UNIX,
            SocketType::STREAM,
            SocketFlags::CLOEXEC,
            None,
        )?;
        buffer.send(ours.as_fd())?;
        let (manager, queue, socket) = (&self.manager, &self.queue, theirs.as_fd());
        Ok(if colours == vk::ColorSpaceKHR::HDR10_ST2084_EXT {
            manager.create_hdr10_buffer(socket, width, height, queue, image)
        } else {
            manager.create_buffer(socket, width, height, queue, image)
        })
    }

    pub fn present(&self, frame: Submission<'_>) -> Result<(), WaylandError> {
        let mut timeline = self.common.timeline();
        let time = now();
        let follows_screen = timeline.follows_screen(self.waits);
        let choice = timeline.choice;
        if let Some(image) = timeline.made(time, follows_screen, choice) {
            timeline.nano.follow(image, frame.rendered.clone());
        }
        let when = if follows_screen {
            When::Planned(timeline.pacer.plan(time))
        } else {
            When::Now
        };
        self.hand_over(timeline, frame, when)
    }

    pub fn present_last(&self, frame: Submission<'_>, chosen: Chosen) -> Result<(), WaylandError> {
        let timeline = self.common.timeline();
        if let Some(image) = chosen.made {
            timeline.nano.follow(image, frame.rendered.clone());
        }
        self.hand_over(timeline, frame, chosen.when)
    }

    fn hand_over(
        &self,
        mut timeline: MutexGuard<'_, Timeline>,
        frame: Submission<'_>,
        when: When,
    ) -> Result<(), WaylandError> {
        let mut drain = None;
        let undrawn = match when {
            When::Planned(_) => {
                timeline.pico.reset();
                None
            }
            _ => {
                if timeline.pico.enabled() {
                    let period = timeline.pacer.config().refresh_period;
                    let pending = frame.rendered.is_some() && backlogged(&timeline.undrawn);
                    let ns = timeline.pico.budget(pending, period);
                    if ns > 0 {
                        drain = timeline.undrawn.back().cloned().map(|fd| (fd, ns));
                    }
                }
                timeline.pass(now(), frame.rendered.as_ref())
            }
        };
        self.commit(timeline, frame, when, false)?;
        let start = now();
        let mut waited = false;
        if let Some(undrawn) = undrawn {
            let _ = poll(&mut [PollFd::new(&undrawn, PollFlags::IN)], Some(&HANG));
            waited = true;
        }
        if let Some((previous, ns)) = drain {
            let left = ns - now().saturating_sub(start).max(0);
            if left > 0 {
                let timeout = Timespec {
                    tv_sec: 0,
                    tv_nsec: left as _,
                };
                let _ = poll(&mut [PollFd::new(&previous, PollFlags::IN)], Some(&timeout));
                waited = true;
            }
        }
        if waited {
            self.resume();
        }
        self.wait_for_turn();
        Ok(())
    }

    pub fn moments(&self, choice: Choice) -> (Vec<Moment>, Option<Image>) {
        let mut timeline = self.common.timeline();
        let time = now();
        let follows_screen = timeline.follows_screen(self.waits);
        let made = timeline.made(time, follows_screen, choice);
        if !follows_screen {
            let spread = timeline.pacer.spread(time, choice.images);
            let moments = spread.into_iter().map(|(moment, time)| Moment {
                when: When::From(moment),
                time,
            });
            return (moments.collect(), made);
        }
        let planned = timeline.pacer.plan_filled(time, choice.images);
        let moments = planned.into_iter().map(|between| Moment {
            when: When::Planned(between.plan),
            time: between.time,
        });
        (moments.collect(), made)
    }

    pub fn present_at(&self, frame: Submission<'_>, when: When) -> Result<(), WaylandError> {
        self.commit(self.common.timeline(), frame, when, true)
    }

    fn commit(
        &self,
        mut timeline: MutexGuard<'_, Timeline>,
        frame: Submission<'_>,
        when: When,
        generated: bool,
    ) -> Result<(), WaylandError> {
        if generated {
            self.sync.set_generated();
        }
        timeline.commits = timeline.commits.wrapping_add(1);
        let commit = timeline.commits;
        timeline.presented.expect(commit, frame.present_id);
        let tell = |time: Nanos| {
            let (high, low, nanoseconds) = split_time(u64::try_from(time).unwrap_or(0));
            self.sync.set_target_time(high, low, nanoseconds);
        };
        timeline.is_free = !matches!(when, When::Planned(_));
        match when {
            When::Planned(plan) => {
                timeline.turn = None;
                timeline.undrawn.clear();
                timeline.planned.push_back((commit, plan.frame_id));
                tell(plan.desired_present_time);
            }
            When::Now => {}
            When::From(moment) => {
                tell(moment);
                self.sync.set_free();
            }
        }
        if let Some(fence) = &frame.rendered {
            self.sync.set_acquire_fence(fence.as_fd());
        }
        self.surface.attach(Some(frame.buffer), 0, 0);
        self.surface.damage_buffer(0, 0, frame.size.0, frame.size.1);
        self.surface.commit();
        drop(timeline);
        match self.connection.flush() {
            Err(WaylandError::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
            result => result,
        }
    }

    fn wait_for_turn(&self) {
        let timeline = self.common.timeline();
        let resumes = timeline.turn.or_else(|| timeline.pacer.resume_at());
        drop(timeline);
        let wait = resumes.map_or(0, |resumes| resumes - now());
        if wait > 0 {
            std::thread::sleep(Duration::from_nanos(wait as u64));
            self.resume();
        }
    }

    pub fn resume(&self) {
        self.common.timeline().resume();
    }

    pub fn wait_for_present(&self, present_id: u64, timeout: Duration) -> Option<bool> {
        let is_waiting = |timeline: &mut Timeline| {
            !timeline.is_lost && !timeline.is_free && !timeline.presented.has_shown(present_id)
        };
        let mut timeline = self.common.timeline();
        if is_waiting(&mut timeline) {
            timeline = (self.common.changed)
                .wait_timeout_while(timeline, timeout, is_waiting)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            timeline.resume();
        }
        if timeline.presented.has_shown(present_id) {
            return Some(true);
        }
        (!timeline.is_lost).then_some(timeline.is_free)
    }

    pub fn choice(&self) -> Choice {
        self.common.timeline().choice
    }

    pub fn is_lost(&self) -> bool {
        self.common.timeline().is_lost
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.sync.destroy();
        self.output.release();
        self.manager.destroy();
        let _ = self.connection.flush();
        let _ = rustix::io::write(&self.stop, &1u64.to_ne_bytes());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(mut queue: EventQueue<Events>, mut events: Events, stop: &OwnedFd) {
    block_signals();
    while read_events(&mut queue, &mut events, stop) {}
    events.common.timeline().is_lost = true;
    events.common.changed.notify_all();
}

fn read_events(queue: &mut EventQueue<Events>, events: &mut Events, stop: &OwnedFd) -> bool {
    if queue.dispatch_pending(events).is_err() {
        return false;
    }
    let _ = queue.flush();
    let Some(guard) = queue.prepare_read() else {
        return true;
    };
    let descriptor = guard.connection_fd();
    let mut fds = [
        PollFd::new(&descriptor, PollFlags::IN),
        PollFd::new(stop, PollFlags::IN),
    ];
    match poll(&mut fds, None) {
        Err(rustix::io::Errno::INTR) => return true,
        Err(_) => return false,
        Ok(_) => {}
    }
    if !fds[1].revents().is_empty() {
        return false;
    }
    match guard.read() {
        Err(WaylandError::Io(error)) => error.kind() == io::ErrorKind::WouldBlock,
        Err(_) => false,
        Ok(_) => true,
    }
}

struct Events {
    common: Arc<Common>,
}

impl Dispatch<DirectecSurfaceSyncV1, ()> for Events {
    fn event(
        events: &mut Self,
        sync: &DirectecSurfaceSyncV1,
        event: directec_surface_sync_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            directec_surface_sync_v1::Event::Released { buffer, fence } => {
                give_back(&buffer, Some(fence));
            }
            directec_surface_sync_v1::Event::Presented {
                commit,
                seconds_high,
                seconds_low,
                nanoseconds,
            } => {
                let time = join_time(seconds_high, seconds_low, nanoseconds)
                    .and_then(|time| Nanos::try_from(time).ok());
                let mut timeline = events.common.timeline();
                timeline.presented.report(commit);
                if let Some(time) = time {
                    timeline.pacer.on_vsync(time);
                    if let Some(index) = timeline
                        .planned
                        .iter()
                        .position(|&(planned, _)| planned == commit)
                    {
                        let frame = timeline.planned[index].1;
                        timeline.planned.drain(..=index);
                        timeline.pacer.on_presented(frame, time);
                    }
                }
                drop(timeline);
                events.common.changed.notify_all();
            }
            directec_surface_sync_v1::Event::PicoPacing { enabled } => {
                events.common.timeline().pico.enable(enabled == 1);
            }
            directec_surface_sync_v1::Event::FrameRate { limit, refresh } => {
                let mut timeline = events.common.timeline();
                timeline.limit = limit;
                timeline.reconfigure(|config| {
                    if refresh > 0 {
                        config.refresh_period = 1_000_000_000_000 / Nanos::from(refresh);
                    }
                });
            }
            directec_surface_sync_v1::Event::Finishing { images, flow } => {
                let mut timeline = events.common.timeline();
                let images = if sync.version() >= 6 { images } else { 1 };
                let former = std::mem::replace(&mut timeline.choice, Choice::new(images, flow));
                if former.images != timeline.choice.images {
                    timeline.turn = None;
                    timeline.planned.clear();
                    timeline.pacer.on_surface_lost();
                    timeline.reconfigure(|_| ());
                    timeline.pacer.restart();
                }
            }
            _ => {}
        }
    }
}

fn give_back(buffer: &wl_buffer::WlBuffer, fence: Option<OwnedFd>) {
    let Some(image) = buffer.data::<ImageRef>() else {
        return;
    };
    if let Some(swapchain) = image.swapchain.upgrade() {
        swapchain.release(image.index, fence);
    }
}

impl Dispatch<wl_buffer::WlBuffer, ImageRef> for Events {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        _: &ImageRef,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        give_back(buffer, None);
    }
}

impl Dispatch<wl_output::WlOutput, ()> for Events {
    fn event(
        events: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Mode { refresh, .. } = event {
            if refresh > 0 {
                events.common.timeline().reconfigure(|config| {
                    config.refresh_period = 1_000_000_000_000 / Nanos::from(refresh);
                });
            }
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Events {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

wayland_client::delegate_noop!(Events: DirectecBufferManagerV1);

#[cfg(test)]
mod tests {
    use super::{is_unlimited, share_of, time_for, waits_for_screen, Choice, Power, FREE_PACE};

    #[test]
    fn portable_pacing_requires_two_unfinished_fences() {
        use std::io::Write;
        use std::os::unix::net::UnixStream;
        use std::sync::Arc;
        let (first, mut signal) = UnixStream::pair().unwrap();
        let (second, _keep_open) = UnixStream::pair().unwrap();
        let mut queue = std::collections::VecDeque::new();
        assert!(!super::backlogged(&queue));
        queue.push_back(Arc::new(first.into()));
        assert!(!super::backlogged(&queue));
        queue.push_back(Arc::new(second.into()));
        assert!(super::backlogged(&queue));
        signal.write_all(&[1]).unwrap();
        assert!(!super::backlogged(&queue));
    }

    #[test]
    fn a_game_only_draws_its_share_of_the_limit() {
        assert_eq!(share_of(120, Choice::new(3, 60)), Some(40.0));
        assert_eq!(share_of(120, Choice::new(1, 60)), Some(120.0));
        assert_eq!(share_of(0, Choice::new(2, 60)), None);
        assert_eq!(Choice::new(4, 60).images, 3);
        assert_eq!(
            [0, 20, 50, 60, 75, 900].map(|flow| Choice::new(2, flow).flow),
            [0, 0, 1, 1, 2, 2]
        );
        assert_eq!(Choice::new(0, 60).images, 1);
    }

    #[test]
    fn a_game_only_waits_for_the_screen_if_asked_to() {
        for (mode, waits) in [
            (None, false),
            (Some("mailbox"), false),
            (Some("immediate"), false),
            (Some("fifo"), true),
            (Some("relaxed"), true),
        ] {
            assert_eq!(waits_for_screen(mode), waits, "{mode:?}");
        }
    }

    #[test]
    fn only_a_game_without_any_limit_keeps_its_speed() {
        assert!(is_unlimited(Power::Performance, false, 0));
        assert!(!is_unlimited(Power::Performance, true, 0));
        assert!(!is_unlimited(Power::Performance, false, 60));
        assert!(!is_unlimited(Power::Balanced, false, 0));
        assert!(!is_unlimited(Power::Battery, false, 0));
    }

    #[test]
    fn an_image_may_take_until_the_next_is_wanted() {
        let refresh = 8_333_333;
        assert_eq!(time_for(refresh, None, 1), refresh);
        assert_eq!(time_for(refresh, None, 2), 2 * refresh);
        assert_eq!(time_for(refresh, Some(60.0), 1), 16_666_666);
        assert_eq!(time_for(refresh, Some(240.0), 1), refresh);
        assert_eq!(time_for(16_666_667, None, 1), FREE_PACE);
        assert_eq!(time_for(16_666_667, Some(120.0), 1), FREE_PACE);
        assert_eq!(time_for(16_666_667, Some(60.0), 1), 16_666_666);
        assert_eq!(time_for(16_666_667, None, 2), 2 * 16_666_667);
    }
}

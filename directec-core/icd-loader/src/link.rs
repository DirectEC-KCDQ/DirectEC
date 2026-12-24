// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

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
use directec_cores::nano::Nano;
use directec_frame_pacer::{Between, Nanos, Pacer, PacerConfig, PresentPlan};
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
    pub rendered: Option<OwnedFd>,
    pub present_id: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub images: u32,
    pub is_flowing: bool,
    pub sharpness: Option<u32>,
}

impl Choice {
    pub fn from(read: impl Fn(&str) -> Option<String>) -> Self {
        let number = |name| read(name)?.trim().parse::<u32>().ok();
        let is_enlarged = read("DIRECTEC_UPSCALER").is_some_and(|name| name == "spatial");
        let sharpness = number("DIRECTEC_SHARPNESS").filter(|_| is_enlarged);
        Self::new(number("DIRECTEC_FRAMEGEN").unwrap_or(1), sharpness)
    }

    fn new(images: u32, sharpness: Option<u32>) -> Self {
        let is_flowing = images == 0;
        Self {
            images: if is_flowing { MOST } else { images.min(4) },
            is_flowing,
            sharpness,
        }
    }

    pub fn is_any(&self) -> bool {
        self.images > 1 || self.sharpness.is_some()
    }
}

const MOST: u32 = 6;

fn limit_from(value: Option<&str>) -> u32 {
    value
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0)
}

fn share_of(rate: u32, choice: Choice) -> Option<f64> {
    let images = if choice.is_flowing { 1 } else { choice.images };
    (rate > 0).then_some(f64::from(rate) / f64::from(images))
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

struct Timeline {
    pacer: Pacer,
    planned: VecDeque<(u32, u64)>,
    presented: Presented,
    commits: u32,
    monitor: Option<(i32, i32)>,
    is_lost: bool,
    choice: Choice,
    limit: u32,
    nano: Nano,
    is_free: bool,
    turn: Option<Nanos>,
    undrawn: VecDeque<OwnedFd>,
}

impl Timeline {
    fn resume(&mut self) {
        let time = now();
        self.pacer.on_resume(time);
        self.nano.resume(time);
    }

    fn made(&mut self, time: Nanos, rendered: Option<&OwnedFd>) {
        let config = self.pacer.config();
        let images = if self.choice.is_flowing {
            1
        } else {
            self.choice.images
        };
        let target = time_for(config.refresh_period, config.target_fps, images);
        let drawn = rendered.and_then(|fence| fence.try_clone().ok());
        self.nano.present(time, target, drawn);
        calls::report();
    }

    fn pass(&mut self, time: Nanos, rendered: Option<&OwnedFd>) -> Option<OwnedFd> {
        self.take_turn(time);
        if self.choice.is_flowing {
            self.pacer.pass(time);
        }
        self.undrawn
            .extend(rendered.and_then(|fence| fence.try_clone().ok()));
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
        let manager: DirectecBufferManagerV1 = globals
            .bind(&handle, 1..=4, ())
            .map_err(|error| format!("not running under DirectEC: {error}"))?;
        let _output: wl_output::WlOutput = globals
            .bind(&handle, 1..=1, ())
            .map_err(|error| error.to_string())?;
        let choice = Choice::from(|name| std::env::var(name).ok());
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
                monitor: None,
                is_lost: false,
                choice,
                limit,
                nano: Nano::new(block_signals),
                is_free: false,
                turn: None,
                undrawn: VecDeque::new(),
            }),
            changed: Condvar::new(),
        });
        let mut events = Events {
            common: common.clone(),
        };
        let sync = manager.get_surface_sync(&surface, &handle, ());
        queue
            .roundtrip(&mut events)
            .map_err(|error| error.to_string())?;
        let stop = eventfd(0, EventfdFlags::CLOEXEC).map_err(|error| error.to_string())?;
        let stop = Arc::new(stop);
        let thread = std::thread::Builder::new()
            .name("directec-present".into())
            .spawn({
                let stop = stop.clone();
                move || run(queue, events, &stop)
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            connection,
            queue: handle,
            surface,
            manager,
            sync,
            common,
            stop,
            thread: Some(thread),
            waits: waits_for_screen(std::env::var("MESA_VK_WSI_PRESENT_MODE").ok().as_deref()),
        })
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
        timeline.made(time, frame.rendered.as_ref());
        if self.waits || suits_screen(timeline.pacer.config()) {
            if timeline.choice.is_flowing {
                timeline.take_turn(time);
            }
            let plan = timeline.pacer.plan(time);
            self.commit(timeline, frame, Some(plan))?;
        } else {
            let undrawn = timeline.pass(time, frame.rendered.as_ref());
            self.commit(timeline, frame, None)?;
            if let Some(undrawn) = undrawn {
                let _ = poll(&mut [PollFd::new(&undrawn, PollFlags::IN)], Some(&HANG));
                self.resume();
            }
        }
        self.wait_for_turn();
        Ok(())
    }

    pub fn plan_filled(&self, choice: Choice) -> Vec<Between> {
        let mut timeline = self.common.timeline();
        if choice.is_flowing && timeline.pacer.is_ahead() && !self.waits {
            return Vec::new();
        }
        let time = now();
        timeline.made(time, None);
        if !choice.is_flowing {
            return timeline.pacer.plan_filled(time, choice.images);
        }
        timeline.take_turn(time);
        timeline.pacer.plan_flowing(time, choice.images)
    }

    pub fn present_at(&self, frame: Submission<'_>, plan: PresentPlan) -> Result<(), WaylandError> {
        self.commit(self.common.timeline(), frame, Some(plan))
    }

    fn commit(
        &self,
        mut timeline: MutexGuard<'_, Timeline>,
        frame: Submission<'_>,
        plan: Option<PresentPlan>,
    ) -> Result<(), WaylandError> {
        timeline.commits = timeline.commits.wrapping_add(1);
        let commit = timeline.commits;
        timeline.presented.expect(commit, frame.present_id);
        timeline.is_free = plan.is_none();
        if let Some(plan) = plan {
            if !timeline.choice.is_flowing {
                timeline.turn = None;
            }
            timeline.undrawn.clear();
            timeline.planned.push_back((commit, plan.frame_id));
            let time = u64::try_from(plan.desired_present_time).unwrap_or(0);
            let (high, low, nanoseconds) = split_time(time);
            self.sync.set_target_time(high, low, nanoseconds);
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

    pub fn wait_for_turn(&self) {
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

    pub fn monitor(&self) -> Option<(i32, i32)> {
        self.common.timeline().monitor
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
        _: &DirectecSurfaceSyncV1,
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
            directec_surface_sync_v1::Event::FrameRate { limit, refresh } => {
                let mut timeline = events.common.timeline();
                timeline.limit = limit;
                timeline.reconfigure(|config| {
                    if refresh > 0 {
                        config.refresh_period = 1_000_000_000_000 / Nanos::from(refresh);
                    }
                });
            }
            directec_surface_sync_v1::Event::Finishing { images, sharpness } => {
                let mut timeline = events.common.timeline();
                timeline.choice = Choice::new(images, u32::try_from(sharpness).ok());
                timeline.reconfigure(|_| ());
                timeline.pacer.restart();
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
        if let wl_output::Event::Mode {
            width,
            height,
            refresh,
            ..
        } = event
        {
            events.common.timeline().monitor = Some((width, height));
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
    use super::{share_of, time_for, waits_for_screen, Choice, FREE_PACE};

    #[test]
    fn a_game_at_its_own_rhythm_has_the_whole_limit() {
        let fixed = Choice::new(3, None);
        assert_eq!((fixed.images, fixed.is_flowing), (3, false));
        assert_eq!(share_of(120, fixed), Some(40.0));
        let flowing = Choice::new(0, Some(30));
        assert_eq!((flowing.images, flowing.is_flowing), (6, true));
        assert_eq!(share_of(120, flowing), Some(120.0));
        assert_eq!(share_of(0, flowing), None);
        assert_eq!(Choice::new(9, None).images, 4);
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

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The connection between a window and the compositor.
//!
//! Wine owns the Wayland connection. This module adds its own event queue to
//! it, read by a thread of its own: an image given back by the display wakes the
//! game at once, whatever Wine is doing.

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
use rustix::event::{eventfd, poll, EventfdFlags, PollFd, PollFlags};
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

/// Tells which image a `wl_buffer` stands for.
pub struct ImageRef {
    pub swapchain: Weak<Shared>,
    pub index: usize,
}

/// A frame to be displayed.
pub struct Submission<'a> {
    pub buffer: &'a wl_buffer::WlBuffer,
    pub size: (i32, i32),
    pub rendered: Option<OwnedFd>,
    pub present_id: u64,
    /// Displays every frame, each for whole refresh periods. Always so when the
    /// player limits the frame rate.
    pub is_paced: bool,
}

/// What the player adds to the images of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// Displayed for each one of the game: those between are generated.
    pub images: u32,
    /// Of images enlarged to the screen, in percent. `None` leaves their size.
    pub sharpness: Option<u32>,
}

impl Choice {
    /// The one the program was started with.
    pub fn from(read: impl Fn(&str) -> Option<String>) -> Self {
        let number = |name| read(name)?.trim().parse::<u32>().ok();
        let is_enlarged = read("DIRECTEC_UPSCALER").is_some_and(|name| name == "spatial");
        Self {
            images: number("DIRECTEC_FRAMEGEN").unwrap_or(1).clamp(1, 4),
            sharpness: number("DIRECTEC_SHARPNESS").filter(|_| is_enlarged),
        }
    }

    /// Whether there is anything to do.
    pub fn is_any(&self) -> bool {
        self.images > 1 || self.sharpness.is_some()
    }
}

/// Reads the highest frame rate wanted by the player.
fn limit_from(value: Option<&str>) -> u32 {
    value
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0)
}

/// By convention, 0 is no limit. The player limits what is displayed: a game only has to
/// draw its share of it.
fn share_of(rate: u32, choice: Choice) -> Option<f64> {
    (rate > 0).then_some(f64::from(rate) / f64::from(choice.images))
}

/// How long the game may take for an image: until the screen, or the player, wants the next.
fn time_for(refresh_period: Nanos, target_fps: Option<f64>, images: u32) -> Nanos {
    let limit = target_fps.map_or(0, |rate| (1e9 / rate) as Nanos);
    limit.max(refresh_period * Nanos::from(images))
}

struct Timeline {
    pacer: Pacer,
    /// Commits planned by the pacer, with its identifiers.
    planned: VecDeque<(u32, u64)>,
    presented: Presented,
    commits: u32,
    /// Size of the monitor, once known.
    monitor: Option<(i32, i32)>,
    /// The connection is broken.
    is_lost: bool,
    choice: Choice,
    /// Wanted by the player, 0 for none.
    limit: u32,
    nano: Nano,
}

impl Timeline {
    /// The game goes on, after it waited for the screen.
    fn resume(&mut self) {
        let time = now();
        self.pacer.on_resume(time);
        self.nano.resume(time);
    }

    /// The game has made an image at `time`, that the graphics processor may still draw.
    fn made(&mut self, time: Nanos, rendered: Option<&OwnedFd>) {
        let config = self.pacer.config();
        let target = time_for(config.refresh_period, config.target_fps, self.choice.images);
        let drawn = rendered.and_then(|fence| fence.try_clone().ok());
        self.nano.present(time, target, drawn);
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
}

fn now() -> Nanos {
    let time = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    time.tv_sec * 1_000_000_000 + time.tv_nsec
}

impl Link {
    /// Joins the connection of Wine.
    ///
    /// # Safety
    /// `display` and `surface` must be a `wl_display` and one of its
    /// `wl_surface`, and outlive the result.
    pub unsafe fn new(display: *mut c_void, surface: *mut c_void) -> Result<Self, String> {
        // SAFETY: valid according to the caller.
        let backend = unsafe { Backend::from_foreign_display(display.cast()) };
        let connection = Connection::from_backend(backend);
        // SAFETY: valid according to the caller.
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
            }),
            changed: Condvar::new(),
        });
        let mut events = Events {
            common: common.clone(),
        };
        let sync = manager.get_surface_sync(&surface, &handle, ());
        // Receives the refresh rate of the monitor, and what the player changed since the
        // start of the program.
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
        })
    }

    /// Shares an image with the compositor.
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
        // Held until the commit, so that frames are numbered in order.
        let mut timeline = self.common.timeline();
        let is_paced = frame.is_paced || timeline.pacer.config().target_fps.is_some();
        let time = now();
        timeline.made(time, frame.rendered.as_ref());
        let plan = is_paced.then(|| timeline.pacer.plan(time));
        self.commit(timeline, frame, plan)?;
        self.wait_for_turn();
        Ok(())
    }

    /// Chooses when to display an image of the game, and those to generate before it.
    /// `images` counts both.
    pub fn plan_filled(&self, images: u32) -> Vec<Between> {
        let mut timeline = self.common.timeline();
        let time = now();
        timeline.made(time, None);
        timeline.pacer.plan_filled(time, images)
    }

    /// Displays an image as chosen by [`Self::plan_filled`].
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
        if let Some(plan) = plan {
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
            // The thread sends the rest.
            Err(WaylandError::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
            result => result,
        }
    }

    /// Without this, a game with many images would go over its limit.
    pub fn wait_for_turn(&self) {
        let resumes = self.common.timeline().pacer.resume_at();
        let wait = resumes.map_or(0, |resumes| resumes - now());
        if wait > 0 {
            std::thread::sleep(Duration::from_nanos(wait as u64));
            self.resume();
        }
    }

    /// To be called when the game goes on, after it waited for the screen.
    pub fn resume(&self) {
        self.common.timeline().resume();
    }

    /// Waits until the frame carrying `present_id` was displayed. `None` if the
    /// compositor is gone.
    pub fn wait_for_present(&self, present_id: u64, timeout: Duration) -> Option<bool> {
        let is_waiting = |timeline: &mut Timeline| {
            !timeline.is_lost && !timeline.presented.has_shown(present_id)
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
        (!timeline.is_lost).then_some(false)
    }

    /// Size of the monitor, as Windows sees it.
    pub fn monitor(&self) -> Option<(i32, i32)> {
        self.common.timeline().monitor
    }

    /// What the player wants now.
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

/// Body of the thread reading events, until `stop` is readable.
fn run(mut queue: EventQueue<Events>, mut events: Events, stop: &OwnedFd) {
    block_signals();
    while read_events(&mut queue, &mut events, stop) {}
    events.common.timeline().is_lost = true;
    events.common.changed.notify_all();
}

/// Returns `false` once there is nothing more to expect.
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
        // Another thread of Wine read the socket first.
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
                timeline.choice = Choice {
                    images: images.clamp(1, 4),
                    sharpness: u32::try_from(sharpness).ok(),
                };
                timeline.reconfigure(|_| ());
                // Neither had the same cost for the graphics processor.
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
            // In millihertz.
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
    use super::time_for;

    #[test]
    fn an_image_may_take_until_the_next_is_wanted() {
        let refresh = 8_333_333;
        assert_eq!(time_for(refresh, None, 1), refresh);
        // One of two images is generated.
        assert_eq!(time_for(refresh, None, 2), 2 * refresh);
        assert_eq!(time_for(refresh, Some(60.0), 1), 16_666_666);
        // A limit above the screen changes nothing.
        assert_eq!(time_for(refresh, Some(240.0), 1), refresh);
    }
}

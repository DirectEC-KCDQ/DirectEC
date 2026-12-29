// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::ndk::{Control, Stats, Transaction, Window};
use crate::pixels::convert;
use crate::placement::{Change, Placements};
use crate::pool::{Pool, SlotId};
use directec_compositor::scene::{Fit, Layer, Rect, SurfaceId};
use directec_compositor::server::{Frame, Image, Presenter};
use directec_hardware_buffer::{
    HardwareBuffer, FORMAT_R8G8B8A8, USAGE_CPU_WRITE_OFTEN, USAGE_DISPLAY,
};
use rustix::event::{eventfd, poll, EventfdFlags, PollFd, PollFlags, Timespec};
use rustix::fs::{fcntl_getfl, fcntl_setfl, OFlags};
use std::collections::HashMap;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

#[derive(Debug)]
pub enum Event {
    Retired {
        surface: SurfaceId,
        fence: Option<OwnedFd>,
    },
    Presented {
        surface: SurfaceId,
        commit: u32,
        count_on_present: Option<bool>,
        fence: Option<OwnedFd>,
        latch_time: u64,
    },
}

#[derive(Debug, Clone, Copy)]
enum Held {
    Nothing,
    Upload(SlotId),
    Rendered,
}

#[derive(Debug, Clone, Copy)]
struct Upload {
    slot: SlotId,
    is_opaque: bool,
}

struct Shown {
    control: Arc<Control>,
    held: Held,
}

struct Completed {
    replaced: Vec<(SurfaceId, Held, Option<OwnedFd>)>,
    shown: Vec<(SurfaceId, u32, Option<bool>)>,
    fence: Option<OwnedFd>,
    latch_time: u64,
}

pub struct SurfacePresenter {
    background: Option<Control>,
    stage: Control,
    monitor: (i32, i32),
    placements: Placements,
    shown: HashMap<SurfaceId, Shown>,
    pico_rate: u32,
    uploads: HashMap<SurfaceId, Upload>,
    dying: Vec<(SurfaceId, Shown)>,
    pool: Pool<HardwareBuffer, OwnedFd>,
    sender: Sender<Completed>,
    completed: Receiver<Completed>,
    wake: Arc<OwnedFd>,
}

impl SurfacePresenter {
    pub fn new(window: &Window, display: (i32, i32), monitor: (i32, i32)) -> io::Result<Self> {
        let refused = || io::Error::other("SurfaceFlinger refused to create a surface");
        let background = Control::in_window(window, c"DirectEC").ok_or_else(refused)?;
        let stage = Control::in_control(&background, c"DirectEC monitor").ok_or_else(refused)?;
        let (sender, completed) = channel();
        let wake = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?;
        let mut presenter = Self {
            background: Some(background),
            stage,
            monitor,
            placements: Placements::new(Fit::new(monitor, display)),
            shown: HashMap::new(),
            pico_rate: 0,
            uploads: HashMap::new(),
            dying: Vec::new(),
            pool: Pool::default(),
            sender,
            completed,
            wake: Arc::new(wake),
        };
        presenter.place_stage(display);
        Ok(presenter)
    }

    pub fn pico_rate(&mut self, millihertz: u32) {
        if self.pico_rate == millihertz {
            return;
        }
        self.pico_rate = millihertz;
        let mut transaction = Transaction::new();
        let mut changed = false;
        for shown in self.shown.values() {
            if matches!(shown.held, Held::Rendered) {
                transaction.frame_rate(&shown.control, millihertz);
                changed = true;
            }
        }
        if changed {
            transaction.apply(None::<fn(&Stats)>);
        }
    }

    fn place_stage(&mut self, display: (i32, i32)) {
        let fit = Fit::new(self.monitor, display);
        self.placements.refit(fit);
        let mut transaction = Transaction::new();
        if let Some(background) = &self.background {
            transaction.set_black(background);
        }
        let monitor = Rect::new(0, 0, self.monitor.0, self.monitor.1);
        transaction.reparent(&self.stage, self.background.as_ref());
        transaction.set_crop(&self.stage, fit.to_display(monitor));
        transaction.apply(None::<fn(&Stats)>);
    }

    pub fn resize(&mut self, display: (i32, i32)) {
        self.place_stage(display);
    }

    pub fn attach(&mut self, window: &Window, display: (i32, i32)) -> io::Result<()> {
        let background = Control::in_window(window, c"DirectEC")
            .ok_or_else(|| io::Error::other("SurfaceFlinger refused to create a surface"))?;
        self.detach();
        self.background = Some(background);
        self.place_stage(display);
        Ok(())
    }

    pub fn detach(&mut self) {
        self.pico_rate(0);
        let mut transaction = Transaction::new();
        transaction.reparent(&self.stage, None);
        if let Some(background) = &self.background {
            transaction.reparent(background, None);
        }
        transaction.apply(None::<fn(&Stats)>);
        self.background = None;
    }

    pub fn events_fd(&self) -> BorrowedFd<'_> {
        self.wake.as_ref().as_fd()
    }

    pub fn events(&mut self) -> Vec<Event> {
        let _ = rustix::io::read(&self.wake, &mut [0; 8]);
        let mut events = Vec::new();
        while let Ok(completed) = self.completed.try_recv() {
            for (surface, held, fence) in completed.replaced {
                match held {
                    Held::Nothing => {}
                    Held::Upload(slot) => self.pool.give_back(slot, fence),
                    Held::Rendered => events.push(Event::Retired { surface, fence }),
                }
            }
            let mut fence = completed.fence;
            let mut shown = completed.shown.into_iter();
            while let Some((surface, commit, count_on_present)) = shown.next() {
                events.push(Event::Presented {
                    surface,
                    commit,
                    count_on_present,
                    fence: if shown.len() == 0 {
                        fence.take()
                    } else {
                        fence.as_ref().and_then(|fd| fd.try_clone().ok())
                    },
                    latch_time: completed.latch_time,
                });
            }
        }
        events
    }

    fn drop_upload(&mut self, surface: SurfaceId) {
        if let Some(upload) = self.uploads.remove(&surface) {
            self.pool.give_back(upload.slot, None);
        }
    }

    fn control(&mut self, surface: SurfaceId) -> Option<&mut Shown> {
        use std::collections::hash_map::Entry;
        match self.shown.entry(surface) {
            Entry::Occupied(entry) => Some(entry.into_mut()),
            Entry::Vacant(entry) => {
                let control = Control::in_control(&self.stage, c"DirectEC window")?;
                Some(entry.insert(Shown {
                    control: Arc::new(control),
                    held: Held::Nothing,
                }))
            }
        }
    }
}

impl Drop for SurfacePresenter {
    fn drop(&mut self) {
        self.detach();
    }
}

fn complete(sender: &Sender<Completed>, wake: &OwnedFd, completed: Completed) {
    let _ = sender.send(completed);
    let _ = rustix::io::write(wake, &1u64.to_ne_bytes());
}

fn is_signalled(fence: &OwnedFd) -> bool {
    let mut fds = [PollFd::new(fence, PollFlags::IN)];
    matches!(poll(&mut fds, Some(&Timespec::default())), Ok(1))
}

impl Presenter for SurfacePresenter {
    type Hardware = HardwareBuffer;

    fn import(&mut self, socket: OwnedFd, size: (i32, i32)) -> Option<HardwareBuffer> {
        let flags = fcntl_getfl(&socket).ok()?;
        fcntl_setfl(&socket, flags | OFlags::NONBLOCK).ok()?;
        HardwareBuffer::receive(socket.as_fd())
            .ok()
            .filter(|buffer| buffer.is_displayable(size))
    }

    fn upload(&mut self, surface: SurfaceId, image: Image<'_>) {
        self.drop_upload(surface);
        let size = (image.width, image.height);
        let (Ok(width), Ok(stride)) = (usize::try_from(size.0), usize::try_from(image.stride))
        else {
            return;
        };
        let slot = self.pool.take(size, is_signalled, || {
            HardwareBuffer::allocate(size, FORMAT_R8G8B8A8, USAGE_CPU_WRITE_OFTEN | USAGE_DISPLAY)
        });
        let Some((slot, buffer)) = slot else {
            return;
        };
        let written = buffer.write(|target, target_stride| {
            convert(
                image.pixels,
                stride,
                image.has_alpha,
                target,
                target_stride,
                width,
            );
        });
        if written.is_err() {
            self.pool.give_back(slot, None);
            return;
        }
        self.uploads.insert(
            surface,
            Upload {
                slot,
                is_opaque: !image.has_alpha,
            },
        );
    }

    fn forget(&mut self, surface: SurfaceId) {
        self.drop_upload(surface);
        self.placements.forget(surface);
        if let Some(shown) = self.shown.remove(&surface) {
            self.dying.push((surface, shown));
        }
    }

    fn present(&mut self, layers: &[Layer], frames: Vec<Frame<HardwareBuffer>>) {
        let mut transaction = Transaction::new();
        let mut replaced = Vec::new();
        let mut presented = Vec::new();
        for (surface, shown) in self.dying.drain(..) {
            transaction.reparent(&shown.control, None);
            replaced.push((surface, shown.held, shown.control));
        }
        let rate = self.pico_rate;
        for frame in frames {
            self.drop_upload(frame.surface);
            let Some(shown) = self.control(frame.surface) else {
                complete(
                    &self.sender,
                    &self.wake,
                    Completed {
                        replaced: vec![(frame.surface, Held::Rendered, frame.acquire)],
                        shown: Vec::new(),
                        fence: None,
                        latch_time: 0,
                    },
                );
                continue;
            };
            if rate != 0 && !matches!(shown.held, Held::Rendered) {
                transaction.frame_rate(&shown.control, rate);
            }
            transaction.set_buffer(&shown.control, &frame.image, frame.acquire, true);
            transaction.set_colours(&shown.control, frame.is_hdr10);
            if let Some(time) = frame.target_time {
                transaction.set_target_time(time);
            }
            let held = std::mem::replace(&mut shown.held, Held::Rendered);
            replaced.push((frame.surface, held, shown.control.clone()));
            presented.push((
                frame.surface,
                frame.commit,
                frame.target_time.map(|_| frame.count_on_present),
            ));
        }
        for layer in layers {
            let Some(upload) = self.uploads.remove(&layer.surface) else {
                continue;
            };
            let Some(shown) = self.control(layer.surface) else {
                self.pool.give_back(upload.slot, None);
                continue;
            };
            if rate != 0 && matches!(shown.held, Held::Rendered) {
                transaction.frame_rate(&shown.control, 0);
            }
            let held = std::mem::replace(&mut shown.held, Held::Upload(upload.slot));
            let control = shown.control.clone();
            if let Some(buffer) = self.pool.get(upload.slot) {
                transaction.set_buffer(&control, buffer, None, upload.is_opaque);
                transaction.set_colours(&control, false);
            }
            replaced.push((layer.surface, held, control));
        }
        for change in self.placements.update(layers) {
            let control = |surface| self.shown.get(&surface).map(|shown| &shown.control);
            match change {
                Change::Show(surface) => {
                    if let Some(control) = control(surface) {
                        transaction.set_visible(control, true);
                    }
                }
                Change::Hide(surface) => {
                    if let Some(control) = control(surface) {
                        transaction.set_visible(control, false);
                    }
                }
                Change::Order(surface, order) => {
                    if let Some(control) = control(surface) {
                        transaction.set_order(control, order);
                    }
                }
                Change::Geometry {
                    surface,
                    source,
                    target,
                } => {
                    if let Some(control) = control(surface) {
                        transaction.set_geometry(control, source, target);
                    }
                }
            }
        }
        if replaced.is_empty() {
            transaction.apply(None::<fn(&Stats)>);
            return;
        }
        let (sender, wake) = (self.sender.clone(), self.wake.clone());
        transaction.apply(Some(move |stats: &Stats| {
            let replaced = replaced
                .into_iter()
                .map(|(surface, held, control)| (surface, held, stats.release_fence(&control)))
                .collect();
            let completed = Completed {
                replaced,
                shown: presented,
                fence: stats.present_fence(),
                latch_time: stats.latch_time(),
            };
            complete(&sender, &wake, completed);
        }));
    }
}

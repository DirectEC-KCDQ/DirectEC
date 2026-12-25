// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use ash::vk;
use directec_npu::{predict, searches, Engine, Motion, Size};
use directec_optiframegen::Luma;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

const PATIENCE: u64 = 2_000_000_000;

pub struct Job {
    pub turn: usize,
    pub over: vk::Fence,
    pub luma: Luma,
    pub size: Size,
    pub number: u64,
}

#[derive(Default)]
struct State {
    job: Option<Job>,
    reading: Option<usize>,
    found: Option<(u64, Size, Vec<Motion>)>,
    is_over: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let changed = change(&mut self.state());
        self.changed.notify_all();
        changed
    }
}

pub struct Follower(Arc<Shared>);

impl Follower {
    pub fn new(device: ash::Device) -> Option<Self> {
        let shared = Arc::<Shared>::default();
        let own = shared.clone();
        (thread::Builder::new().name("directec-follow".into()))
            .spawn(move || run(&device, &own))
            .ok()?;
        Some(Self(shared))
    }

    pub unsafe fn follow(&self, job: Job) {
        self.0.change(|state| state.job = Some(job));
    }

    pub fn leave(&self, turn: usize) {
        let mut state = self.0.state();
        if state.job.as_ref().is_some_and(|job| job.turn == turn) {
            state.job = None;
        }
        while state.reading == Some(turn) {
            state = (self.0.changed.wait(state)).unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn take(&self, number: u64, size: Size) -> Option<Vec<Motion>> {
        let found = self.0.state().found.take()?;
        (found.0 == number && found.1 == size).then_some(found.2)
    }
}

impl Drop for Follower {
    fn drop(&mut self) {
        self.0.change(|state| {
            state.is_over = true;
            state.job = None;
        });
        let mut state = self.0.state();
        while state.reading.is_some() {
            state = (self.0.changed.wait(state)).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

static READY: Mutex<Option<(Size, Box<dyn Engine + Send>)>> = Mutex::new(None);

#[cfg(target_os = "android")]
fn engine(size: Size) -> Result<Box<dyn Engine + Send>, String> {
    Ok(Box::new(directec_npu::Processor::new(&searches(size))?))
}

#[cfg(not(target_os = "android"))]
fn engine(size: Size) -> Result<Box<dyn Engine + Send>, String> {
    Ok(Box::new(directec_npu::follow::Reference(searches(size))))
}

fn run(device: &ash::Device, shared: &Shared) {
    let mut last: Option<(u64, Size, Vec<u8>)> = None;
    let mut failures = 0;
    loop {
        let mut state = shared.state();
        let job = loop {
            if state.is_over {
                return;
            }
            if let Some(job) = state.job.take() {
                state.reading = Some(job.turn);
                break job;
            }
            state = (shared.changed.wait(state)).unwrap_or_else(PoisonError::into_inner);
        };
        drop(state);
        let luma = unsafe {
            (device.wait_for_fences(&[job.over], true, PATIENCE).ok()).map(|()| job.luma.read())
        };
        shared.change(|state| state.reading = None);
        let Some(luma) = luma else {
            last = None;
            continue;
        };
        let before = last
            .take()
            .filter(|(number, size, _)| number + 1 == job.number && *size == job.size);
        if let Some((.., before)) = before {
            match find(job.size, &before, &luma) {
                Ok(motions) => {
                    failures = 0;
                    shared.change(|state| state.found = Some((job.number, job.size, motions)));
                }
                Err(error) => {
                    eprintln!("directec-vulkan: the neural processor does not answer: {error}");
                    failures = (failures + 1).min(6);
                    pause(shared, Duration::from_millis(250 << failures));
                }
            }
        }
        last = Some((job.number, job.size, luma));
    }
}

fn pause(shared: &Shared, time: Duration) {
    let state = shared.state();
    let _ = (shared.changed).wait_timeout_while(state, time, |state| !state.is_over);
}

fn find(size: Size, before: &[u8], last: &[u8]) -> Result<Vec<Motion>, String> {
    let mut ready = READY.lock().unwrap_or_else(PoisonError::into_inner);
    if ready.as_ref().is_none_or(|(other, _)| *other != size) {
        *ready = None;
        *ready = Some((size, engine(size)?));
    }
    let Some((_, engine)) = ready.as_mut() else {
        return Err("no searches".into());
    };
    let found = predict(&mut **engine, &searches(size), before, last);
    if found.is_err() {
        *ready = None;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn follower() -> Follower {
        Follower(Arc::default())
    }

    #[test]
    fn what_is_found_is_for_one_image_only() {
        let size = directec_npu::size_for(1280, 720, 0.2);
        let other = directec_npu::size_for(1280, 720, 0.6);
        let follower = follower();
        let find = |number| {
            follower
                .0
                .change(|state| state.found = Some((number, size, vec![])))
        };
        find(4);
        assert!(follower.take(4, size).is_some());
        assert!(follower.take(4, size).is_none());
        find(4);
        assert!(follower.take(5, size).is_none());
        find(5);
        assert!(follower.take(5, other).is_none());
    }

    #[test]
    fn two_images_tell_how_the_last_one_moves_on() {
        let size = directec_npu::size_for(1280, 720, 0.2);
        let spot = |x: usize, y: usize| ((x * 7919 + y * 104_729 + x * y * 31) % 251) as f32;
        let picture = |left: usize| -> Vec<u8> {
            let texel = |place: usize| {
                let (x, y) = (place % size.width + 60 - left, place / size.width);
                let ((column, u), (row, v)) = ((x / 6, x % 6), (y / 6, y % 6));
                let mix = |a: f32, b: f32, part: usize| a + (b - a) * part as f32 / 6.0;
                let above = mix(spot(column, row), spot(column + 1, row), u);
                let below = mix(spot(column, row + 1), spot(column + 1, row + 1), u);
                mix(above, below, v) as u8
            };
            (0..size.texels()).map(texel).collect()
        };
        let motions = find(size, &picture(0), &picture(2)).unwrap();
        let middle = &motions[motions.len() / 2 + 8];
        assert!(
            (middle.x - 2.0).abs() < 0.6 && middle.y.abs() < 0.6,
            "{middle:?}"
        );
    }
}

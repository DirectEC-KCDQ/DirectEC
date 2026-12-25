// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use super::com::Own;
use super::direct3d12;
use super::fsr::Fsr;
use super::system::{keep_loaded, now, pause, read, say, start, variable, write};
use super::{Engine, Feature, LOCK};
use crate::frame::Shape;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, Ordering};

const CHOICE: &str = r"C:\directec\upscaler-choice";
const STATE: &str = r"C:\directec\upscaler-state";
const FIRST_CHOICE: &str = "DIRECTEC_UPSCALER";

const PACE: u32 = 250;
const REST: u64 = 5000;
const IMAGES: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Sgsr2,
    Fsr31,
    Fsr4,
}

impl Model {
    fn named(name: &str) -> Option<Self> {
        match name.trim() {
            "sgsr2" => Some(Self::Sgsr2),
            "fsr31" => Some(Self::Fsr31),
            "fsr4" => Some(Self::Fsr4),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Sgsr2 => "sgsr2",
            Self::Fsr31 => "fsr31",
            Self::Fsr4 => "fsr4",
        }
    }

    fn and_then(self) -> &'static [Self] {
        match self {
            Self::Fsr4 => &[Self::Fsr4, Self::Fsr31, Self::Sgsr2],
            Self::Fsr31 => &[Self::Fsr31, Self::Sgsr2],
            Self::Sgsr2 => &[Self::Sgsr2],
        }
    }
}

pub fn wanted() -> Model {
    let choice = read(CHOICE).as_deref().and_then(Model::named);
    choice
        .or_else(|| Model::named(&variable(FIRST_CHOICE)?))
        .unwrap_or(Model::Sgsr2)
}

pub unsafe fn make(
    device: &Own,
    shape: Shape,
    wanted: Model,
    present: Option<Model>,
) -> Result<Option<(Model, Engine)>, String> {
    let mut reason = String::new();
    for &model in wanted.and_then() {
        if Some(model) == present {
            return Ok(None);
        }
        let made = unsafe {
            match model {
                Model::Fsr4 => Fsr::new(device.again(), shape, 4).map(Engine::Fsr),
                Model::Fsr31 => Fsr::new(device.again(), shape, 3).map(Engine::Fsr),
                Model::Sgsr2 => direct3d12::Upscaler::new(device.again(), shape)
                    .map(Engine::Sgsr12)
                    .map_err(|error| format!("Direct3D 12 refuses SGSR 2: {error:#x}")),
            }
        };
        match made {
            Ok(engine) => return Ok(Some((model, engine))),
            Err(error) => {
                say(&error);
                reason = error;
            }
        }
    }
    Err(reason)
}

pub struct Resting {
    pub model: Model,
    pub engine: Engine,
    pub since: u64,
    pub images: u32,
}

struct All(core::cell::UnsafeCell<Vec<*mut Feature>>);

unsafe impl Sync for All {}

static ALL: All = All(core::cell::UnsafeCell::new(Vec::new()));

#[allow(clippy::mut_from_ref)]
unsafe fn all() -> &'static mut Vec<*mut Feature> {
    unsafe { &mut *ALL.0.get() }
}

pub unsafe fn remember(feature: *mut Feature) {
    static IS_STARTED: AtomicBool = AtomicBool::new(false);
    unsafe { all() }.push(feature);
    if !IS_STARTED.swap(true, Ordering::Relaxed) {
        keep_loaded();
        start(watch);
    }
}

pub unsafe fn forget(feature: *mut Feature) {
    unsafe { all() }.retain(|&other| other != feature);
}

unsafe extern "system" fn watch(_: *mut c_void) -> u32 {
    let mut told = String::new();
    loop {
        unsafe { look(&mut told) };
        pause(PACE);
    }
}

unsafe fn look(told: &mut String) {
    let wanted = wanted();
    let mut worn = Vec::new();
    let mut job = None;
    let mut state = None;
    {
        let _turn = LOCK.take();
        let time = now();
        for feature in unsafe { all() }
            .iter()
            .map(|&feature| unsafe { &mut *feature })
        {
            let mut index = 0;
            while index < feature.resting.len() {
                let one = &feature.resting[index];
                let is_worn = time.saturating_sub(one.since) > REST
                    && feature.images.wrapping_sub(one.images) > IMAGES;
                if is_worn {
                    worn.push(feature.resting.swap_remove(index));
                } else {
                    index += 1;
                }
            }
            if feature.next.is_none() {
                state = Some((feature.answered, feature.model, feature.device.is_some()));
            }
            if job.is_some() || feature.answered == wanted || feature.next.is_some() {
                continue;
            }
            let Some(device) = &feature.device else {
                feature.answered = wanted;
                continue;
            };
            let ready = (feature.resting.iter()).position(|one| one.model == wanted);
            if let Some(ready) = ready {
                let ready = feature.resting.swap_remove(ready);
                feature.next = Some((ready.model, ready.engine));
                feature.answered = wanted;
                continue;
            }
            job = Some((feature.id, device.again(), feature.shape, feature.model));
        }
    }
    drop(worn);
    if let Some((answered, model, is_twelve)) = state {
        let version = if is_twelve { 12 } else { 11 };
        let text = format!("{} {} {version}", answered.name(), model.name());
        if *told != text && write(STATE, &text) {
            *told = text;
        }
    }
    let Some((id, device, shape, present)) = job else {
        return;
    };
    let made = unsafe { make(&device, shape, wanted, Some(present)) };
    let left = {
        let _turn = LOCK.take();
        let feature = unsafe { all() }
            .iter()
            .map(|&feature| unsafe { &mut *feature });
        match (feature.into_iter().find(|feature| feature.id == id), made) {
            (Some(feature), Ok(Some((model, engine)))) => {
                feature.answered = wanted;
                feature.next = Some((model, engine));
                None
            }
            (Some(feature), _) => {
                feature.answered = wanted;
                None
            }
            (None, made) => made.ok().flatten(),
        }
    };
    drop(left);
}

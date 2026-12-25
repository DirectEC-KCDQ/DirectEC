// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod com;
mod direct3d11;
mod direct3d12;
mod fsr;
mod live;
mod system;

use crate::frame::{advise, Frame, Shape};
use crate::parameters::{Value, Values};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use com::{Own, Raw};
use core::ffi::{c_char, c_void, CStr};
use core::ptr;
use direct3d12::Textures;
use live::{Model, Resting};
use system::{now, say, Lock};

type Answer = u32;
const DONE: Answer = 1;
const FAILED: Answer = 0xBAD0_0000;
const NOT_SUPPORTED: Answer = FAILED | 1;
const NOT_FOUND: Answer = FAILED | 4;
const WRONG: Answer = FAILED | 5;
const MISSING: Answer = FAILED | 10;
const NOT_STARTED: Answer = FAILED | 11;
const UNKNOWN: Answer = FAILED | 16;

const SUPER_SAMPLING: u32 = 1;

type Name = *const c_char;

#[repr(C)]
struct Table {
    set_pointer: unsafe extern "system" fn(*mut Parameters, Name, usize),
    set_resource12: unsafe extern "system" fn(*mut Parameters, Name, usize),
    set_resource11: unsafe extern "system" fn(*mut Parameters, Name, usize),
    set_signed: unsafe extern "system" fn(*mut Parameters, Name, i32),
    set_whole: unsafe extern "system" fn(*mut Parameters, Name, u32),
    set_double: unsafe extern "system" fn(*mut Parameters, Name, f64),
    set_float: unsafe extern "system" fn(*mut Parameters, Name, f32),
    set_long: unsafe extern "system" fn(*mut Parameters, Name, u64),
    get_pointer: unsafe extern "system" fn(*const Parameters, Name, *mut usize) -> Answer,
    get_resource12: unsafe extern "system" fn(*const Parameters, Name, *mut usize) -> Answer,
    get_resource11: unsafe extern "system" fn(*const Parameters, Name, *mut usize) -> Answer,
    get_signed: unsafe extern "system" fn(*const Parameters, Name, *mut i32) -> Answer,
    get_whole: unsafe extern "system" fn(*const Parameters, Name, *mut u32) -> Answer,
    get_double: unsafe extern "system" fn(*const Parameters, Name, *mut f64) -> Answer,
    get_float: unsafe extern "system" fn(*const Parameters, Name, *mut f32) -> Answer,
    get_long: unsafe extern "system" fn(*const Parameters, Name, *mut u64) -> Answer,
    reset: unsafe extern "system" fn(*mut Parameters),
}

#[repr(C)]
pub struct Parameters {
    table: &'static Table,
    values: Values,
}

static TABLE: Table = Table {
    set_pointer: set::<usize>,
    set_resource12: set::<usize>,
    set_resource11: set::<usize>,
    set_signed: set::<i32>,
    set_whole: set::<u32>,
    set_double: set::<f64>,
    set_float: set::<f32>,
    set_long: set::<u64>,
    get_pointer: get::<usize>,
    get_resource12: get::<usize>,
    get_resource11: get::<usize>,
    get_signed: get::<i32>,
    get_whole: get::<u32>,
    get_double: get::<f64>,
    get_float: get::<f32>,
    get_long: get::<u64>,
    reset,
};

trait Kind: Copy {
    fn hold(self) -> Value;
    fn from(value: Value) -> Self;
}

macro_rules! kinds {
    ($($kind:ty: $hold:ident as $wide:ty, $read:ident;)*) => {$(
        impl Kind for $kind {
            fn hold(self) -> Value {
                Value::$hold(self as $wide)
            }
            fn from(value: Value) -> Self {
                value.$read() as $kind
            }
        }
    )*};
}
kinds! {
    usize: Address as usize, address;
    i32: Signed as i64, whole;
    u32: Whole as u64, whole;
    u64: Whole as u64, whole;
    f32: Real as f64, real;
    f64: Real as f64, real;
}

unsafe fn text<'a>(name: Name) -> Option<&'a str> {
    if name.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(name) }.to_str().ok()
}

unsafe extern "system" fn set<T: Kind>(object: *mut Parameters, name: Name, value: T) {
    unsafe {
        if let (Some(object), Some(name)) = (object.as_mut(), text(name)) {
            object.values.set(name, value.hold());
        }
    }
}

unsafe extern "system" fn get<T: Kind>(
    object: *const Parameters,
    name: Name,
    value: *mut T,
) -> Answer {
    unsafe {
        let (Some(object), Some(name), false) = (object.as_ref(), text(name), value.is_null())
        else {
            return WRONG;
        };
        let Some(found) = object.values.get(name) else {
            return UNKNOWN;
        };
        value.write(T::from(found));
        DONE
    }
}

unsafe extern "system" fn reset(object: *mut Parameters) {
    if let Some(object) = unsafe { object.as_mut() } {
        object.values.clear();
        describe(&mut object.values);
    }
}

fn describe(values: &mut Values) {
    for (name, value) in [
        ("SuperSampling.Available", 1),
        ("SuperSampling.NeedsUpdatedDriver", 0),
        ("SuperSampling.MinDriverVersionMajor", 0),
        ("SuperSampling.MinDriverVersionMinor", 0),
        ("SuperSampling.FeatureInitResult", DONE),
        ("SuperSamplingDenoising.Available", 0),
        ("SuperSamplingDenoising.FeatureInitResult", NOT_SUPPORTED),
        ("FrameGeneration.Available", 0),
        ("FrameGeneration.FeatureInitResult", NOT_SUPPORTED),
        ("FrameInterpolation.Available", 0),
    ] {
        values.set(name, Value::Whole(value.into()));
    }
    let sizes: unsafe extern "system" fn(*mut Parameters) -> Answer = advise_size;
    let memory: unsafe extern "system" fn(*mut Parameters) -> Answer = tell_memory;
    values.set(
        "DLSSOptimalSettingsCallback",
        Value::Address(sizes as usize),
    );
    values.set("DLSSGetStatsCallback", Value::Address(memory as usize));
}

unsafe extern "system" fn advise_size(object: *mut Parameters) -> Answer {
    let object = unsafe { object.as_mut() };
    if object.is_some_and(|object| advise(&mut object.values)) {
        DONE
    } else {
        WRONG
    }
}

unsafe extern "system" fn tell_memory(object: *mut Parameters) -> Answer {
    const USUAL: u64 = 48 << 20;
    let Some(object) = (unsafe { object.as_mut() }) else {
        return WRONG;
    };
    object.values.set("SizeInBytes", Value::Whole(USUAL));
    DONE
}

unsafe fn give_parameters(place: *mut *mut Parameters) -> Answer {
    if place.is_null() {
        return WRONG;
    }
    let mut values = Values::default();
    describe(&mut values);
    let table = &TABLE;
    unsafe { place.write(Box::into_raw(Box::new(Parameters { table, values }))) };
    DONE
}

enum Engine {
    Sgsr12(direct3d12::Upscaler),
    Sgsr11(direct3d11::Upscaler),
    Fsr(fsr::Fsr),
}

#[repr(C)]
struct Feature {
    id: u32,
    shape: Shape,
    device: Option<Own>,
    engine: Engine,
    model: Model,
    answered: Model,
    next: Option<(Model, Engine)>,
    resting: Vec<Resting>,
    images: u32,
    has_failed: bool,
}

static LOCK: Lock = Lock::new();
static NEXT: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(1);

struct Started {
    device: Option<Own>,
    model: Model,
    engine: Engine,
}

unsafe fn start12(commands: Raw, shape: Shape, wanted: Model) -> Result<Started, String> {
    unsafe {
        let device =
            (direct3d12::device_of(commands)).map_err(|error| format!("no device: {error:#x}"))?;
        let made = live::make(&device, shape, wanted, None)?;
        let (model, engine) = made.ok_or("no model")?;
        Ok(Started {
            device: Some(device),
            model,
            engine,
        })
    }
}

unsafe fn start11(context: Raw, shape: Shape, wanted: Model) -> Result<Started, String> {
    if wanted != Model::Sgsr2 {
        say("the FSR of AMD is for Direct3D 12 only: SGSR 2 in its place");
    }
    let engine = unsafe { direct3d11::Upscaler::new(context, shape) }
        .map_err(|error| format!("Direct3D 11 refuses SGSR 2: {error:#x}"))?;
    Ok(Started {
        device: None,
        model: Model::Sgsr2,
        engine: Engine::Sgsr11(engine),
    })
}

type Start = unsafe fn(Raw, Shape, Model) -> Result<Started, String>;

unsafe fn create(
    target: Raw,
    feature: u32,
    parameters: *const Parameters,
    place: *mut *mut Feature,
    start: Start,
) -> Answer {
    if feature != SUPER_SAMPLING {
        return NOT_SUPPORTED;
    }
    let Some(parameters) = (unsafe { parameters.as_ref() }) else {
        return WRONG;
    };
    if target.is_null() || place.is_null() {
        return WRONG;
    }
    let Some(shape) = Shape::from(&parameters.values) else {
        return WRONG;
    };
    let answered = live::wanted();
    let started = match unsafe { start(target, shape, answered) } {
        Ok(started) => started,
        Err(error) => {
            say(&error);
            return NOT_STARTED;
        }
    };
    let name = started.model.name();
    let ((width, height), (wide, high)) = (shape.drawn, shape.shown);
    say(&format!(
        "DLSS answered by {name}, {width}x{height} to {wide}x{high}"
    ));
    let id = NEXT.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    let feature = Feature {
        id,
        shape,
        device: started.device,
        engine: started.engine,
        model: started.model,
        answered,
        next: None,
        resting: Vec::new(),
        images: 0,
        has_failed: false,
    };
    let feature = Box::into_raw(Box::new(feature));
    let _turn = LOCK.take();
    unsafe {
        live::remember(feature);
        place.write(feature);
    }
    DONE
}

unsafe fn evaluate(target: Raw, feature: *mut Feature, parameters: *const Parameters) -> Answer {
    let _turn = LOCK.take();
    let (Some(feature), Some(parameters)) =
        (unsafe { feature.as_mut() }, unsafe { parameters.as_ref() })
    else {
        return NOT_FOUND;
    };
    let values = &parameters.values;
    let texture = |name| values.address(name) as Raw;
    let textures = Textures {
        color: texture("Color"),
        depth: texture("Depth"),
        motion: texture("MotionVectors"),
        exposure: texture("ExposureTexture"),
        output: texture("Output"),
    };
    let needed = [
        textures.color,
        textures.depth,
        textures.motion,
        textures.output,
    ];
    if target.is_null() || needed.contains(&ptr::null_mut()) {
        return MISSING;
    }
    let mut frame = Frame::from(values, &feature.shape);
    feature.images = feature.images.wrapping_add(1);
    if let Some((model, engine)) = feature.next.take() {
        say(&format!("DLSS answered by {} from now on", model.name()));
        let resting = Resting {
            model: core::mem::replace(&mut feature.model, model),
            engine: core::mem::replace(&mut feature.engine, engine),
            since: now(),
            images: feature.images,
        };
        feature.resting.push(resting);
        frame.is_reset = true;
        feature.has_failed = false;
    }
    let result = unsafe {
        match &mut feature.engine {
            Engine::Sgsr12(engine) => engine.record(target, textures, frame),
            Engine::Sgsr11(engine) => engine.record(target, textures, frame),
            Engine::Fsr(engine) => engine.record(target, textures, frame),
        }
    };
    match result {
        Ok(()) => DONE,
        Err(error) => {
            if !core::mem::replace(&mut feature.has_failed, true) {
                say(&format!("an image was not enlarged: {error:#x}"));
            }
            FAILED
        }
    }
}

unsafe fn release(feature: *mut Feature) -> Answer {
    if feature.is_null() {
        return NOT_FOUND;
    }
    let feature = {
        let _turn = LOCK.take();
        unsafe {
            live::forget(feature);
            Box::from_raw(feature)
        }
    };
    drop(feature);
    DONE
}

#[repr(C)]
pub struct Requirement {
    missing: u32,
    architecture: u32,
    system: [c_char; 255],
}

unsafe fn require(about: *const [u32; 2], place: *mut Requirement) -> Answer {
    let (Some(about), Some(place)) = (unsafe { about.as_ref() }, unsafe { place.as_mut() }) else {
        return WRONG;
    };
    let is_known = about[1] == SUPER_SAMPLING;
    place.missing = if is_known { 0 } else { 1 };
    place.architecture = 0;
    place.system = [0; 255];
    for (to, from) in place.system.iter_mut().zip(b"10.0.0") {
        *to = *from as c_char;
    }
    DONE
}

macro_rules! functions {
    ($start:ident, $($name:ident)*) => { functions!(@ $start $($name)*); };
    (@ $start:ident $init:ident $init_ext:ident $init_project:ident $shutdown:ident $shutdown1:ident
        $get:ident $allocate:ident $capabilities:ident $destroy:ident $scratch:ident
        $create:ident $release:ident $evaluate:ident $evaluate_c:ident $require:ident $populate:ident) => {
        #[no_mangle]
        extern "system" fn $init() -> Answer { DONE }
        #[no_mangle]
        extern "system" fn $init_ext() -> Answer { DONE }
        #[no_mangle]
        extern "system" fn $init_project() -> Answer { DONE }
        #[no_mangle]
        extern "system" fn $shutdown() -> Answer { DONE }
        #[no_mangle]
        extern "system" fn $shutdown1() -> Answer { DONE }
        #[no_mangle]
        unsafe extern "system" fn $get(place: *mut *mut Parameters) -> Answer {
            unsafe { give_parameters(place) }
        }
        #[no_mangle]
        unsafe extern "system" fn $allocate(place: *mut *mut Parameters) -> Answer {
            unsafe { give_parameters(place) }
        }
        #[no_mangle]
        unsafe extern "system" fn $capabilities(place: *mut *mut Parameters) -> Answer {
            unsafe { give_parameters(place) }
        }
        #[no_mangle]
        unsafe extern "system" fn $destroy(object: *mut Parameters) -> Answer {
            if object.is_null() {
                return WRONG;
            }
            drop(unsafe { Box::from_raw(object) });
            DONE
        }
        #[no_mangle]
        unsafe extern "system" fn $scratch(_: u32, _: *const Parameters, size: *mut usize) -> Answer {
            if let Some(size) = unsafe { size.as_mut() } {
                *size = 0;
            }
            DONE
        }
        #[no_mangle]
        unsafe extern "system" fn $create(
            target: Raw, feature: u32, parameters: *const Parameters, place: *mut *mut Feature,
        ) -> Answer {
            unsafe { create(target, feature, parameters, place, $start) }
        }
        #[no_mangle]
        unsafe extern "system" fn $release(feature: *mut Feature) -> Answer {
            unsafe { release(feature) }
        }
        #[no_mangle]
        unsafe extern "system" fn $evaluate(
            target: Raw, feature: *mut Feature, parameters: *const Parameters, _: *const c_void,
        ) -> Answer {
            unsafe { evaluate(target, feature, parameters) }
        }
        #[no_mangle]
        unsafe extern "system" fn $evaluate_c(
            target: Raw, feature: *mut Feature, parameters: *const Parameters, _: *const c_void,
        ) -> Answer {
            unsafe { evaluate(target, feature, parameters) }
        }
        #[no_mangle]
        unsafe extern "system" fn $require(_: Raw, about: *const [u32; 2], place: *mut Requirement) -> Answer {
            unsafe { require(about, place) }
        }
        #[no_mangle]
        unsafe extern "system" fn $populate(object: *mut Parameters) -> Answer {
            let Some(object) = (unsafe { object.as_mut() }) else {
                return WRONG;
            };
            describe(&mut object.values);
            DONE
        }
    };
}

functions! { start12,
    NVSDK_NGX_D3D12_Init NVSDK_NGX_D3D12_Init_Ext NVSDK_NGX_D3D12_Init_ProjectID
    NVSDK_NGX_D3D12_Shutdown NVSDK_NGX_D3D12_Shutdown1
    NVSDK_NGX_D3D12_GetParameters NVSDK_NGX_D3D12_AllocateParameters
    NVSDK_NGX_D3D12_GetCapabilityParameters NVSDK_NGX_D3D12_DestroyParameters
    NVSDK_NGX_D3D12_GetScratchBufferSize NVSDK_NGX_D3D12_CreateFeature
    NVSDK_NGX_D3D12_ReleaseFeature NVSDK_NGX_D3D12_EvaluateFeature
    NVSDK_NGX_D3D12_EvaluateFeature_C NVSDK_NGX_D3D12_GetFeatureRequirements
    NVSDK_NGX_D3D12_PopulateParameters_Impl
}

functions! { start11,
    NVSDK_NGX_D3D11_Init NVSDK_NGX_D3D11_Init_Ext NVSDK_NGX_D3D11_Init_ProjectID
    NVSDK_NGX_D3D11_Shutdown NVSDK_NGX_D3D11_Shutdown1
    NVSDK_NGX_D3D11_GetParameters NVSDK_NGX_D3D11_AllocateParameters
    NVSDK_NGX_D3D11_GetCapabilityParameters NVSDK_NGX_D3D11_DestroyParameters
    NVSDK_NGX_D3D11_GetScratchBufferSize NVSDK_NGX_D3D11_CreateFeature
    NVSDK_NGX_D3D11_ReleaseFeature NVSDK_NGX_D3D11_EvaluateFeature
    NVSDK_NGX_D3D11_EvaluateFeature_C NVSDK_NGX_D3D11_GetFeatureRequirements
    NVSDK_NGX_D3D11_PopulateParameters_Impl
}

#[no_mangle]
extern "system" fn NVSDK_NGX_UpdateFeature() -> Answer {
    DONE
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! AAudio engine. Declarations follow `aaudio/AAudio.h` of the NDK.

use crate::errno::ENODEV;
use crate::params::Config;
use crate::pcm::{End, Engine};
use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[repr(C)]
struct Builder {
    _opaque: [u8; 0],
}

#[repr(C)]
struct Stream {
    _opaque: [u8; 0],
}

type DataCallback = unsafe extern "C" fn(*mut Stream, *mut c_void, *mut c_void, i32) -> i32;
type ErrorCallback = unsafe extern "C" fn(*mut Stream, *mut c_void, i32);

const OK: i32 = 0;
const DIRECTION_OUTPUT: i32 = 0;
const DIRECTION_INPUT: i32 = 1;
const SHARING_MODE_EXCLUSIVE: i32 = 0;
const PERFORMANCE_MODE_LOW_LATENCY: i32 = 12;
const USAGE_GAME: i32 = 14;
const CALLBACK_RESULT_CONTINUE: i32 = 0;
const CALLBACK_RESULT_STOP: i32 = 1;

#[link(name = "aaudio")]
extern "C" {
    fn AAudio_createStreamBuilder(builder: *mut *mut Builder) -> i32;
    fn AAudioStreamBuilder_setDirection(builder: *mut Builder, direction: i32);
    fn AAudioStreamBuilder_setSharingMode(builder: *mut Builder, mode: i32);
    fn AAudioStreamBuilder_setPerformanceMode(builder: *mut Builder, mode: i32);
    fn AAudioStreamBuilder_setUsage(builder: *mut Builder, usage: i32);
    fn AAudioStreamBuilder_setSampleRate(builder: *mut Builder, rate: i32);
    fn AAudioStreamBuilder_setChannelCount(builder: *mut Builder, channels: i32);
    fn AAudioStreamBuilder_setFormat(builder: *mut Builder, format: i32);
    fn AAudioStreamBuilder_setDataCallback(
        builder: *mut Builder,
        callback: DataCallback,
        user: *mut c_void,
    );
    fn AAudioStreamBuilder_setErrorCallback(
        builder: *mut Builder,
        callback: ErrorCallback,
        user: *mut c_void,
    );
    fn AAudioStreamBuilder_openStream(builder: *mut Builder, stream: *mut *mut Stream) -> i32;
    fn AAudioStreamBuilder_delete(builder: *mut Builder) -> i32;
    fn AAudioStream_requestStart(stream: *mut Stream) -> i32;
    fn AAudioStream_close(stream: *mut Stream) -> i32;
    fn AAudioStream_getFramesPerBurst(stream: *mut Stream) -> i32;
    fn AAudioStream_getBufferCapacityInFrames(stream: *mut Stream) -> i32;
    fn AAudioStream_setBufferSizeInFrames(stream: *mut Stream, frames: i32) -> i32;
    fn AAudioStream_getXRunCount(stream: *mut Stream) -> i32;
}

/// What the callbacks see of a stream.
///
/// The NDK does not promise that no callback runs once `AAudioStream_close` has
/// returned. The gate itself, about a hundred bytes per opened stream, is
/// therefore never freed; its ring is, once no callback can reach it.
struct Gate {
    open: AtomicBool,
    busy: AtomicBool,
    disconnected: AtomicBool,
    frame_bytes: usize,
    end: UnsafeCell<Option<End>>,
}

// SAFETY: `end` is accessed by the data callback between setting `busy` and
// clearing it, only if `open`, and by `Gate::close` once `open` is false and
// `busy` was seen false. The sequentially consistent order of these flags makes
// the two accesses exclusive. AAudio never runs two callbacks of a stream at a
// time.
unsafe impl Sync for Gate {}

impl Gate {
    fn render(&self, audio: *mut u8, frames: i32) -> i32 {
        let bytes = usize::try_from(frames).unwrap_or(0) * self.frame_bytes;
        self.busy.store(true, Ordering::SeqCst);
        let result = if self.open.load(Ordering::SeqCst) {
            // SAFETY: exclusive access as explained above; the buffer holds
            // `frames` frames of the format requested at creation.
            unsafe {
                match &mut *self.end.get() {
                    Some(End::Playback(consumer)) => {
                        ptr::write_bytes(audio, 0, bytes);
                        consumer.read(std::slice::from_raw_parts_mut(audio, bytes));
                    }
                    Some(End::Capture(producer)) => {
                        producer.write(std::slice::from_raw_parts(audio, bytes));
                    }
                    None => {}
                }
            }
            CALLBACK_RESULT_CONTINUE
        } else {
            CALLBACK_RESULT_STOP
        };
        self.busy.store(false, Ordering::SeqCst);
        result
    }

    /// Waits for the callback in progress, at most a few milliseconds, then
    /// frees the ring.
    fn close(&self) {
        self.open.store(false, Ordering::SeqCst);
        while self.busy.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_micros(200));
        }
        // SAFETY: no callback accesses `end` any more, see above.
        drop(unsafe { (*self.end.get()).take() });
    }
}

pub struct AAudio {
    stream: *mut Stream,
    gate: &'static Gate,
    started: bool,
    burst: i32,
    buffer: i32,
    underruns: i32,
}

/// # Safety
/// Called by AAudio with the `Gate` given to the builder and a buffer of
/// `frames` frames.
unsafe extern "C" fn on_data(
    _: *mut Stream,
    user: *mut c_void,
    audio: *mut c_void,
    frames: i32,
) -> i32 {
    // SAFETY: gates are never freed.
    unsafe { &*user.cast::<Gate>() }.render(audio.cast(), frames)
}

/// # Safety
/// Called by AAudio with the `Gate` given to the builder. The stream must not
/// be closed from here, only marked.
unsafe extern "C" fn on_error(_: *mut Stream, user: *mut c_void, _: i32) {
    // SAFETY: gates are never freed.
    let gate = unsafe { &*user.cast::<Gate>() };
    gate.disconnected.store(true, Ordering::Release);
}

/// Extra latency requested by the player, in milliseconds.
fn requested_latency() -> u32 {
    std::env::var("DIRECTEC_AUDIO_BUFFER_MS")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(0)
}

impl Engine for AAudio {
    fn open(config: &Config, end: End) -> Result<Self, i32> {
        let direction = match end {
            End::Playback(_) => DIRECTION_OUTPUT,
            End::Capture(_) => DIRECTION_INPUT,
        };
        let gate: &'static Gate = Box::leak(Box::new(Gate {
            open: AtomicBool::new(true),
            busy: AtomicBool::new(false),
            disconnected: AtomicBool::new(false),
            frame_bytes: config.frame_bytes(),
            end: UnsafeCell::new(Some(end)),
        }));
        let user = ptr::from_ref(gate).cast_mut().cast::<c_void>();
        let mut stream = ptr::null_mut();
        // SAFETY: the builder is created, used and deleted here; the user
        // pointer is valid for ever.
        let result = unsafe {
            let mut builder = ptr::null_mut();
            let mut result = AAudio_createStreamBuilder(&mut builder);
            if result == OK {
                AAudioStreamBuilder_setDirection(builder, direction);
                // AAudio falls back to shared and slower modes by itself.
                AAudioStreamBuilder_setSharingMode(builder, SHARING_MODE_EXCLUSIVE);
                AAudioStreamBuilder_setPerformanceMode(builder, PERFORMANCE_MODE_LOW_LATENCY);
                AAudioStreamBuilder_setUsage(builder, USAGE_GAME);
                AAudioStreamBuilder_setSampleRate(builder, config.rate as i32);
                AAudioStreamBuilder_setChannelCount(builder, config.channels as i32);
                AAudioStreamBuilder_setFormat(builder, config.format.aaudio());
                AAudioStreamBuilder_setDataCallback(builder, on_data, user);
                AAudioStreamBuilder_setErrorCallback(builder, on_error, user);
                result = AAudioStreamBuilder_openStream(builder, &mut stream);
                AAudioStreamBuilder_delete(builder);
            }
            result
        };
        if result != OK || stream.is_null() {
            gate.close();
            return Err(ENODEV);
        }
        // SAFETY: `stream` was just opened and is closed only by `drop`.
        let (burst, capacity) = unsafe {
            (
                AAudioStream_getFramesPerBurst(stream).max(1),
                AAudioStream_getBufferCapacityInFrames(stream),
            )
        };
        let extra = (config.rate * requested_latency().min(200) / 1000) as i32;
        let wanted = (burst * 2).max(extra).min(capacity);
        // SAFETY: as above.
        let buffer = unsafe { AAudioStream_setBufferSizeInFrames(stream, wanted) };
        Ok(Self {
            stream,
            gate,
            started: false,
            burst,
            buffer: if buffer > 0 { buffer } else { wanted },
            underruns: 0,
        })
    }

    fn start(&mut self) -> Result<(), i32> {
        if self.started {
            return Ok(());
        }
        // SAFETY: the stream is open.
        if unsafe { AAudioStream_requestStart(self.stream) } != OK {
            return Err(ENODEV);
        }
        self.started = true;
        Ok(())
    }

    fn is_disconnected(&self) -> bool {
        self.gate.disconnected.load(Ordering::Acquire)
    }

    /// Starts from the lowest latency and adds one burst per underrun period.
    fn maintain(&mut self) {
        // SAFETY: the stream is open.
        let underruns = unsafe { AAudioStream_getXRunCount(self.stream) };
        if underruns <= self.underruns {
            return;
        }
        self.underruns = underruns;
        // SAFETY: as above; AAudio limits the value to the capacity.
        let buffer =
            unsafe { AAudioStream_setBufferSizeInFrames(self.stream, self.buffer + self.burst) };
        if buffer > 0 {
            self.buffer = buffer;
        }
    }
}

impl Drop for AAudio {
    fn drop(&mut self) {
        // SAFETY: the stream is open and not used after this call.
        unsafe { AAudioStream_close(self.stream) };
        self.gate.close();
    }
}

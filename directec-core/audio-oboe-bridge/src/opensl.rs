// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! OpenSL ES engine, for the phones whose AAudio crackles. Declarations follow
//! `SLES/OpenSLES.h` and `SLES/OpenSLES_Android.h` of the NDK.
//!
//! It only plays. Android moves the sound to a new output by itself, and the
//! interface tells nothing about underruns: the latency is fixed.

use crate::errno::ENODEV;
use crate::gate::{requested_latency, Gate};
use crate::params::{Config, Format};
use crate::pcm::{End, Engine};
use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

type SlResult = u32;
type InterfaceId = *const c_void;
/// Never null: what Android gives through a pointer is an `Option` of these, `None` when it
/// gives nothing.
type Handle<T> = NonNull<*const T>;
type Object = Handle<ObjectTable>;
type EngineItf = Handle<EngineTable>;
type PlayItf = Handle<PlayTable>;
type QueueItf = Handle<QueueTable>;
/// A function that is not used.
type Other = *const c_void;

#[repr(C)]
struct ObjectTable {
    realize: unsafe extern "C" fn(Object, u32) -> SlResult,
    _resume: Other,
    _get_state: Other,
    get_interface: unsafe extern "C" fn(Object, InterfaceId, *mut c_void) -> SlResult,
    _register_callback: Other,
    _abort: Other,
    destroy: unsafe extern "C" fn(Object),
}

#[repr(C)]
struct EngineTable {
    _create_led_device: Other,
    _create_vibra_device: Other,
    create_audio_player: unsafe extern "C" fn(
        EngineItf,
        *mut Option<Object>,
        *const Data,
        *const Data,
        u32,
        *const InterfaceId,
        *const u32,
    ) -> SlResult,
    _create_audio_recorder: Other,
    _create_midi_player: Other,
    _create_listener: Other,
    _create_3d_group: Other,
    create_output_mix: unsafe extern "C" fn(
        EngineItf,
        *mut Option<Object>,
        u32,
        *const InterfaceId,
        *const u32,
    ) -> SlResult,
}

#[repr(C)]
struct PlayTable {
    set_play_state: unsafe extern "C" fn(PlayItf, u32) -> SlResult,
}

#[repr(C)]
struct QueueTable {
    enqueue: unsafe extern "C" fn(QueueItf, *const c_void, u32) -> SlResult,
    _clear: Other,
    _get_state: Other,
    register_callback: unsafe extern "C" fn(QueueItf, QueueCallback, *mut c_void) -> SlResult,
}

type QueueCallback = unsafe extern "C" fn(QueueItf, *mut c_void);

/// `SLDataSource` and `SLDataSink`
#[repr(C)]
struct Data {
    locator: *const c_void,
    format: *const c_void,
}

/// `SLDataLocator_AndroidSimpleBufferQueue`
#[repr(C)]
struct QueueLocator {
    kind: u32,
    buffers: u32,
}

/// `SLDataLocator_OutputMix`
#[repr(C)]
struct MixLocator {
    kind: u32,
    mix: Object,
}

/// `SLAndroidDataFormat_PCM_EX`
#[repr(C)]
struct PcmFormat {
    kind: u32,
    channels: u32,
    millihertz: u32,
    bits: u32,
    container: u32,
    speakers: u32,
    order: u32,
    representation: u32,
}

const SUCCESS: SlResult = 0;
const FALSE: u32 = 0;
const TRUE: u32 = 1;
const LOCATOR_OUTPUT_MIX: u32 = 4;
const LOCATOR_SIMPLE_QUEUE: u32 = 0x8000_07BD;
const FORMAT_PCM_EX: u32 = 4;
const LITTLE_ENDIAN: u32 = 2;
const SIGNED_INT: u32 = 1;
const FLOAT: u32 = 3;
const FRONT_LEFT: u32 = 1;
const FRONT_RIGHT: u32 = 2;
const FRONT_CENTER: u32 = 4;
const PLAYING: u32 = 3;

#[link(name = "OpenSLES")]
extern "C" {
    static SL_IID_ENGINE: InterfaceId;
    static SL_IID_PLAY: InterfaceId;
    static SL_IID_ANDROIDSIMPLEBUFFERQUEUE: InterfaceId;

    fn slCreateEngine(
        engine: *mut Option<Object>,
        options: u32,
        option_list: *const c_void,
        interfaces: u32,
        ids: *const InterfaceId,
        required: *const u32,
    ) -> SlResult;
}

/// # Safety
/// `create` gives an object of OpenSL ES when it succeeds.
unsafe fn realized(create: impl FnOnce(*mut Option<Object>) -> SlResult) -> Option<Object> {
    let mut created = None;
    if create(&mut created) != SUCCESS {
        return None;
    }
    let object = created?;
    // SAFETY: the object was just created; it is not used after `destroy`.
    unsafe {
        if ((*object.read()).realize)(object, FALSE) == SUCCESS {
            return Some(object);
        }
        ((*object.read()).destroy)(object);
    }
    None
}

/// # Safety
/// `object` is realized and `id` is the interface that `T` stands for.
unsafe fn interface<T>(object: Object, id: InterfaceId) -> Option<Handle<T>> {
    let mut found: Option<Handle<T>> = None;
    // SAFETY: as promised by the caller.
    let result = unsafe { ((*object.read()).get_interface)(object, id, (&raw mut found).cast()) };
    found.filter(|_| result == SUCCESS)
}

/// Android wants one engine per process. It is kept until the end.
struct Outputs {
    engine: EngineItf,
    mix: Object,
}

// SAFETY: OpenSL ES is thread-safe unless asked otherwise.
unsafe impl Send for Outputs {}
// SAFETY: as above.
unsafe impl Sync for Outputs {}

fn outputs() -> Option<&'static Outputs> {
    static OUTPUTS: OnceLock<Option<Outputs>> = OnceLock::new();
    let open = || {
        // SAFETY: every object is realized before its interfaces are asked for.
        unsafe {
            let object = realized(|object| {
                slCreateEngine(object, 0, ptr::null(), 0, ptr::null(), ptr::null())
            })?;
            let engine = interface::<EngineTable>(object, SL_IID_ENGINE)?;
            let mix = realized(|mix| {
                ((*engine.read()).create_output_mix)(engine, mix, 0, ptr::null(), ptr::null())
            })?;
            Some(Outputs { engine, mix })
        }
    };
    OUTPUTS.get_or_init(open).as_ref()
}

/// Buffers played in turn. Like the gate, never freed: 80 KB at most for each stream that a
/// program opens, and few open more than one.
struct Feed {
    gate: &'static Gate,
    buffers: Box<[UnsafeCell<Box<[u8]>>]>,
    next: AtomicUsize,
}

// SAFETY: a buffer is only written once Android is done with it, by the callback, or
// before the first one. Android never runs two callbacks of a queue at a time.
unsafe impl Sync for Feed {}

impl Feed {
    /// Fills the oldest buffer and gives it to the queue.
    ///
    /// # Safety
    /// The queue is alive, is done with that buffer, and no other call is in progress.
    unsafe fn push(&self, queue: QueueItf) -> bool {
        let index = self.next.load(Ordering::Relaxed);
        self.next
            .store((index + 1) % self.buffers.len(), Ordering::Relaxed);
        // SAFETY: as promised by the caller.
        unsafe {
            let buffer = &mut *self.buffers[index].get();
            self.gate.render(buffer.as_mut_ptr(), buffer.len())
                && ((*queue.read()).enqueue)(queue, buffer.as_ptr().cast(), buffer.len() as u32)
                    == SUCCESS
        }
    }
}

/// # Safety
/// Called by OpenSL ES with the `Feed` given with it, each time a buffer was played.
unsafe extern "C" fn on_played(queue: QueueItf, user: *mut c_void) {
    // SAFETY: feeds are never freed; one buffer was just given back.
    unsafe { (*user.cast::<Feed>()).push(queue) };
}

pub struct OpenSl {
    player: Object,
    play: PlayItf,
    queue: QueueItf,
    feed: &'static Feed,
    started: bool,
}

/// Length of a buffer.
const BUFFER_MS: u32 = 5;
/// Fewer crackle on the phones this engine is for.
const LEAST_BUFFERS: u32 = 4;

impl Engine for OpenSl {
    fn open(config: &Config, end: End) -> Result<Self, i32> {
        if matches!(end, End::Capture(_)) {
            return Err(ENODEV);
        }
        let outputs = outputs().ok_or(ENODEV)?;
        let count = LEAST_BUFFERS + requested_latency().min(200) / BUFFER_MS;
        let frames = (config.rate * BUFFER_MS / 1000).max(1) as usize;
        let bits = config.format.bytes() as u32 * 8;
        let format = PcmFormat {
            kind: FORMAT_PCM_EX,
            channels: config.channels,
            millihertz: config.rate * 1000,
            bits,
            container: bits,
            speakers: match config.channels {
                1 => FRONT_CENTER,
                2 => FRONT_LEFT | FRONT_RIGHT,
                _ => return Err(ENODEV),
            },
            order: LITTLE_ENDIAN,
            representation: match config.format {
                Format::Float => FLOAT,
                Format::S16 | Format::S24Packed | Format::S32 => SIGNED_INT,
            },
        };
        let from = QueueLocator {
            kind: LOCATOR_SIMPLE_QUEUE,
            buffers: count,
        };
        let to = MixLocator {
            kind: LOCATOR_OUTPUT_MIX,
            mix: outputs.mix,
        };
        let source = Data {
            locator: ptr::from_ref(&from).cast(),
            format: ptr::from_ref(&format).cast(),
        };
        let sink = Data {
            locator: ptr::from_ref(&to).cast(),
            format: ptr::null(),
        };
        // SAFETY: the engine lives for ever; what the descriptions point to outlives the call.
        let player = unsafe {
            let ids = [SL_IID_ANDROIDSIMPLEBUFFERQUEUE];
            realized(|player| {
                ((*outputs.engine.read()).create_audio_player)(
                    outputs.engine,
                    player,
                    &source,
                    &sink,
                    1,
                    ids.as_ptr(),
                    &TRUE,
                )
            })
        }
        .ok_or(ENODEV)?;
        // SAFETY: the player is realized and has these interfaces.
        let found = unsafe {
            interface::<PlayTable>(player, SL_IID_PLAY).zip(interface::<QueueTable>(
                player,
                SL_IID_ANDROIDSIMPLEBUFFERQUEUE,
            ))
        };
        let Some((play, queue)) = found else {
            // SAFETY: not used any more.
            unsafe { ((*player.read()).destroy)(player) };
            return Err(ENODEV);
        };
        let bytes = frames * config.frame_bytes();
        let buffer = || UnsafeCell::new(vec![0; bytes].into_boxed_slice());
        let feed: &'static Feed = Box::leak(Box::new(Feed {
            gate: Gate::new(config.frame_bytes(), end),
            buffers: (0..count).map(|_| buffer()).collect(),
            next: AtomicUsize::new(0),
        }));
        let new = Self {
            player,
            play,
            queue,
            feed,
            started: false,
        };
        let user = ptr::from_ref(feed).cast_mut().cast();
        // SAFETY: the player is stopped, as the registration requires.
        if unsafe { ((*queue.read()).register_callback)(queue, on_played, user) } != SUCCESS {
            return Err(ENODEV);
        }
        Ok(new)
    }

    fn start(&mut self) -> Result<(), i32> {
        if self.started {
            return Ok(());
        }
        // SAFETY: nothing plays yet, hence there is no callback, and all buffers are free.
        let is_playing = unsafe {
            (0..self.feed.buffers.len()).all(|_| self.feed.push(self.queue))
                && ((*self.play.read()).set_play_state)(self.play, PLAYING) == SUCCESS
        };
        if !is_playing {
            return Err(ENODEV);
        }
        self.started = true;
        Ok(())
    }

    fn is_disconnected(&self) -> bool {
        false
    }
}

impl Drop for OpenSl {
    fn drop(&mut self) {
        // Callbacks do not give buffers any more.
        self.feed.gate.close();
        // SAFETY: the player is not used after this call.
        unsafe { ((*self.player.read()).destroy)(self.player) };
    }
}

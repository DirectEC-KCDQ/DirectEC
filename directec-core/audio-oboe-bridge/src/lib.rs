// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! `libasound.so` as seen by Wine, on top of AAudio or OpenSL ES.
//!
//! Written from the public ALSA interface, limited to what `winealsa.so`
//! imports. Sound crosses a lock-free ring between Wine's timer thread and the
//! real-time callback of Android.
//!
//! Differences with a sound card, all in favour of uninterrupted playback:
//!
//! - an underrun plays silence and the stream keeps running, instead of
//!   stopping until the program recovers it;
//! - when the output disappears (headphones unplugged) the stream is reopened
//!   on the new one, and samples are discarded in the meantime;
//! - every stream behaves as opened with `SND_PCM_NONBLOCK`, which is how Wine
//!   opens them;
//! - recording is refused unless `DIRECTEC_MICROPHONE=1`, set by the application
//!   once the player has granted the permission;
//! - there is no MIDI sequencer: Wine then reports no MIDI device.

pub mod gate;
pub mod params;
pub mod pcm;
pub mod ring;

/// Error numbers of the ALSA interface, returned negated.
pub mod errno {
    pub const EINTR: i32 = 4;
    pub const ENOENT: i32 = 2;
    pub const EAGAIN: i32 = 11;
    pub const EACCES: i32 = 13;
    pub const ENODEV: i32 = 19;
    pub const EINVAL: i32 = 22;
    pub const EPIPE: i32 = 32;
    pub const EBADFD: i32 = 77;
    pub const ESTRPIPE: i32 = 86;
}

#[cfg(target_os = "android")]
mod aaudio;
#[cfg(target_os = "android")]
mod alsa;
#[cfg(target_os = "android")]
mod opensl;
#[cfg(target_os = "android")]
mod output;

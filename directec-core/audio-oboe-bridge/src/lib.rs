// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

pub mod gate;
pub mod params;
pub mod pcm;
pub mod ring;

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

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![allow(clippy::missing_safety_doc)]

use crate::errno::{EACCES, EINVAL, ENODEV, ENOENT};
use crate::output::Output;
use crate::params::{silence, Format, HwParams, SwParams, MAX_CHANNELS, MAX_RATE, MIN_RATE};
use crate::pcm::{Direction, Pcm};
use libc::{c_char, c_int, c_long, c_uint, c_ulong, c_void, size_t};
use std::ptr;

type Stream = Pcm<Output>;

const ACCESS_RW_INTERLEAVED: c_int = 3;

fn status(result: Result<(), i32>) -> c_int {
    result.map_or_else(|error| -error, |()| 0)
}

fn frames(result: Result<u64, i32>) -> c_long {
    result.map_or_else(|error| c_long::from(-error), |count| count as c_long)
}

unsafe fn store<T>(target: *mut T, value: T) {
    if !target.is_null() {
        unsafe { target.write(value) };
    }
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_open(
    pcm: *mut *mut Stream,
    _name: *const c_char,
    direction: c_int,
    _mode: c_int,
) -> c_int {
    let direction = match direction {
        0 => Direction::Playback,
        1 if std::env::var_os("DIRECTEC_MICROPHONE").is_some_and(|v| v == "1") => {
            Direction::Capture
        }
        1 => return -EACCES,
        _ => return -EINVAL,
    };
    if pcm.is_null() {
        return -EINVAL;
    }
    unsafe { pcm.write(Box::into_raw(Box::new(Stream::new(direction)))) };
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_close(pcm: *mut Stream) -> c_int {
    if pcm.is_null() {
        return -EINVAL;
    }
    drop(unsafe { Box::from_raw(pcm) });
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_card_next(card: *mut c_int) -> c_int {
    unsafe { store(card, -1) };
    0
}

#[no_mangle]
pub extern "C" fn snd_strerror(error: c_int) -> *const c_char {
    unsafe { libc::strerror(error.saturating_abs()) }
}

#[no_mangle]
pub extern "C" fn snd_pcm_hw_params_sizeof() -> size_t {
    size_of::<HwParams>()
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_any(_: *mut Stream, params: *mut HwParams) -> c_int {
    unsafe { params.write(HwParams::default()) };
    0
}

#[no_mangle]
pub extern "C" fn snd_pcm_hw_params_set_access(
    _: *mut Stream,
    _: *mut HwParams,
    access: c_int,
) -> c_int {
    if access == ACCESS_RW_INTERLEAVED {
        0
    } else {
        -EINVAL
    }
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_set_format(
    _: *mut Stream,
    params: *mut HwParams,
    format: c_int,
) -> c_int {
    status(unsafe { &mut *params }.set_format(format))
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_set_channels(
    _: *mut Stream,
    params: *mut HwParams,
    channels: c_uint,
) -> c_int {
    status(unsafe { &mut *params }.set_channels(channels))
}

macro_rules! near {
    ($($name:ident: $value:ty => $method:ident;)*) => {$(
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            _: *mut Stream,
            params: *mut HwParams,
            value: *mut $value,
            direction: *mut c_int,
        ) -> c_int {
            unsafe {
                let retained = (*params).$method(*value);
                *value = retained;
                store(direction, 0);
            }
            0
        }
    )*};
}

near! {
    snd_pcm_hw_params_set_rate_near: c_uint => set_rate_near;
    snd_pcm_hw_params_set_period_time_near: c_uint => set_period_time_near;
    snd_pcm_hw_params_set_periods_near: c_uint => set_periods_near;
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_set_buffer_size_near(
    _: *mut Stream,
    params: *mut HwParams,
    value: *mut c_ulong,
) -> c_int {
    unsafe { *value = (*params).set_buffer_size_near(*value) };
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_get_period_size(
    params: *const HwParams,
    value: *mut c_ulong,
    direction: *mut c_int,
) -> c_int {
    unsafe {
        store(value, (*params).period_frames());
        store(direction, 0);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_get_buffer_size(
    params: *const HwParams,
    value: *mut c_ulong,
) -> c_int {
    unsafe { store(value, (*params).buffer_frames()) };
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_get_channels_min(
    _: *const HwParams,
    value: *mut c_uint,
) -> c_int {
    unsafe { store(value, 1) };
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_get_channels_max(
    _: *const HwParams,
    value: *mut c_uint,
) -> c_int {
    unsafe { store(value, MAX_CHANNELS) };
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_get_rate_min(
    _: *const HwParams,
    value: *mut c_uint,
    direction: *mut c_int,
) -> c_int {
    unsafe {
        store(value, MIN_RATE);
        store(direction, 0);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_get_rate_max(
    _: *const HwParams,
    value: *mut c_uint,
    direction: *mut c_int,
) -> c_int {
    unsafe {
        store(value, MAX_RATE);
        store(direction, 0);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params(pcm: *mut Stream, params: *mut HwParams) -> c_int {
    let (pcm, params) = unsafe { (&mut *pcm, &*params) };
    status(params.config().and_then(|config| pcm.configure(config)))
}

pub type FormatMask = u64;

#[no_mangle]
pub extern "C" fn snd_pcm_format_mask_sizeof() -> size_t {
    size_of::<FormatMask>()
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_hw_params_get_format_mask(
    _: *mut HwParams,
    mask: *mut FormatMask,
) {
    let supported = Format::ALL
        .iter()
        .fold(0, |bits, format| bits | 1 << format.alsa());
    unsafe { store(mask, supported) };
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_format_mask_test(mask: *const FormatMask, format: c_int) -> c_int {
    let mask = unsafe { *mask };
    c_int::from((0..64).contains(&format) && mask >> format & 1 == 1)
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_format_set_silence(
    format: c_int,
    data: *mut c_void,
    samples: c_uint,
) -> c_int {
    let Some((bytes, value)) = silence(format) else {
        return -EINVAL;
    };
    unsafe { ptr::write_bytes(data.cast::<u8>(), value, samples as usize * bytes) };
    0
}

#[no_mangle]
pub extern "C" fn snd_pcm_sw_params_sizeof() -> size_t {
    size_of::<SwParams>()
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_sw_params_current(
    pcm: *mut Stream,
    params: *mut SwParams,
) -> c_int {
    unsafe { params.write((*pcm).software) };
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_sw_params_set_start_threshold(
    _: *mut Stream,
    params: *mut SwParams,
    frames: c_ulong,
) -> c_int {
    unsafe { (*params).start_threshold = frames };
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_sw_params_set_stop_threshold(
    _: *mut Stream,
    params: *mut SwParams,
    frames: c_ulong,
) -> c_int {
    unsafe { (*params).stop_threshold = frames };
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_sw_params(pcm: *mut Stream, params: *mut SwParams) -> c_int {
    unsafe { (*pcm).software = *params };
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_prepare(pcm: *mut Stream) -> c_int {
    status(unsafe { &mut *pcm }.prepare())
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_drop(pcm: *mut Stream) -> c_int {
    status(unsafe { &mut *pcm }.drop_frames())
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_reset(pcm: *mut Stream) -> c_int {
    unsafe { &mut *pcm }.discard();
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_state(pcm: *mut Stream) -> c_int {
    unsafe { &*pcm }.state() as c_int
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_avail_update(pcm: *mut Stream) -> c_long {
    frames(unsafe { &mut *pcm }.available())
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_writei(
    pcm: *mut Stream,
    data: *const c_void,
    count: c_ulong,
) -> c_long {
    unsafe {
        let pcm = &mut *pcm;
        let bytes = count as usize * pcm.frame_bytes();
        frames(pcm.write(slice(data, bytes)))
    }
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_readi(
    pcm: *mut Stream,
    data: *mut c_void,
    count: c_ulong,
) -> c_long {
    unsafe {
        let pcm = &mut *pcm;
        let bytes = count as usize * pcm.frame_bytes();
        if bytes == 0 {
            return frames(pcm.read(&mut []));
        }
        frames(pcm.read(std::slice::from_raw_parts_mut(data.cast(), bytes)))
    }
}

unsafe fn slice<'a>(data: *const c_void, bytes: usize) -> &'a [u8] {
    if bytes == 0 {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(data.cast(), bytes) }
}

#[no_mangle]
pub extern "C" fn snd_pcm_rewind(_: *mut Stream, _: c_ulong) -> c_long {
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_pcm_recover(pcm: *mut Stream, error: c_int, _: c_int) -> c_int {
    status(unsafe { &mut *pcm }.recover(error))
}

macro_rules! absent {
    ($($name:ident => $result:expr;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $name() -> c_long {
            $result as c_long
        }
    )*};
}

const OPAQUE_SIZE: usize = 64;

absent! {
    snd_card_get_name => -ENODEV;
    snd_ctl_open => -ENODEV;
    snd_ctl_close => 0;
    snd_ctl_pcm_info => -ENODEV;
    snd_ctl_pcm_next_device => -ENODEV;
    snd_pcm_info_sizeof => OPAQUE_SIZE;
    snd_pcm_info_get_name => 0;
    snd_pcm_info_set_device => 0;
    snd_pcm_info_set_stream => 0;
    snd_pcm_info_set_subdevice => 0;

    snd_midi_event_new => -ENODEV;
    snd_midi_event_init => 0;
    snd_midi_event_free => 0;
    snd_midi_event_encode_byte => -ENODEV;

    snd_seq_open => -ENOENT;
    snd_seq_close => 0;
    snd_seq_client_info_sizeof => OPAQUE_SIZE;
    snd_seq_client_info_get_client => 0;
    snd_seq_client_info_get_name => 0;
    snd_seq_client_info_get_type => 0;
    snd_seq_client_info_set_client => 0;
    snd_seq_connect_from => -ENODEV;
    snd_seq_connect_to => -ENODEV;
    snd_seq_create_simple_port => -ENODEV;
    snd_seq_delete_simple_port => -ENODEV;
    snd_seq_disconnect_from => -ENODEV;
    snd_seq_event_input => -ENODEV;
    snd_seq_event_input_pending => 0;
    snd_seq_event_output_direct => -ENODEV;
    snd_seq_free_event => 0;
    snd_seq_poll_descriptors => 0;
    snd_seq_poll_descriptors_count => 0;
    snd_seq_port_info_sizeof => OPAQUE_SIZE;
    snd_seq_port_info_get_addr => 0;
    snd_seq_port_info_get_capability => 0;
    snd_seq_port_info_get_name => 0;
    snd_seq_port_info_get_port => 0;
    snd_seq_port_info_get_type => 0;
    snd_seq_port_info_set_client => 0;
    snd_seq_port_info_set_port => 0;
    snd_seq_query_next_client => -ENOENT;
    snd_seq_query_next_port => -ENOENT;
    snd_seq_set_client_name => -ENODEV;
}

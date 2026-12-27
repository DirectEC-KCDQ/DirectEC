// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use directec_passage::{universal, Library};
use std::arch::naked_asm;
use std::ffi::{CStr, CString};
use std::sync::atomic::{AtomicUsize, Ordering};

macro_rules! doors {
    ($($name:ident)*) => {
        #[allow(non_upper_case_globals)]
        mod places {
            use std::sync::atomic::AtomicUsize;
            $(pub static $name: AtomicUsize = AtomicUsize::new(0);)*
        }

        $(
            #[unsafe(naked)]
            #[no_mangle]
            unsafe extern "sysv64" fn $name() {
                naked_asm!(
                    "mov r11, [rip + {place}]",
                    "test r11, r11",
                    "jz {absent}",
                    "jmp {universal}",
                    place = sym places::$name,
                    absent = sym absent,
                    universal = sym universal,
                )
            }
        )*

        const PLACES: &[(&CStr, &AtomicUsize)] = &[
            $((
                match CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()) {
                    Ok(name) => name,
                    Err(_) => panic!(),
                },
                &places::$name,
            ),)*
        ];
    };
}

extern "C" fn absent() -> i64 {
    const NO_DEVICE: i64 = 19;
    -NO_DEVICE
}

#[used]
#[link_section = ".init_array"]
static AT_START: extern "C" fn() = open;

extern "C" fn open() {
    let Some(folder) = std::env::var_os("DIRECTEC_ROOT") else {
        return;
    };
    let path = std::path::Path::new(&folder).join("shims/libasound.so");
    let Ok(path) = CString::new(path.into_os_string().into_encoded_bytes()) else {
        return;
    };
    match Library::open(&path) {
        Ok(library) => {
            for (name, place) in PLACES {
                place.store(library.symbol(name) as usize, Ordering::Relaxed);
            }
        }
        Err(error) => eprintln!("directec-sound: {error}"),
    }
}

doors! {
    snd_card_get_name
    snd_card_next
    snd_ctl_close
    snd_ctl_open
    snd_ctl_pcm_info
    snd_ctl_pcm_next_device
    snd_midi_event_encode_byte
    snd_midi_event_free
    snd_midi_event_init
    snd_midi_event_new
    snd_pcm_avail_update
    snd_pcm_close
    snd_pcm_drop
    snd_pcm_format_mask_sizeof
    snd_pcm_format_mask_test
    snd_pcm_format_set_silence
    snd_pcm_hw_params
    snd_pcm_hw_params_any
    snd_pcm_hw_params_get_buffer_size
    snd_pcm_hw_params_get_channels_max
    snd_pcm_hw_params_get_channels_min
    snd_pcm_hw_params_get_format_mask
    snd_pcm_hw_params_get_period_size
    snd_pcm_hw_params_get_rate_max
    snd_pcm_hw_params_get_rate_min
    snd_pcm_hw_params_set_access
    snd_pcm_hw_params_set_buffer_size_near
    snd_pcm_hw_params_set_channels
    snd_pcm_hw_params_set_format
    snd_pcm_hw_params_set_period_time_near
    snd_pcm_hw_params_set_periods_near
    snd_pcm_hw_params_set_rate_near
    snd_pcm_hw_params_sizeof
    snd_pcm_info_get_name
    snd_pcm_info_set_device
    snd_pcm_info_set_stream
    snd_pcm_info_set_subdevice
    snd_pcm_info_sizeof
    snd_pcm_open
    snd_pcm_prepare
    snd_pcm_readi
    snd_pcm_recover
    snd_pcm_reset
    snd_pcm_rewind
    snd_pcm_state
    snd_pcm_sw_params
    snd_pcm_sw_params_current
    snd_pcm_sw_params_set_start_threshold
    snd_pcm_sw_params_set_stop_threshold
    snd_pcm_sw_params_sizeof
    snd_pcm_writei
    snd_seq_client_info_get_client
    snd_seq_client_info_get_name
    snd_seq_client_info_get_type
    snd_seq_client_info_set_client
    snd_seq_client_info_sizeof
    snd_seq_close
    snd_seq_connect_from
    snd_seq_connect_to
    snd_seq_create_simple_port
    snd_seq_delete_simple_port
    snd_seq_disconnect_from
    snd_seq_event_input
    snd_seq_event_input_pending
    snd_seq_event_output_direct
    snd_seq_free_event
    snd_seq_open
    snd_seq_poll_descriptors
    snd_seq_poll_descriptors_count
    snd_seq_port_info_get_addr
    snd_seq_port_info_get_capability
    snd_seq_port_info_get_name
    snd_seq_port_info_get_port
    snd_seq_port_info_get_type
    snd_seq_port_info_set_client
    snd_seq_port_info_set_port
    snd_seq_port_info_sizeof
    snd_seq_query_next_client
    snd_seq_query_next_port
    snd_seq_set_client_name
    snd_strerror
}

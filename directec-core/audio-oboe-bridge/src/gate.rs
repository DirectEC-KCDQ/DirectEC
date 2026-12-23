// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The passage between the real-time callbacks of Android and the rings.

use crate::pcm::End;
use std::cell::UnsafeCell;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// What the callbacks see of a stream.
///
/// The NDK does not promise that no callback runs once a stream was closed. The gate itself, about a hundred bytes per opened stream, is
/// therefore never freed; its ring is, once no callback can reach it.
pub struct Gate {
    open: AtomicBool,
    busy: AtomicBool,
    pub disconnected: AtomicBool,
    pub frame_bytes: usize,
    end: UnsafeCell<Option<End>>,
}

// SAFETY: `end` is accessed by the data callback between setting `busy` and
// clearing it, only if `open`, and by `Gate::close` once `open` is false and
// `busy` was seen false. The sequentially consistent order of these flags makes
// the two accesses exclusive. `render` is never called twice at a time.
unsafe impl Sync for Gate {}

impl Gate {
    pub fn new(frame_bytes: usize, end: End) -> &'static Self {
        Box::leak(Box::new(Self {
            open: AtomicBool::new(true),
            busy: AtomicBool::new(false),
            disconnected: AtomicBool::new(false),
            frame_bytes,
            end: UnsafeCell::new(Some(end)),
        }))
    }

    /// Fills or records `audio`. Returns whether the stream is still in use.
    ///
    /// # Safety
    /// `audio` holds `bytes` bytes, and no other call is in progress.
    pub unsafe fn render(&self, audio: *mut u8, bytes: usize) -> bool {
        self.busy.store(true, Ordering::SeqCst);
        let is_open = self.open.load(Ordering::SeqCst);
        if is_open {
            // SAFETY: exclusive access as explained above; `audio` as promised by the caller.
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
        }
        self.busy.store(false, Ordering::SeqCst);
        is_open
    }

    /// Waits for the callback in progress, at most a few milliseconds, then
    /// frees the ring.
    pub fn close(&self) {
        self.open.store(false, Ordering::SeqCst);
        while self.busy.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_micros(200));
        }
        // SAFETY: no callback accesses `end` any more, see above.
        drop(unsafe { (*self.end.get()).take() });
    }
}

/// Extra latency requested by the player, in milliseconds.
pub fn requested_latency() -> u32 {
    std::env::var("DIRECTEC_AUDIO_BUFFER_MS")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ring::ring;

    #[test]
    fn a_closed_gate_leaves_the_sound_alone() {
        let (mut producer, consumer) = ring(8, 4);
        producer.write(&[7; 8]);
        let gate = Gate::new(4, End::Playback(consumer));
        let mut audio = [1; 16];
        // SAFETY: the buffer has this size, and there is a single thread.
        assert!(unsafe { gate.render(audio.as_mut_ptr(), 16) });
        // Two frames were ready, silence follows.
        assert_eq!(audio, [7, 7, 7, 7, 7, 7, 7, 7, 0, 0, 0, 0, 0, 0, 0, 0]);
        gate.close();
        let mut audio = [1; 16];
        // SAFETY: as above.
        assert!(!unsafe { gate.render(audio.as_mut_ptr(), 16) });
        assert_eq!(audio, [1; 16]);
    }
}

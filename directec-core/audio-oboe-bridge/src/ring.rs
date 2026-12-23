// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Single-producer, single-consumer ring of audio frames. Neither side ever
//! waits, allocates or enters the kernel.

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

struct Ring {
    data: Box<[UnsafeCell<u8>]>,
    frame_bytes: usize,
    frames: u64,
    /// Frames ever written and read; their difference is the fill level.
    written: AtomicU64,
    read: AtomicU64,
    /// Everything before this position is to be skipped by the consumer.
    discarded: AtomicU64,
}

// SAFETY: `data` is only accessed through `Producer` and `Consumer`, which are
// unique and touch disjoint regions delimited by `written` and `read`.
unsafe impl Sync for Ring {}

pub struct Producer(Arc<Ring>);
pub struct Consumer(Arc<Ring>);

/// Creates a ring of `frames` frames of `frame_bytes` bytes.
pub fn ring(frames: u64, frame_bytes: usize) -> (Producer, Consumer) {
    assert!(frames > 0 && frame_bytes > 0);
    let bytes = usize::try_from(frames).expect("ring size") * frame_bytes;
    let ring = Arc::new(Ring {
        data: (0..bytes).map(|_| UnsafeCell::new(0)).collect(),
        frame_bytes,
        frames,
        written: AtomicU64::new(0),
        read: AtomicU64::new(0),
        discarded: AtomicU64::new(0),
    });
    (Producer(ring.clone()), Consumer(ring))
}

impl Ring {
    fn queued(&self) -> u64 {
        // `read` first: loading `written` later can only overestimate, which
        // the producer never observes since it owns `written`.
        let read = self.read.load(Ordering::Acquire);
        self.written.load(Ordering::Acquire) - read
    }

    /// Splits `count` frames from `position` into at most two contiguous parts,
    /// given as `(offset, length)` in bytes.
    fn parts(&self, position: u64, count: u64) -> [(usize, usize); 2] {
        let start = position % self.frames;
        let first = count.min(self.frames - start);
        let bytes = |frames: u64| frames as usize * self.frame_bytes;
        [(bytes(start), bytes(first)), (0, bytes(count - first))]
    }

    fn pointer(&self, offset: usize) -> *mut u8 {
        // The raw pointer keeps the provenance of the whole slice.
        self.data
            .as_ptr()
            .cast_mut()
            .cast::<u8>()
            .wrapping_add(offset)
    }
}

impl Producer {
    pub fn queued(&self) -> u64 {
        self.0.queued()
    }

    pub fn free(&self) -> u64 {
        self.0.frames - self.0.queued()
    }

    /// Writes as many whole frames as fit and returns their number.
    pub fn write(&mut self, source: &[u8]) -> u64 {
        let ring = &*self.0;
        let count = self.free().min((source.len() / ring.frame_bytes) as u64);
        let position = ring.written.load(Ordering::Relaxed);
        let mut done = 0;
        for (offset, length) in ring.parts(position, count) {
            // SAFETY: the region lies in the free part of the ring, which the
            // consumer does not touch before `written` is advanced below, and
            // `count` keeps the source range in bounds.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    source.as_ptr().add(done),
                    ring.pointer(offset),
                    length,
                );
            }
            done += length;
        }
        ring.written.store(position + count, Ordering::Release);
        count
    }

    /// Asks the consumer to skip everything written so far. The space becomes
    /// free once it has done so.
    pub fn discard(&mut self) {
        let written = self.0.written.load(Ordering::Relaxed);
        self.0.discarded.store(written, Ordering::Release);
    }
}

impl Consumer {
    pub fn queued(&self) -> u64 {
        self.0.queued()
    }

    /// Reads as many whole frames as available and returns their number.
    pub fn read(&mut self, target: &mut [u8]) -> u64 {
        let ring = &*self.0;
        let discarded = ring.discarded.load(Ordering::Acquire);
        let position = ring.read.load(Ordering::Relaxed).max(discarded);
        let available = ring.written.load(Ordering::Acquire) - position;
        let count = available.min((target.len() / ring.frame_bytes) as u64);
        let mut done = 0;
        for (offset, length) in ring.parts(position, count) {
            // SAFETY: the region was published by `written` and stays untouched
            // by the producer until `read` is advanced below; `count` keeps the
            // target range in bounds.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    ring.pointer(offset),
                    target.as_mut_ptr().add(done),
                    length,
                );
            }
            done += length;
        }
        ring.read.store(position + count, Ordering::Release);
        count
    }

    /// Drops everything queued.
    pub fn clear(&mut self) {
        let written = self.0.written.load(Ordering::Acquire);
        self.0.read.store(written, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_come_out_in_order_across_the_wrap() {
        let (mut producer, mut consumer) = ring(5, 2);
        let mut out = [0; 6];
        assert_eq!(producer.write(&[1, 1, 2, 2, 3, 3]), 3);
        assert_eq!(consumer.read(&mut out[..4]), 2);
        assert_eq!(producer.write(&[4, 4, 5, 5, 6, 6, 7, 7, 8, 8]), 4);
        assert_eq!(producer.free(), 0);
        assert_eq!(consumer.read(&mut out), 3);
        assert_eq!(out, [3, 3, 4, 4, 5, 5]);
        assert_eq!(consumer.read(&mut out), 2);
        assert_eq!(consumer.read(&mut out), 0);
    }

    #[test]
    fn partial_frames_are_never_transferred() {
        let (mut producer, mut consumer) = ring(4, 4);
        assert_eq!(producer.write(&[9; 7]), 1);
        assert_eq!(consumer.read(&mut [0; 3]), 0);
        assert_eq!(consumer.queued(), 1);
    }

    #[test]
    fn discarded_frames_are_not_heard() {
        let (mut producer, mut consumer) = ring(4, 1);
        producer.write(&[1, 2, 3]);
        producer.discard();
        // Still occupied: the consumer may be copying them right now.
        assert_eq!(producer.free(), 1);
        producer.write(&[4]);
        let mut out = [0; 4];
        assert_eq!(consumer.read(&mut out), 1);
        assert_eq!(out[0], 4);
        assert_eq!(producer.free(), 4);
    }

    #[test]
    fn two_threads_exchange_a_long_sequence_intact() {
        const TOTAL: u32 = 200_000;
        let (mut producer, mut consumer) = ring(257, 4);
        let writer = std::thread::spawn(move || {
            let mut next = 0u32;
            while next < TOTAL {
                let end = (next + 1 + next % 97).min(TOTAL);
                let chunk: Vec<u8> = (next..end).flat_map(u32::to_le_bytes).collect();
                let written = producer.write(&chunk) as u32;
                next += written;
                if written == 0 {
                    std::thread::yield_now();
                }
            }
        });
        let mut expected = 0u32;
        let mut buffer = [0u8; 4 * 61];
        while expected < TOTAL {
            let read = consumer.read(&mut buffer) as usize;
            for frame in buffer[..read * 4].chunks_exact(4) {
                assert_eq!(u32::from_le_bytes(frame.try_into().unwrap()), expected);
                expected += 1;
            }
            if read == 0 {
                std::thread::yield_now();
            }
        }
        writer.join().unwrap();
    }
}

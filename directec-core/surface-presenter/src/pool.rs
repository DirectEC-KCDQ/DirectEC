// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Reuses the buffers of windows drawn by the processor.

/// Free buffers kept for the next image. A window being redrawn alternates
/// between two or three.
const MAX_FREE: usize = 4;

pub type SlotId = u64;

#[derive(Debug)]
enum State<F> {
    Busy,
    /// Free once the fence is signalled, at once without fence.
    Free(Option<F>),
}

#[derive(Debug)]
struct Slot<B, F> {
    id: SlotId,
    size: (i32, i32),
    buffer: B,
    state: State<F>,
}

/// Buffers `B` guarded by fences `F`.
#[derive(Debug)]
pub struct Pool<B, F> {
    slots: Vec<Slot<B, F>>,
    next: SlotId,
}

impl<B, F> Default for Pool<B, F> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            next: 0,
        }
    }
}

impl<B, F> Pool<B, F> {
    /// A buffer nobody reads any more, or a new one. It stays reserved until
    /// [`Self::give_back`].
    pub fn take(
        &mut self,
        size: (i32, i32),
        is_signalled: impl Fn(&F) -> bool,
        allocate: impl FnOnce() -> Option<B>,
    ) -> Option<(SlotId, &B)> {
        let reusable = self.slots.iter().position(|slot| {
            slot.size == size
                && match &slot.state {
                    State::Busy => false,
                    State::Free(fence) => fence.as_ref().is_none_or(&is_signalled),
                }
        });
        let index = match reusable {
            Some(index) => index,
            None => {
                let buffer = allocate()?;
                let id = self.next;
                self.next += 1;
                self.slots.push(Slot {
                    id,
                    size,
                    buffer,
                    state: State::Busy,
                });
                self.slots.len() - 1
            }
        };
        let slot = &mut self.slots[index];
        slot.state = State::Busy;
        Some((slot.id, &slot.buffer))
    }

    pub fn get(&self, id: SlotId) -> Option<&B> {
        self.slots
            .iter()
            .find(|slot| slot.id == id)
            .map(|slot| &slot.buffer)
    }

    /// The buffer may be reused once `fence` is signalled.
    pub fn give_back(&mut self, id: SlotId, fence: Option<F>) {
        let Some(index) = self.slots.iter().position(|slot| slot.id == id) else {
            return;
        };
        // Most recently used last, so that the oldest sizes go first.
        let mut slot = self.slots.remove(index);
        slot.state = State::Free(fence);
        self.slots.push(slot);
        let is_free = |slot: &Slot<B, F>| matches!(slot.state, State::Free(_));
        if self.slots.iter().filter(|slot| is_free(slot)).count() > MAX_FREE {
            if let Some(oldest) = self.slots.iter().position(is_free) {
                // SurfaceFlinger holds its own reference if it still reads it.
                self.slots.remove(oldest);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (8, 8);

    fn take(pool: &mut Pool<u32, bool>, size: (i32, i32), buffer: u32) -> (SlotId, u32) {
        let (id, buffer) = pool.take(size, |&fence| fence, || Some(buffer)).unwrap();
        (id, *buffer)
    }

    #[test]
    fn a_buffer_is_reused_only_once_its_fence_is_signalled() {
        let mut pool = Pool::default();
        let (first, _) = take(&mut pool, SIZE, 1);
        // Still displayed: another buffer is needed.
        let (second, buffer) = take(&mut pool, SIZE, 2);
        assert_eq!(buffer, 2);
        pool.give_back(first, Some(false));
        assert_eq!(take(&mut pool, SIZE, 3).1, 3);
        pool.give_back(second, Some(true));
        assert_eq!(take(&mut pool, SIZE, 4), (second, 2));
    }

    #[test]
    fn sizes_do_not_mix() {
        let mut pool = Pool::default();
        let (id, _) = take(&mut pool, SIZE, 1);
        pool.give_back(id, None);
        assert_eq!(take(&mut pool, (9, 8), 2).1, 2);
        assert_eq!(take(&mut pool, SIZE, 3), (id, 1));
    }

    #[test]
    fn resizing_a_window_does_not_pile_up_buffers() {
        let mut pool = Pool::default();
        for width in 1..100 {
            let (id, _) = take(&mut pool, (width, 8), 0);
            pool.give_back(id, None);
        }
        assert_eq!(pool.slots.len(), MAX_FREE);
        assert!(pool.slots.iter().any(|slot| slot.size == (99, 8)));
    }

    #[test]
    fn a_failed_allocation_changes_nothing() {
        let mut pool: Pool<u32, bool> = Pool::default();
        assert!(pool.take(SIZE, |&fence| fence, || None).is_none());
        assert!(pool.slots.is_empty());
        pool.give_back(7, None);
        assert!(pool.get(7).is_none());
    }
}

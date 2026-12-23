// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Who holds each image of a swapchain, and which frames were displayed.

use std::collections::VecDeque;

#[derive(Debug, PartialEq)]
enum Owner<F> {
    /// Nobody, once the fence is signalled.
    Free(Option<F>),
    Application,
    Compositor,
}

/// The images of a swapchain, with fences of type `F`.
#[derive(Debug)]
pub struct Images<F> {
    owners: Vec<Owner<F>>,
    /// Free images, least recently used first.
    free: VecDeque<usize>,
}

impl<F> Images<F> {
    pub fn new(count: usize) -> Self {
        Self {
            owners: (0..count).map(|_| Owner::Free(None)).collect(),
            free: (0..count).collect(),
        }
    }

    /// Gives an image to the application, which has to wait for the fence.
    pub fn acquire(&mut self) -> Option<(usize, Option<F>)> {
        let index = self.free.pop_front()?;
        match std::mem::replace(&mut self.owners[index], Owner::Application) {
            Owner::Free(fence) => Some((index, fence)),
            _ => unreachable!("only free images are listed"),
        }
    }

    /// The application hands an image over. `false` if it did not own it.
    pub fn present(&mut self, index: usize) -> bool {
        match self.owners.get_mut(index) {
            Some(owner @ Owner::Application) => {
                *owner = Owner::Compositor;
                true
            }
            _ => false,
        }
    }

    /// The compositor gives an image back.
    pub fn release(&mut self, index: usize, fence: Option<F>) {
        if let Some(owner @ Owner::Compositor) = self.owners.get_mut(index) {
            *owner = Owner::Free(fence);
            self.free.push_back(index);
        }
    }

    /// The application gives up an image without presenting it.
    pub fn give_up(&mut self, index: usize) {
        if let Some(owner @ Owner::Application) = self.owners.get_mut(index) {
            *owner = Owner::Free(None);
            // Its content is still that of an old frame: use it first.
            self.free.push_front(index);
        }
    }
}

/// Relates the frames of the compositor to the identifiers of
/// `VK_KHR_present_id`.
#[derive(Debug, Default)]
pub struct Presented {
    waiting: VecDeque<(u32, u64)>,
    last: u64,
}

impl Presented {
    /// Frame number `commit` carries `id`, zero meaning none.
    pub fn expect(&mut self, commit: u32, id: u64) {
        if id != 0 {
            self.waiting.push_back((commit, id));
        }
    }

    /// Frame number `commit` appeared, and replaced all previous ones.
    pub fn report(&mut self, commit: u32) {
        while let Some(&(waiting, id)) = self.waiting.front() {
            // Commit numbers wrap around.
            if commit.wrapping_sub(waiting) > u32::MAX / 2 {
                break;
            }
            self.last = self.last.max(id);
            self.waiting.pop_front();
        }
    }

    pub fn has_shown(&self, id: u64) -> bool {
        self.last >= id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_go_round_with_their_fences() {
        let mut images = Images::new(2);
        assert_eq!(images.acquire(), Some((0, None)));
        assert_eq!(images.acquire(), Some((1, None)));
        assert_eq!(images.acquire(), None);
        assert!(images.present(1));
        assert!(images.present(0));
        assert_eq!(images.acquire(), None);
        images.release(1, Some("fence of 1"));
        images.release(0, None);
        assert_eq!(images.acquire(), Some((1, Some("fence of 1"))));
        assert_eq!(images.acquire(), Some((0, None)));
    }

    #[test]
    fn misplaced_calls_are_ignored() {
        let mut images: Images<()> = Images::new(1);
        assert!(!images.present(0));
        assert!(!images.present(7));
        images.release(0, None);
        images.give_up(0);
        assert_eq!(images.acquire(), Some((0, None)));
        assert_eq!(images.acquire(), None);
    }

    #[test]
    fn an_image_given_up_is_the_next_one() {
        let mut images: Images<()> = Images::new(3);
        images.acquire();
        images.give_up(0);
        assert_eq!(images.acquire(), Some((0, None)));
    }

    #[test]
    fn a_frame_replaced_before_display_counts_as_shown() {
        let mut presented = Presented::default();
        presented.expect(1, 10);
        presented.expect(2, 11);
        presented.expect(3, 0);
        presented.expect(4, 12);
        assert!(!presented.has_shown(10));
        presented.report(2);
        assert!(presented.has_shown(10) && presented.has_shown(11));
        assert!(!presented.has_shown(12));
        presented.report(4);
        assert!(presented.has_shown(12));
    }

    #[test]
    fn commit_numbers_wrap_around() {
        let mut presented = Presented::default();
        presented.expect(u32::MAX, 1);
        presented.expect(0, 2);
        presented.report(u32::MAX);
        assert!(presented.has_shown(1) && !presented.has_shown(2));
        presented.report(0);
        assert!(presented.has_shown(2));
    }
}

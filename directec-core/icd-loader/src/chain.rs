// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Chains of structures linked by `pNext`.

use ash::vk;
use std::ffi::c_void;

/// Finds the structure of type `kind`.
///
/// # Safety
/// `head` must be null or start a valid chain.
pub unsafe fn find(head: *const c_void, kind: vk::StructureType) -> Option<*const c_void> {
    let mut current = head.cast::<vk::BaseInStructure>();
    // SAFETY: every link of a valid chain starts with these two fields.
    while let Some(link) = unsafe { current.as_ref() } {
        if link.s_type == kind {
            return Some(current.cast());
        }
        current = link.p_next;
    }
    None
}

/// Same as [`find`], for a structure to be filled.
///
/// # Safety
/// `head` must be null or start a valid chain of writable structures.
pub unsafe fn find_mut(head: *mut c_void, kind: vk::StructureType) -> Option<*mut c_void> {
    // SAFETY: valid according to the caller.
    unsafe { find(head, kind) }.map(<*const c_void>::cast_mut)
}

/// Structures taken out of a chain that belongs to the application. Dropping
/// this puts them back.
///
/// Drivers refuse to enable features they do not know. The chain cannot be
/// copied, as the size of its structures is not always known.
pub struct Without {
    /// The modified links with their original targets, in order.
    modified: Vec<(
        *mut vk::BaseInStructure<'static>,
        *const vk::BaseInStructure<'static>,
    )>,
    head: *const c_void,
}

impl Without {
    /// Unlinks the structures whose type is in `kinds`. `None` if a link cannot
    /// be modified according to `is_writable`.
    ///
    /// # Safety
    /// `head` must be null or start a valid chain, which nobody else may use
    /// until the result is dropped.
    pub unsafe fn new(
        head: *const c_void,
        kinds: &[vk::StructureType],
        is_writable: impl Fn(*const c_void) -> bool,
    ) -> Option<Self> {
        let mut without = Self {
            modified: Vec::new(),
            head,
        };
        let mut previous: *mut vk::BaseInStructure<'static> = std::ptr::null_mut();
        let mut current = head.cast::<vk::BaseInStructure<'static>>();
        // SAFETY: every link of a valid chain starts with these two fields.
        while let Some(&link) = unsafe { current.as_ref() } {
            if !kinds.contains(&link.s_type) {
                previous = current.cast_mut();
            } else if previous.is_null() {
                without.head = link.p_next.cast();
            } else {
                if !is_writable(previous.cast()) {
                    return None;
                }
                // SAFETY: `previous` is a link of the chain, and writable.
                unsafe {
                    without.modified.push((previous, (*previous).p_next));
                    (*previous).p_next = link.p_next;
                }
            }
            current = link.p_next;
        }
        Some(without)
    }

    pub fn head(&self) -> *const c_void {
        self.head
    }
}

impl Drop for Without {
    fn drop(&mut self) {
        // The same link may have been modified several times.
        for &(link, next) in self.modified.iter().rev() {
            // SAFETY: checked and modified by `new`, whose caller keeps the chain
            // alive.
            unsafe { (*link).p_next = next }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: vk::StructureType = vk::StructureType::PHYSICAL_DEVICE_PRESENT_ID_FEATURES_KHR;
    const WAIT: vk::StructureType = vk::StructureType::PHYSICAL_DEVICE_PRESENT_WAIT_FEATURES_KHR;
    const KEPT: vk::StructureType = vk::StructureType::PHYSICAL_DEVICE_VULKAN_1_3_FEATURES;

    /// The links stay in place when the vector itself moves.
    fn chain(kinds: &[vk::StructureType]) -> Vec<vk::BaseInStructure<'static>> {
        let mut links: Vec<_> = kinds
            .iter()
            .map(|&s_type| vk::BaseInStructure {
                s_type,
                ..Default::default()
            })
            .collect();
        for index in 1..links.len() {
            links[index - 1].p_next = &raw const links[index];
        }
        links
    }

    fn kinds(mut head: *const c_void) -> Vec<vk::StructureType> {
        let mut kinds = Vec::new();
        // SAFETY: the tests only build valid chains.
        while let Some(link) = unsafe { head.cast::<vk::BaseInStructure>().as_ref() } {
            kinds.push(link.s_type);
            head = link.p_next.cast();
        }
        kinds
    }

    #[test]
    fn structures_are_unlinked_then_put_back() {
        for order in [
            vec![ID, WAIT, KEPT],
            vec![KEPT, ID, WAIT],
            vec![ID, KEPT, WAIT],
            vec![KEPT, ID, KEPT, WAIT],
            vec![ID, WAIT],
            vec![],
        ] {
            let links = chain(&order);
            let head = links
                .first()
                .map_or(std::ptr::null(), |link| (&raw const *link).cast());
            // SAFETY: the chain is valid and only used here.
            let without = unsafe { Without::new(head, &[ID, WAIT], |_| true) }.unwrap();
            let expected: Vec<_> = order.iter().copied().filter(|&kind| kind == KEPT).collect();
            assert_eq!(kinds(without.head()), expected);
            drop(without);
            assert_eq!(kinds(head), order);
        }
    }

    #[test]
    fn constant_chains_are_left_untouched() {
        let links = chain(&[KEPT, ID]);
        let head = (&raw const links[0]).cast();
        // SAFETY: the chain is valid and only used here.
        assert!(unsafe { Without::new(head, &[ID], |_| false) }.is_none());
        assert_eq!(kinds(head), [KEPT, ID]);
    }

    #[test]
    fn structures_are_found_by_type() {
        let links = chain(&[KEPT, ID]);
        let head = (&raw const links[0]).cast();
        // SAFETY: the chain is valid.
        unsafe {
            assert_eq!(find(head, ID), Some((&raw const links[1]).cast()));
            assert_eq!(find(head, WAIT), None);
            assert_eq!(find(std::ptr::null(), ID), None);
        }
    }
}

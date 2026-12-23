// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use ash::vk;
use std::ffi::c_void;
use std::ptr::NonNull;

pub unsafe fn find(head: *const c_void, kind: vk::StructureType) -> Option<*const c_void> {
    let mut current = head.cast::<vk::BaseInStructure>();
    while let Some(link) = unsafe { current.as_ref() } {
        if link.s_type == kind {
            return Some(current.cast());
        }
        current = link.p_next;
    }
    None
}

pub unsafe fn find_mut(head: *mut c_void, kind: vk::StructureType) -> Option<*mut c_void> {
    unsafe { find(head, kind) }.map(<*const c_void>::cast_mut)
}

pub struct Without {
    modified: Vec<(
        NonNull<vk::BaseInStructure<'static>>,
        *const vk::BaseInStructure<'static>,
    )>,
    head: *const c_void,
}

impl Without {
    pub unsafe fn new(
        head: *const c_void,
        kinds: &[vk::StructureType],
        is_writable: impl Fn(*const c_void) -> bool,
    ) -> Option<Self> {
        let mut without = Self {
            modified: Vec::new(),
            head,
        };
        let mut previous: Option<NonNull<vk::BaseInStructure<'static>>> = None;
        let mut current = NonNull::new(head.cast::<vk::BaseInStructure<'static>>().cast_mut());
        while let Some(link) = current {
            let vk::BaseInStructure { s_type, p_next, .. } = unsafe { link.read() };
            if !kinds.contains(&s_type) {
                previous = Some(link);
            } else if let Some(previous) = previous {
                if !is_writable(previous.as_ptr().cast()) {
                    return None;
                }
                unsafe {
                    without
                        .modified
                        .push((previous, (*previous.as_ptr()).p_next));
                    (*previous.as_ptr()).p_next = p_next;
                }
            } else {
                without.head = p_next.cast();
            }
            current = NonNull::new(p_next.cast_mut());
        }
        Some(without)
    }

    pub fn head(&self) -> *const c_void {
        self.head
    }
}

impl Drop for Without {
    fn drop(&mut self) {
        for &(link, next) in self.modified.iter().rev() {
            unsafe { (*link.as_ptr()).p_next = next }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: vk::StructureType = vk::StructureType::PHYSICAL_DEVICE_PRESENT_ID_FEATURES_KHR;
    const WAIT: vk::StructureType = vk::StructureType::PHYSICAL_DEVICE_PRESENT_WAIT_FEATURES_KHR;
    const KEPT: vk::StructureType = vk::StructureType::PHYSICAL_DEVICE_VULKAN_1_3_FEATURES;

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
        assert!(unsafe { Without::new(head, &[ID], |_| false) }.is_none());
        assert_eq!(kinds(head), [KEPT, ID]);
    }

    #[test]
    fn structures_are_found_by_type() {
        let links = chain(&[KEPT, ID]);
        let head = (&raw const links[0]).cast();
        unsafe {
            assert_eq!(find(head, ID), Some((&raw const links[1]).cast()));
            assert_eq!(find(head, WAIT), None);
            assert_eq!(find(std::ptr::null(), ID), None);
        }
    }
}

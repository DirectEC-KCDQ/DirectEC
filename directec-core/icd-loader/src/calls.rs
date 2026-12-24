// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::entry::{erase, Function};
use ash::vk;
use directec_flux::Meter;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PERIOD: Duration = Duration::from_millis(500);

struct Call {
    name: &'static str,
    next: AtomicUsize,
    meter: Meter,
}

impl Call {
    const fn new(name: &'static str) -> Self {
        Self {
            name,
            next: AtomicUsize::new(0),
            meter: Meter::new(),
        }
    }
}

macro_rules! followed {
    ($($call:ident $function:ident $type:ident [$($name:literal)|+] ($($argument:ident: $kind:ty),*);)*) => {
        $(
            static $call: Call = Call::new(stringify!($function));

            unsafe extern "system" fn $function($($argument: $kind),*) -> vk::Result {
                let address = $call.next.load(Ordering::Relaxed);
                let next = unsafe { std::mem::transmute::<usize, vk::$type>(address) };
                $call.meter.measure(|| unsafe { next($($argument),*) })
            }
        )*

        static CALLS: &[&Call] = &[$(&$call),*];

        pub fn follow(name: &[u8], next: vk::PFN_vkVoidFunction) -> vk::PFN_vkVoidFunction {
            let address = next? as usize;
            if !directec_flux::is_on() {
                return next;
            }
            $(
                if [$($name.as_slice()),+].contains(&name) {
                    $call.next.store(address, Ordering::Relaxed);
                    return Some(erase!($function, vk::$type));
                }
            )*
            next
        }
    };
}

followed! {
    SUBMIT submit PFN_vkQueueSubmit [b"vkQueueSubmit"]
        (queue: vk::Queue, count: u32, infos: *const vk::SubmitInfo<'_>, fence: vk::Fence);
    SUBMIT2 submit2 PFN_vkQueueSubmit2 [b"vkQueueSubmit2" | b"vkQueueSubmit2KHR"]
        (queue: vk::Queue, count: u32, infos: *const vk::SubmitInfo2<'_>, fence: vk::Fence);
    FENCES wait_fences PFN_vkWaitForFences [b"vkWaitForFences"]
        (device: vk::Device, count: u32, fences: *const vk::Fence, all: vk::Bool32, timeout: u64);
    SEMAPHORES wait_semaphores PFN_vkWaitSemaphores [b"vkWaitSemaphores" | b"vkWaitSemaphoresKHR"]
        (device: vk::Device, info: *const vk::SemaphoreWaitInfo<'_>, timeout: u64);
    IDLE wait_idle PFN_vkDeviceWaitIdle [b"vkDeviceWaitIdle"] (device: vk::Device);
    MEMORY allocate PFN_vkAllocateMemory [b"vkAllocateMemory"]
        (device: vk::Device, info: *const vk::MemoryAllocateInfo<'_>,
         allocator: *const vk::AllocationCallbacks<'_>, memory: *mut vk::DeviceMemory);
    BEGIN begin PFN_vkBeginCommandBuffer [b"vkBeginCommandBuffer"]
        (commands: vk::CommandBuffer, info: *const vk::CommandBufferBeginInfo<'_>);
    END end PFN_vkEndCommandBuffer [b"vkEndCommandBuffer"] (commands: vk::CommandBuffer);
}

#[derive(Clone, Copy)]
pub enum Work {
    Present,
    Submit,
    Fence,
}

static OURS: [(&str, Meter); 3] = [
    ("present", Meter::new()),
    ("present_submit", Meter::new()),
    ("present_fence", Meter::new()),
];

pub fn measure<T>(work: Work, call: impl FnOnce() -> T) -> T {
    if directec_flux::is_on() {
        OURS[work as usize].1.measure(call)
    } else {
        call()
    }
}

static REPORTED: Mutex<Option<Instant>> = Mutex::new(None);

pub fn report() {
    if !directec_flux::is_on() {
        return;
    }
    let Ok(mut reported) = REPORTED.try_lock() else {
        return;
    };
    if reported.is_some_and(|last| last.elapsed() < PERIOD) {
        return;
    }
    *reported = Some(Instant::now());
    for call in CALLS {
        call.meter.report(call.name);
    }
    for (name, meter) in &OURS {
        meter.report(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "system" fn idle(_: vk::Device) -> vk::Result {
        std::thread::sleep(Duration::from_millis(2));
        vk::Result::ERROR_DEVICE_LOST
    }

    #[test]
    fn the_game_calls_the_driver_directly_without_a_stream() {
        let folder = tempfile::tempdir().unwrap();
        let driver = Some(erase!(idle, vk::PFN_vkDeviceWaitIdle));
        let address = |function: vk::PFN_vkVoidFunction| function.map(|function| function as usize);
        assert_eq!(
            address(follow(b"vkDeviceWaitIdle", driver)),
            address(driver)
        );
        assert!(follow(b"vkDeviceWaitIdle", None).is_none());

        let path = directec_flux::open(folder.path(), 1).unwrap();
        let ours = follow(b"vkDeviceWaitIdle", driver);
        assert_ne!(address(ours), address(driver));
        assert_eq!(address(follow(b"vkCmdDraw", driver)), address(driver));
        let ours: vk::PFN_vkDeviceWaitIdle = unsafe { std::mem::transmute(ours.unwrap()) };
        let result = unsafe { ours(vk::Device::null()) };
        assert_eq!(result, vk::Result::ERROR_DEVICE_LOST);
        report();
        directec_flux::close();
        let text = std::fs::read_to_string(path).unwrap();
        assert!(
            text.contains(r#""of":"wait_idle","count":1,"us":"#),
            "{text}"
        );
    }
}

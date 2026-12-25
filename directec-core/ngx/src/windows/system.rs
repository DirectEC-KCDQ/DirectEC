// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use alloc::string::String;
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use core::arch::asm;
use core::ffi::{c_char, c_void, CStr};
use core::mem::transmute;
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn ExitProcess(code: u32) -> !;
    fn GetEnvironmentVariableW(name: *const u16, value: *mut u16, size: u32) -> u32;
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(library: *mut c_void, name: *const c_char) -> *const c_void;
    fn GetProcessHeap() -> *mut c_void;
    fn GetTickCount64() -> u64;
    fn HeapAlloc(heap: *mut c_void, flags: u32, size: usize) -> *mut c_void;
    fn HeapFree(heap: *mut c_void, flags: u32, block: *mut c_void) -> i32;
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn OutputDebugStringA(text: *const c_char);
    fn Sleep(milliseconds: u32);
}

struct Heap;

#[global_allocator]
static HEAP: Heap = Heap;

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { HeapAlloc(GetProcessHeap(), 0, layout.size()).cast() }
    }

    unsafe fn dealloc(&self, block: *mut u8, _: Layout) {
        unsafe { HeapFree(GetProcessHeap(), 0, block.cast()) };
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    say("broken");
    unsafe { ExitProcess(1) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn say(text: &str) {
    let mut line = Vec::with_capacity(text.len() + 24);
    line.extend_from_slice(b"Opti'FrameGen: ");
    line.extend(text.bytes().filter(|&byte| byte != 0));
    line.extend_from_slice(b"\n\0");
    type Output = unsafe extern "C" fn(*const c_char) -> i32;
    unsafe {
        let ntdll = GetModuleHandleW(wide("ntdll.dll").as_ptr());
        let output = GetProcAddress(ntdll, c"__wine_dbg_output".as_ptr());
        if output.is_null() {
            OutputDebugStringA(line.as_ptr().cast());
        } else {
            transmute::<*const c_void, Output>(output)(line.as_ptr().cast());
        }
    }
}

pub fn variable(name: &str) -> Option<String> {
    let name = wide(name);
    let mut value = alloc::vec![0; 1024];
    let length = unsafe { GetEnvironmentVariableW(name.as_ptr(), value.as_mut_ptr(), 1024) };
    let found = value.get(..length as usize).filter(|_| length > 0)?;
    String::from_utf16(found).ok()
}

pub fn now() -> u64 {
    unsafe { GetTickCount64() }
}

pub struct Library(*mut c_void);

impl Library {
    pub fn open(path: &str) -> Option<Self> {
        const WITH_ITS_FOLDER: u32 = 0x1100;
        let library =
            unsafe { LoadLibraryExW(wide(path).as_ptr(), ptr::null_mut(), WITH_ITS_FOLDER) };
        (!library.is_null()).then_some(Self(library))
    }

    pub fn find(&self, name: &CStr) -> Option<*const c_void> {
        let found = unsafe { GetProcAddress(self.0, name.as_ptr()) };
        (!found.is_null()).then_some(found)
    }
}

pub struct Lock(AtomicBool);

pub struct Turn<'a>(&'a AtomicBool);

impl Lock {
    pub const fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    pub fn take(&self) -> Turn<'_> {
        while self.0.swap(true, Ordering::Acquire) {
            unsafe { Sleep(0) };
        }
        Turn(&self.0)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[no_mangle]
extern "C" fn __CxxFrameHandler3() -> i32 {
    const CONTINUE_SEARCH: i32 = 1;
    CONTINUE_SEARCH
}

#[no_mangle]
static _fltused: i32 = 0;

#[no_mangle]
unsafe extern "C" fn memcpy(to: *mut c_void, from: *const c_void, count: usize) -> *mut c_void {
    unsafe {
        asm!("rep movsb", inout("rcx") count => _, inout("rdi") to => _, inout("rsi") from => _,
            options(nostack, preserves_flags));
    }
    to
}

#[no_mangle]
unsafe extern "C" fn memmove(to: *mut c_void, from: *const c_void, count: usize) -> *mut c_void {
    if (to as usize).wrapping_sub(from as usize) >= count {
        return unsafe { memcpy(to, from, count) };
    }
    unsafe {
        asm!("std", "rep movsb", "cld", inout("rcx") count => _,
            inout("rdi") to.byte_add(count).byte_sub(1) => _, inout("rsi") from.byte_add(count).byte_sub(1) => _,
            options(nostack));
    }
    to
}

#[no_mangle]
unsafe extern "C" fn memset(to: *mut c_void, value: i32, count: usize) -> *mut c_void {
    unsafe {
        asm!("rep stosb", inout("rcx") count => _, inout("rdi") to => _, in("al") value as u8,
            options(nostack, preserves_flags));
    }
    to
}

#[no_mangle]
unsafe extern "C" fn memcmp(first: *const c_void, second: *const c_void, count: usize) -> i32 {
    let (first, second) = (first.cast::<u8>(), second.cast::<u8>());
    for at in 0..count {
        let (a, b) = unsafe {
            (
                first.add(at).read_volatile(),
                second.add(at).read_volatile(),
            )
        };
        if a != b {
            return i32::from(a) - i32::from(b);
        }
    }
    0
}

#[no_mangle]
unsafe extern "C" fn strlen(text: *const c_char) -> usize {
    let mut length = 0;
    while unsafe { text.add(length).read_volatile() } != 0 {
        length += 1;
    }
    length
}

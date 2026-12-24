// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use core::arch::asm;
use core::ffi::{c_char, c_void};
use core::ptr::{null, null_mut};

type Handle = *mut c_void;

const INVALID: Handle = usize::MAX as Handle;
const READ: u32 = 0x8000_0000;
const WRITE: u32 = 0x4000_0000;
const DELETE: u32 = 0x0001_0000;
const CREATE_ALWAYS: u32 = 2;
const OPEN_EXISTING: u32 = 3;
const DELETE_ON_CLOSE: u32 = 0x0400_0000;
const STANDARD_OUTPUT: u32 = -11i32 as u32;
const ALTERED_SEARCH_PATH: u32 = 8;
const NO_ATTRIBUTES: u32 = u32::MAX;
const CURRENT_USER: Handle = 0x8000_0001u32 as i32 as isize as Handle;
const LOCAL_MACHINE: Handle = 0x8000_0002u32 as i32 as isize as Handle;
const SET_VALUE: u32 = 2;
const VIEW_32: u32 = 0x200;
const VOLATILE: u32 = 1;
const TEXT: u32 = 1;
const NUMBER: u32 = 4;
const LARGEST_FILE: usize = 64 << 10;

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn CloseHandle(handle: Handle) -> i32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        security: *const c_void,
        how: u32,
        flags: u32,
        model: Handle,
    ) -> Handle;
    fn ExitProcess(code: u32) -> !;
    fn GetCommandLineW() -> *const u16;
    fn GetCurrentProcessId() -> u32;
    fn GetFileAttributesW(name: *const u16) -> u32;
    fn GetProcAddress(module: Handle, name: *const c_char) -> *const c_void;
    fn GetProcessHeap() -> Handle;
    fn GetStdHandle(which: u32) -> Handle;
    fn GetTickCount64() -> u64;
    fn HeapAlloc(heap: Handle, flags: u32, size: usize) -> *mut c_void;
    fn HeapFree(heap: Handle, flags: u32, memory: *mut c_void) -> i32;
    fn HeapReAlloc(heap: Handle, flags: u32, memory: *mut c_void, size: usize) -> *mut c_void;
    fn LoadLibraryExW(name: *const u16, file: Handle, flags: u32) -> Handle;
    fn ReadFile(
        file: Handle,
        into: *mut u8,
        size: u32,
        read: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn Sleep(milliseconds: u32);
    fn WriteFile(
        file: Handle,
        from: *const u8,
        size: u32,
        written: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn lstrlenW(text: *const u16) -> i32;
}

#[link(name = "advapi32", kind = "raw-dylib")]
extern "system" {
    fn RegCloseKey(key: Handle) -> i32;
    fn RegCreateKeyExW(
        root: Handle,
        name: *const u16,
        reserved: u32,
        class: *const u16,
        options: u32,
        access: u32,
        security: *const c_void,
        key: *mut Handle,
        is_new: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        key: Handle,
        name: *const u16,
        reserved: u32,
        kind: u32,
        value: *const u8,
        size: u32,
    ) -> i32;
}

struct Heap;

#[global_allocator]
static HEAP: Heap = Heap;

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { HeapAlloc(GetProcessHeap(), 0, layout.size()).cast() }
    }

    unsafe fn dealloc(&self, memory: *mut u8, _: Layout) {
        unsafe { HeapFree(GetProcessHeap(), 0, memory.cast()) };
    }

    unsafe fn realloc(&self, memory: *mut u8, _: Layout, size: usize) -> *mut u8 {
        unsafe { HeapReAlloc(GetProcessHeap(), 0, memory.cast(), size).cast() }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    say("broken");
    exit(1)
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

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn say(text: &str) {
    let line = alloc::format!("steam-agent {text}\n");
    let mut written = 0;
    unsafe {
        let output = GetStdHandle(STANDARD_OUTPUT);
        WriteFile(
            output,
            line.as_ptr(),
            line.len() as u32,
            &mut written,
            null_mut(),
        );
    }
}

pub fn exit(code: u32) -> ! {
    unsafe { ExitProcess(code) }
}

pub fn sleep(milliseconds: u32) {
    unsafe { Sleep(milliseconds) }
}

pub fn now() -> u64 {
    unsafe { GetTickCount64() }
}

pub fn process() -> u32 {
    unsafe { GetCurrentProcessId() }
}

pub fn command_line() -> String {
    let units = unsafe {
        let start = GetCommandLineW();
        core::slice::from_raw_parts(start, lstrlenW(start) as usize)
    };
    String::from_utf16_lossy(units)
}

pub fn exists(path: &str) -> bool {
    unsafe { GetFileAttributesW(wide(path).as_ptr()) != NO_ATTRIBUTES }
}

pub fn take(path: &str) -> Option<Vec<u8>> {
    let mut bytes = vec![0; LARGEST_FILE];
    let mut read = 0;
    let is_read = unsafe {
        let file = CreateFileW(
            wide(path).as_ptr(),
            READ | DELETE,
            0,
            null(),
            OPEN_EXISTING,
            DELETE_ON_CLOSE,
            null_mut(),
        );
        if file == INVALID {
            return None;
        }
        let size = bytes.len() as u32;
        let is_read = ReadFile(file, bytes.as_mut_ptr(), size, &mut read, null_mut());
        CloseHandle(file);
        is_read != 0
    };
    bytes.truncate(read as usize);
    is_read.then_some(bytes)
}

pub fn write(path: &str, bytes: &[u8]) -> bool {
    let size = bytes.len() as u32;
    let mut written = 0;
    unsafe {
        let name = wide(path);
        let file = CreateFileW(
            name.as_ptr(),
            WRITE,
            0,
            null(),
            CREATE_ALWAYS,
            0,
            null_mut(),
        );
        if file == INVALID {
            return false;
        }
        let is_written = WriteFile(file, bytes.as_ptr(), size, &mut written, null_mut());
        CloseHandle(file);
        is_written != 0 && written == size
    }
}

pub fn forget(secret: &mut [u8]) {
    for byte in secret {
        unsafe { (byte as *mut u8).write_volatile(0) };
    }
}

pub enum Value<'a> {
    Text(&'a str),
    Number(u32),
}

pub enum Place {
    Player,
    PlayerForNow,
    Computer,
}

pub fn register(place: Place, key: &str, values: &[(&str, Value)]) -> bool {
    let (root, options) = match place {
        Place::Player => (CURRENT_USER, 0),
        Place::PlayerForNow => (CURRENT_USER, VOLATILE),
        Place::Computer => (LOCAL_MACHINE, 0),
    };
    let mut handle = null_mut();
    let result = unsafe {
        RegCreateKeyExW(
            root,
            wide(key).as_ptr(),
            0,
            null(),
            options,
            SET_VALUE | VIEW_32,
            null(),
            &mut handle,
            null_mut(),
        )
    };
    if result != 0 {
        return false;
    }
    let mut is_written = true;
    for (name, value) in values {
        let (kind, bytes) = match value {
            Value::Number(number) => (NUMBER, number.to_le_bytes().to_vec()),
            Value::Text(text) => {
                let units = wide(text).into_iter().flat_map(u16::to_le_bytes);
                (TEXT, units.collect())
            }
        };
        let (name, size) = (wide(name), bytes.len() as u32);
        let result =
            unsafe { RegSetValueExW(handle, name.as_ptr(), 0, kind, bytes.as_ptr(), size) };
        is_written &= result == 0;
    }
    unsafe { RegCloseKey(handle) };
    is_written
}

pub struct Module(Handle);

impl Module {
    pub fn load(path: &str) -> Option<Self> {
        let module =
            unsafe { LoadLibraryExW(wide(path).as_ptr(), null_mut(), ALTERED_SEARCH_PATH) };
        (!module.is_null()).then_some(Self(module))
    }

    pub fn base(&self) -> u64 {
        self.0 as u64
    }

    pub fn function(&self, name: &core::ffi::CStr) -> Option<*const c_void> {
        let found = unsafe { GetProcAddress(self.0, name.as_ptr()) };
        (!found.is_null()).then_some(found)
    }
}

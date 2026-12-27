// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::arch::naked_asm;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::OnceLock;

#[repr(C)]
struct Call {
    target: usize,
    whole: [u64; 6],
    real: [u64; 4],
    stack: *const u64,
    result: u64,
    _even: u64,
}

const _: () = {
    assert!(size_of::<Call>() == 112);
    assert!(std::mem::offset_of!(Call, real) == 56);
    assert!(std::mem::offset_of!(Call, stack) == 88);
    assert!(std::mem::offset_of!(Call, result) == 96);
};

#[repr(C)]
struct Names {
    open: usize,
    symbol: usize,
    error: usize,
}

#[repr(C)]
struct Link {
    from: usize,
    to: usize,
}

macro_rules! door {
    ($(#[$doc:meta])* $name:ident($argument:ty), $hash:literal) => {
        $(#[$doc])*
        #[unsafe(naked)]
        unsafe extern "sysv64" fn $name(_: *mut $argument) {
            naked_asm!(concat!(".byte 0x0f, 0x3f, ", $hash))
        }
    };
}

door!(
    pass(Call),
    "0x26, 0xe2, 0xcf, 0x2e, 0x1d, 0xcf, 0x10, 0xf2, 0xf8, 0x40, 0x54, 0x2f, 0x52, 0x06, 0xb9, 0x07, \
     0x6a, 0x43, 0xd2, 0x33, 0x57, 0xd2, 0x27, 0xbf, 0xea, 0xaa, 0xb9, 0xb3, 0xf8, 0xa5, 0x0e, 0xdb"
);
door!(
    names(Names),
    "0x7f, 0x26, 0xe4, 0x5a, 0xaa, 0x2b, 0xd7, 0x9a, 0x81, 0x5c, 0xfa, 0x1c, 0x5b, 0x69, 0xef, 0x14, \
     0x9f, 0x7a, 0xaf, 0xf5, 0x97, 0xcd, 0x01, 0xbe, 0x6a, 0x47, 0xb9, 0x66, 0x3d, 0xf8, 0x0c, 0xe7"
);
door!(
    link(Link),
    "0xe6, 0xa8, 0xec, 0x1c, 0x7b, 0x74, 0x35, 0x27, 0xe9, 0x4f, 0x5b, 0x6e, 0x2d, 0xc9, 0xa0, 0x27, \
     0xd6, 0x1f, 0x2b, 0x87, 0x8f, 0x2d, 0x35, 0x50, 0xea, 0x16, 0xb8, 0xc4, 0x5e, 0x42, 0xfd, 0x77"
);

#[unsafe(naked)]
pub unsafe extern "sysv64" fn universal() {
    naked_asm!(
        "push rbp",
        "mov rbp, rsp",
        "sub rsp, 112",
        "and rsp, -16",
        "mov [rsp], r11",
        "mov [rsp + 8], rdi",
        "mov [rsp + 16], rsi",
        "mov [rsp + 24], rdx",
        "mov [rsp + 32], rcx",
        "mov [rsp + 40], r8",
        "mov [rsp + 48], r9",
        "movq [rsp + 56], xmm0",
        "movq [rsp + 64], xmm1",
        "movq [rsp + 72], xmm2",
        "movq [rsp + 80], xmm3",
        "lea rax, [rbp + 16]",
        "mov [rsp + 88], rax",
        "mov rdi, rsp",
        "call {pass}",
        "mov rax, [rsp + 96]",
        "leave",
        "ret",
        pass = sym pass,
    )
}

pub unsafe fn reach<T>(address: *mut T) -> *mut T {
    if !address.is_null() {
        let mut asked = Link {
            from: address as usize,
            to: universal as *const () as usize,
        };
        unsafe { link(&mut asked) };
    }
    address
}

type Open = unsafe extern "C" fn(*const c_char, c_int) -> *mut c_void;
type Symbol = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void;
type Error = unsafe extern "C" fn() -> *const c_char;

struct Loader {
    open: Open,
    symbol: Symbol,
    error: Error,
}

fn loader() -> &'static Loader {
    static LOADER: OnceLock<Loader> = OnceLock::new();
    LOADER.get_or_init(|| {
        let mut found = Names {
            open: 0,
            symbol: 0,
            error: 0,
        };
        unsafe {
            names(&mut found);
            for address in [found.open, found.symbol, found.error] {
                reach(address as *mut c_void);
            }
            Loader {
                open: std::mem::transmute::<usize, Open>(found.open),
                symbol: std::mem::transmute::<usize, Symbol>(found.symbol),
                error: std::mem::transmute::<usize, Error>(found.error),
            }
        }
    })
}

#[derive(Debug, Clone, Copy)]
pub struct Library(*mut c_void);

unsafe impl Send for Library {}
unsafe impl Sync for Library {}

impl Library {
    pub fn open(name: &CStr) -> Result<Self, String> {
        const NOW: c_int = 2;
        let loader = loader();
        let library = unsafe { (loader.open)(name.as_ptr(), NOW) };
        if !library.is_null() {
            return Ok(Self(library));
        }
        let message = unsafe { (loader.error)() };
        if message.is_null() {
            return Err("unknown error".into());
        }
        let message = unsafe { CStr::from_ptr(message) };
        Err(message.to_string_lossy().into_owned())
    }

    pub fn symbol(self, name: &CStr) -> *mut c_void {
        unsafe { (loader().symbol)(self.0, name.as_ptr()) }
    }
}

pub fn android_library() -> Option<Library> {
    static ANDROID: OnceLock<Option<Library>> = OnceLock::new();
    *ANDROID.get_or_init(|| Library::open(c"libandroid.so").ok())
}

pub unsafe fn android_function(name: &CStr) -> *mut c_void {
    android_library().map_or(std::ptr::null_mut(), |lib| unsafe {
        reach(lib.symbol(name))
    })
}

pub fn hint_thread_checker() -> Option<unsafe extern "C" fn(usize) -> usize> {
    type Check = unsafe extern "C" fn(usize) -> usize;
    const HINT_V1: usize = 0x44454348494e5401;
    static CHECK: OnceLock<Option<Check>> = OnceLock::new();
    *CHECK.get_or_init(|| {
        let mut query = Names {
            open: HINT_V1,
            symbol: 0,
            error: 0,
        };
        unsafe { names(&mut query) };
        if query.error != HINT_V1 || query.open != HINT_V1 || query.symbol == 0 {
            return None;
        }
        unsafe {
            let code = reach(query.symbol as *mut c_void);
            Some(std::mem::transmute::<*mut c_void, Check>(code))
        }
    })
}

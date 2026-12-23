// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Interposed libc functions. The `exec` family may be called between `fork`
//! and `exec`, so it uses the stack, raw system calls and nothing that locks.

use crate::rewrite::{
    decide, program_from_cmdline, search_candidate, through_linker, Action, HEADER_LEN,
};
use libc::{c_char, c_int, c_void, pid_t, size_t, ssize_t};
use std::ffi::{CStr, CString, OsStr};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::OnceLock;

type Strings = *const *const c_char;

const LINKER: &CStr = c"/system/bin/linker64";
const SELF_EXE: &CStr = c"/proc/self/exe";
const DEFAULT_PATH: &[u8] = b"/system/bin";
/// Longer argument lists are moved to a mapping of their own.
const INLINE_ARGUMENTS: usize = 256;

/// Program hidden behind the linker, unset when started normally.
static PROGRAM: OnceLock<CString> = OnceLock::new();
static NEXT_REALPATH: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static NEXT_POSIX_SPAWN: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

type Realpath = unsafe extern "C" fn(*const c_char, *mut c_char) -> *mut c_char;
type PosixSpawn = unsafe extern "C" fn(
    *mut pid_t,
    *const c_char,
    *const c_void,
    *const c_void,
    Strings,
    Strings,
) -> c_int;

extern "C" {
    static environ: Strings;
}

#[used]
#[link_section = ".init_array"]
static INITIALISE: extern "C" fn() = initialise;

extern "C" fn initialise() {
    crate::refused::install();
    if let Some(value) = std::env::var_os("DIRECTEC_SSBS") {
        directec_cores::speculation::allow(value == "1");
    }
    // Resolved now because `dlsym` takes the linker lock, which may be held by
    // another thread when a forked child calls `posix_spawn`.
    next(&NEXT_REALPATH, c"realpath");
    next(&NEXT_POSIX_SPAWN, c"posix_spawn");
    if let Some(program) = hidden_program() {
        // Cannot be set already: constructors run once, on a single thread.
        let _ = PROGRAM.set(program);
    }
}

fn hidden_program() -> Option<CString> {
    let executable = std::fs::read_link("/proc/self/exe").ok()?;
    let cmdline = std::fs::read("/proc/self/cmdline").ok()?;
    let program = program_from_cmdline(executable.as_os_str().as_bytes(), &cmdline)?;
    let program = Path::new(OsStr::from_bytes(program));
    let resolved = std::fs::canonicalize(program)
        .or_else(|_| std::path::absolute(program))
        .ok()?;
    CString::new(resolved.into_os_string().into_vec()).ok()
}

/// Definition of `name` that follows this library, null if there is none.
fn next(cache: &AtomicPtr<c_void>, name: &CStr) -> *mut c_void {
    let known = cache.load(Ordering::Acquire);
    if !known.is_null() {
        return known;
    }
    // SAFETY: `name` is a valid C string and RTLD_NEXT a valid pseudo-handle.
    let found = unsafe { libc::dlsym(libc::RTLD_NEXT, name.as_ptr()) };
    cache.store(found, Ordering::Release);
    found
}

fn set_errno(code: c_int) {
    // SAFETY: `__errno` returns the valid thread-local location.
    unsafe { *libc::__errno() = code };
}

fn errno() -> c_int {
    // SAFETY: as above.
    unsafe { *libc::__errno() }
}

/// Reads the start of a program; returns 0 when it cannot be read.
///
/// # Safety
/// `path` must be a valid C string.
unsafe fn read_header(path: *const c_char, header: &mut [u8; HEADER_LEN]) -> usize {
    // SAFETY: `path` is valid per the contract, the buffer is ours, and the
    // descriptor is closed exactly once.
    unsafe {
        let fd = libc::open(path, libc::O_RDONLY | libc::O_CLOEXEC);
        if fd < 0 {
            return 0;
        }
        let read = libc::read(fd, header.as_mut_ptr().cast(), header.len());
        libc::close(fd);
        usize::try_from(read).unwrap_or(0)
    }
}

/// Writes the NUL-terminated absolute form of a relative `name`.
fn make_absolute(name: &[u8], out: &mut [u8]) -> Result<(), c_int> {
    let mut directory = [0u8; libc::PATH_MAX as usize];
    // SAFETY: the buffer is ours and its exact size is given.
    if unsafe { libc::getcwd(directory.as_mut_ptr().cast(), directory.len()) }.is_null() {
        return Err(errno());
    }
    let directory = CStr::from_bytes_until_nul(&directory).map_err(|_| libc::ENAMETOOLONG)?;
    search_candidate(directory.to_bytes(), name, out)
        .map(|_| ())
        .ok_or(libc::ENAMETOOLONG)
}

/// Calls `run` with the program and arguments actually to be executed.
/// `Err` carries an error number, nothing having been executed.
///
/// # Safety
/// `path` must be null or a valid C string, `argv` null or a null-terminated
/// array of C strings.
unsafe fn launch(
    path: *const c_char,
    argv: Strings,
    run: impl FnOnce(*const c_char, Strings) -> c_int,
) -> Result<c_int, c_int> {
    if path.is_null() || argv.is_null() {
        return Ok(run(path, argv));
    }
    let mut header = [0; HEADER_LEN];
    // SAFETY: `path` is a valid C string, checked for null above.
    let (name, length) = unsafe {
        (
            CStr::from_ptr(path).to_bytes(),
            read_header(path, &mut header),
        )
    };
    match decide(name, &header[..length]) {
        Action::Direct => return Ok(run(path, argv)),
        Action::Refuse => return Err(libc::ENOEXEC),
        Action::ThroughLinker => {}
    }

    // The linker only accepts absolute paths.
    let mut absolute = [0u8; libc::PATH_MAX as usize];
    let path = if name.starts_with(b"/") {
        path
    } else {
        make_absolute(name, &mut absolute)?;
        absolute.as_ptr().cast()
    };

    // SAFETY: `argv` is null-terminated, so every index read is in bounds and
    // the resulting slice covers initialised pointers.
    let arguments = unsafe {
        let count = (0..)
            .take_while(|&index| !(*argv.add(index)).is_null())
            .count();
        std::slice::from_raw_parts(argv, count)
    };
    let mut inline = [ptr::null(); INLINE_ARGUMENTS];
    let linker = LINKER.as_ptr();
    if through_linker(linker, path, arguments, ptr::null(), &mut inline).is_some() {
        return Ok(run(linker, inline.as_ptr()));
    }

    let slots = arguments.len() + 3;
    let bytes = slots * size_of::<*const c_char>();
    // SAFETY: a private anonymous mapping, checked before use, large enough and
    // aligned for `slots` pointers, and unmapped once nobody refers to it.
    unsafe {
        let mapping = libc::mmap(
            ptr::null_mut(),
            bytes,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        );
        if mapping == libc::MAP_FAILED {
            return Err(libc::ENOMEM);
        }
        let out = std::slice::from_raw_parts_mut(mapping.cast::<*const c_char>(), slots);
        through_linker(linker, path, arguments, ptr::null(), out);
        let result = run(linker, out.as_ptr());
        let code = errno();
        libc::munmap(mapping, bytes);
        set_errno(code);
        Ok(result)
    }
}

/// # Safety
/// Same contract as `execve(2)`.
#[no_mangle]
pub unsafe extern "C" fn execve(path: *const c_char, argv: Strings, envp: Strings) -> c_int {
    // SAFETY: the caller upholds the contract of `execve`; the system call is
    // used directly because `libc::execve` would resolve to this function.
    let result = unsafe {
        launch(path, argv, |program, arguments| {
            libc::syscall(libc::SYS_execve, program, arguments, envp) as c_int
        })
    };
    result.unwrap_or_else(|code| {
        set_errno(code);
        -1
    })
}

/// # Safety
/// Same contract as `execv(3)`.
#[no_mangle]
pub unsafe extern "C" fn execv(path: *const c_char, argv: Strings) -> c_int {
    // SAFETY: forwarded contract; `environ` is maintained by libc.
    unsafe { execve(path, argv, environ) }
}

/// # Safety
/// Same contract as `execvp(3)`.
#[no_mangle]
pub unsafe extern "C" fn execvp(file: *const c_char, argv: Strings) -> c_int {
    // SAFETY: forwarded contract; `environ` is maintained by libc.
    unsafe { execvpe(file, argv, environ) }
}

/// # Safety
/// Same contract as `execvpe(3)`.
#[no_mangle]
pub unsafe extern "C" fn execvpe(file: *const c_char, argv: Strings, envp: Strings) -> c_int {
    if file.is_null() {
        set_errno(libc::EFAULT);
        return -1;
    }
    // SAFETY: `file` is a valid C string per the contract.
    let name = unsafe { CStr::from_ptr(file) }.to_bytes();
    if name.is_empty() {
        set_errno(libc::ENOENT);
        return -1;
    }
    if name.contains(&b'/') {
        // SAFETY: forwarded contract.
        return unsafe { execve(file, argv, envp) };
    }
    // SAFETY: `getenv` returns null or a C string that outlives this call.
    let search = unsafe {
        let path = libc::getenv(c"PATH".as_ptr());
        if path.is_null() {
            DEFAULT_PATH
        } else {
            CStr::from_ptr(path).to_bytes()
        }
    };
    let mut candidate = [0u8; libc::PATH_MAX as usize];
    let mut denied = false;
    for directory in search.split(|&byte| byte == b':') {
        if search_candidate(directory, name, &mut candidate).is_none() {
            continue;
        }
        // SAFETY: `candidate` was just NUL-terminated; the rest is forwarded.
        unsafe { execve(candidate.as_ptr().cast(), argv, envp) };
        match errno() {
            libc::ENOENT | libc::ENOTDIR => {}
            libc::EACCES => denied = true,
            _ => return -1,
        }
    }
    set_errno(if denied { libc::EACCES } else { libc::ENOENT });
    -1
}

/// # Safety
/// Same contract as `posix_spawn(3)`.
#[no_mangle]
pub unsafe extern "C" fn posix_spawn(
    pid: *mut pid_t,
    path: *const c_char,
    actions: *const c_void,
    attributes: *const c_void,
    argv: Strings,
    envp: Strings,
) -> c_int {
    let next = next(&NEXT_POSIX_SPAWN, c"posix_spawn");
    if next.is_null() {
        return libc::ENOSYS;
    }
    // SAFETY: the symbol comes from libc, whose `posix_spawn` has this
    // signature; both opaque pointers are passed through untouched.
    unsafe {
        let spawn = std::mem::transmute::<*mut c_void, PosixSpawn>(next);
        launch(path, argv, |program, arguments| {
            spawn(pid, program, actions, attributes, arguments, envp)
        })
    }
    .unwrap_or_else(|code| code)
}

/// The hidden program, when `path` is `/proc/self/exe`.
///
/// # Safety
/// `path` must be null or a valid C string.
unsafe fn hidden_target(path: *const c_char) -> Option<&'static CStr> {
    let program = PROGRAM.get()?;
    // SAFETY: valid C string per the contract, null being excluded first.
    let is_self = !path.is_null() && unsafe { CStr::from_ptr(path) } == SELF_EXE;
    is_self.then_some(program.as_c_str())
}

/// # Safety
/// Same contract as `readlink(2)`.
#[no_mangle]
pub unsafe extern "C" fn readlink(
    path: *const c_char,
    buffer: *mut c_char,
    size: size_t,
) -> ssize_t {
    // SAFETY: at most `size` bytes are written to the caller's buffer, and
    // `readlinkat` with AT_FDCWD is the definition of `readlink`.
    unsafe {
        match hidden_target(path) {
            Some(program) if size > 0 => {
                let length = program.to_bytes().len().min(size);
                ptr::copy_nonoverlapping(program.as_ptr(), buffer, length);
                length as ssize_t
            }
            _ => libc::readlinkat(libc::AT_FDCWD, path, buffer, size),
        }
    }
}

/// # Safety
/// Same contract as `realpath(3)`.
#[no_mangle]
pub unsafe extern "C" fn realpath(path: *const c_char, resolved: *mut c_char) -> *mut c_char {
    let next = next(&NEXT_REALPATH, c"realpath");
    if next.is_null() {
        set_errno(libc::ENOSYS);
        return ptr::null_mut();
    }
    // SAFETY: the symbol comes from libc, whose `realpath` has this signature.
    unsafe {
        let realpath = std::mem::transmute::<*mut c_void, Realpath>(next);
        realpath(hidden_target(path).map_or(path, CStr::as_ptr), resolved)
    }
}

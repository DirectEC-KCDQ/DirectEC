// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::rewrite::{
    decide, program_from_cmdline, search_candidate, through_linker, Action, HEADER_LEN,
};
use crate::signals::Signals;
use libc::{c_char, c_int, c_void, pid_t, pthread_t, size_t, ssize_t};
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
const INLINE_ARGUMENTS: usize = 256;

static PROGRAM: OnceLock<CString> = OnceLock::new();
static NEXT_REALPATH: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static NEXT_POSIX_SPAWN: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static NEXT_SIGACTION: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static NEXT_PTHREAD_KILL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static SIGNALS: Signals = Signals::new();

type Realpath = unsafe extern "C" fn(*const c_char, *mut c_char) -> *mut c_char;
type PosixSpawn = unsafe extern "C" fn(
    *mut pid_t,
    *const c_char,
    *const c_void,
    *const c_void,
    Strings,
    Strings,
) -> c_int;
type Sigaction = unsafe extern "C" fn(c_int, *const libc::sigaction, *mut libc::sigaction) -> c_int;
type PthreadKill = unsafe extern "C" fn(pthread_t, c_int) -> c_int;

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
    next(&NEXT_REALPATH, c"realpath");
    next(&NEXT_POSIX_SPAWN, c"posix_spawn");
    next(&NEXT_SIGACTION, c"sigaction");
    next(&NEXT_PTHREAD_KILL, c"pthread_kill");
    if let Some(program) = hidden_program() {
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

fn next(cache: &AtomicPtr<c_void>, name: &CStr) -> *mut c_void {
    let known = cache.load(Ordering::Acquire);
    if !known.is_null() {
        return known;
    }
    let found = unsafe { libc::dlsym(libc::RTLD_NEXT, name.as_ptr()) };
    cache.store(found, Ordering::Release);
    found
}

fn set_errno(code: c_int) {
    unsafe { *libc::__errno() = code };
}

fn errno() -> c_int {
    unsafe { *libc::__errno() }
}

unsafe fn read_header(path: *const c_char, header: &mut [u8; HEADER_LEN]) -> usize {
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

fn make_absolute(name: &[u8], out: &mut [u8]) -> Result<(), c_int> {
    let mut directory = [0u8; libc::PATH_MAX as usize];
    if unsafe { libc::getcwd(directory.as_mut_ptr().cast(), directory.len()) }.is_null() {
        return Err(errno());
    }
    let directory = CStr::from_bytes_until_nul(&directory).map_err(|_| libc::ENAMETOOLONG)?;
    search_candidate(directory.to_bytes(), name, out)
        .map(|_| ())
        .ok_or(libc::ENAMETOOLONG)
}

unsafe fn launch(
    path: *const c_char,
    argv: Strings,
    run: impl FnOnce(*const c_char, Strings) -> c_int,
) -> Result<c_int, c_int> {
    if path.is_null() || argv.is_null() {
        return Ok(run(path, argv));
    }
    let mut header = [0; HEADER_LEN];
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

    let mut absolute = [0u8; libc::PATH_MAX as usize];
    let path = if name.starts_with(b"/") {
        path
    } else {
        make_absolute(name, &mut absolute)?;
        absolute.as_ptr().cast()
    };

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

#[no_mangle]
pub unsafe extern "C" fn execve(path: *const c_char, argv: Strings, envp: Strings) -> c_int {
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

#[no_mangle]
pub unsafe extern "C" fn execv(path: *const c_char, argv: Strings) -> c_int {
    unsafe { execve(path, argv, environ) }
}

#[no_mangle]
pub unsafe extern "C" fn execvp(file: *const c_char, argv: Strings) -> c_int {
    unsafe { execvpe(file, argv, environ) }
}

#[no_mangle]
pub unsafe extern "C" fn execvpe(file: *const c_char, argv: Strings, envp: Strings) -> c_int {
    if file.is_null() {
        set_errno(libc::EFAULT);
        return -1;
    }
    let name = unsafe { CStr::from_ptr(file) }.to_bytes();
    if name.is_empty() {
        set_errno(libc::ENOENT);
        return -1;
    }
    if name.contains(&b'/') {
        return unsafe { execve(file, argv, envp) };
    }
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
    unsafe {
        let spawn = std::mem::transmute::<*mut c_void, PosixSpawn>(next);
        launch(path, argv, |program, arguments| {
            spawn(pid, program, actions, attributes, arguments, envp)
        })
    }
    .unwrap_or_else(|code| code)
}

unsafe fn hidden_target(path: *const c_char) -> Option<&'static CStr> {
    let program = PROGRAM.get()?;
    let is_self = !path.is_null() && unsafe { CStr::from_ptr(path) } == SELF_EXE;
    is_self.then_some(program.as_c_str())
}

#[no_mangle]
pub unsafe extern "C" fn readlink(
    path: *const c_char,
    buffer: *mut c_char,
    size: size_t,
) -> ssize_t {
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

#[no_mangle]
pub unsafe extern "C" fn realpath(path: *const c_char, resolved: *mut c_char) -> *mut c_char {
    let next = next(&NEXT_REALPATH, c"realpath");
    if next.is_null() {
        set_errno(libc::ENOSYS);
        return ptr::null_mut();
    }
    unsafe {
        let realpath = std::mem::transmute::<*mut c_void, Realpath>(next);
        realpath(hidden_target(path).map_or(path, CStr::as_ptr), resolved)
    }
}

#[no_mangle]
pub unsafe extern "C" fn sigaction(
    signal: c_int,
    action: *const libc::sigaction,
    old: *mut libc::sigaction,
) -> c_int {
    let next = next(&NEXT_SIGACTION, c"sigaction");
    if next.is_null() {
        set_errno(libc::ENOSYS);
        return -1;
    }
    unsafe {
        let next = std::mem::transmute::<*mut c_void, Sigaction>(next);
        let Some(handler) = action.as_ref().map(|action| action.sa_sigaction) else {
            return next(signal, action, old);
        };
        let given = SIGNALS.handled(signal, handler);
        let result = next(given, action, old);
        if result == 0 {
            SIGNALS.placed(signal, given, handler);
        }
        result
    }
}

#[no_mangle]
pub unsafe extern "C" fn pthread_kill(thread: pthread_t, signal: c_int) -> c_int {
    let next = next(&NEXT_PTHREAD_KILL, c"pthread_kill");
    if next.is_null() {
        return libc::ENOSYS;
    }
    unsafe {
        let next = std::mem::transmute::<*mut c_void, PthreadKill>(next);
        next(thread, SIGNALS.sent(signal))
    }
}

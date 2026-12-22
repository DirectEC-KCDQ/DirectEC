// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Limits of the process that gives the shaders of other players to the driver.
//!
//! A shader made to abuse a driver finds a process without network, which can neither
//! start another program nor look into one.

use std::io;

/// Offsets in `seccomp_data`.
const CALL: u32 = 0;
const ARCHITECTURE: u32 = 4;
/// Low half of the first argument: every supported processor is little-endian.
const FIRST_ARGUMENT: u32 = 16;

#[cfg(target_arch = "aarch64")]
const THIS_ARCHITECTURE: u32 = 0xc000_00b7;
#[cfg(target_arch = "x86_64")]
const THIS_ARCHITECTURE: u32 = 0xc000_003e;

/// Instructions of filters, from `linux/bpf_common.h`: load a word, compare it with a
/// constant, give the answer.
const LOAD: u32 = 0x20;
const EQUALS: u32 = 0x15;
const RETURN: u32 = 0x06;

const FORBIDDEN: [libc::c_long; 5] = [
    libc::SYS_execve,
    libc::SYS_execveat,
    libc::SYS_ptrace,
    libc::SYS_process_vm_readv,
    libc::SYS_process_vm_writev,
];

fn step(code: u32, jt: u8, jf: u8, k: u32) -> libc::sock_filter {
    libc::sock_filter {
        code: code as u16,
        jt,
        jf,
        k,
    }
}

/// Applies to the threads started from now on, and cannot be undone.
pub fn enter() -> io::Result<()> {
    let refuse = libc::SECCOMP_RET_ERRNO | libc::EACCES as u32;

    let mut steps = vec![
        step(LOAD, 0, 0, ARCHITECTURE),
        // System calls of 32-bit programs have other numbers.
        step(EQUALS, 1, 0, THIS_ARCHITECTURE),
        step(RETURN, 0, 0, libc::SECCOMP_RET_KILL_PROCESS),
        step(LOAD, 0, 0, CALL),
    ];
    for call in FORBIDDEN {
        steps.push(step(EQUALS, 0, 1, call as u32));
        steps.push(step(RETURN, 0, 0, refuse));
    }
    // Drivers talk to the services of Android through local sockets.
    steps.extend([
        step(EQUALS, 0, 3, libc::SYS_socket as u32),
        step(LOAD, 0, 0, FIRST_ARGUMENT),
        step(EQUALS, 1, 0, libc::AF_UNIX as u32),
        step(RETURN, 0, 0, refuse),
        step(RETURN, 0, 0, libc::SECCOMP_RET_ALLOW),
    ]);
    let program = libc::sock_fprog {
        len: steps.len() as u16,
        filter: steps.as_mut_ptr(),
    };
    let no_core = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: the structures are valid for the calls, which copy them.
    let results = unsafe {
        [
            libc::setrlimit(libc::RLIMIT_CORE, &no_core),
            libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0),
            libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &program),
        ]
    };
    if results.contains(&-1) {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::os::unix::net::UnixStream;
    use std::process::Command;

    #[test]
    fn neither_network_nor_programs_are_left() {
        // The filter only concerns this thread and those it starts.
        std::thread::spawn(|| {
            enter().unwrap();
            let refused = |error: io::Error| error.raw_os_error() == Some(libc::EACCES);
            assert!(refused(TcpListener::bind("127.0.0.1:0").unwrap_err()));
            assert!(refused(Command::new("/bin/sh").spawn().unwrap_err()));
            UnixStream::pair().unwrap();
            std::fs::read("/proc/self/status").unwrap();
            assert!(
                std::thread::spawn(|| TcpListener::bind("127.0.0.1:0").is_err())
                    .join()
                    .unwrap()
            );
        })
        .join()
        .unwrap();
    }
}

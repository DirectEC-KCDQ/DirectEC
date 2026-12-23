// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! System calls that Android refuses to applications.
//!
//! Its filter does not make them fail: it sends `SIGSYS`, which ends the process.
//! Wine tries recent system calls and does without them when they fail, so they are
//! made to fail as on a kernel that does not have them.

use libc::{c_int, c_void, siginfo_t, ucontext_t};
use std::ptr;

/// `si_code` of a signal sent by a filter.
const SYS_SECCOMP: c_int = 1;

/// Stays in place until the program installs a handler of its own.
pub fn install() {
    // SAFETY: an all-zero `sigaction` is valid, and `answer` has the signature that
    // SA_SIGINFO asks for.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = answer as *const () as usize;
        action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK | libc::SA_NODEFER;
        libc::sigaction(libc::SIGSYS, &action, ptr::null_mut());
    }
}

/// Only touches its arguments, as anything else could be interrupted by the signal.
///
/// # Safety
/// Only called by the kernel, with valid pointers.
unsafe extern "C" fn answer(signal: c_int, info: *mut siginfo_t, context: *mut c_void) {
    // SAFETY: per the contract. The kernel restores the registers from this context,
    // and the interrupted code expects the result of its system call there.
    unsafe {
        if (*info).si_code == SYS_SECCOMP {
            set_result(&mut *context.cast(), -i64::from(libc::ENOSYS));
        } else {
            // Sent by a program: do what would have happened without this handler.
            libc::signal(signal, libc::SIG_DFL);
            libc::raise(signal);
        }
    }
}

#[cfg(target_arch = "aarch64")]
fn set_result(context: &mut ucontext_t, result: i64) {
    context.uc_mcontext.regs[0] = result as _;
}

#[cfg(target_arch = "x86_64")]
fn set_result(context: &mut ucontext_t, result: i64) {
    context.uc_mcontext.gregs[libc::REG_RAX as usize] = result;
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::io::Error;

    const FUTEX_WAITV: u32 = 449;

    /// Refuses one system call to this thread, the way Android does.
    fn refuse(call: u32) {
        let step = |code: u32, jt, jf, k| libc::sock_filter {
            code: code as u16,
            jt,
            jf,
            k,
        };
        let mut steps = [
            step(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, 0, 0, 0),
            step(libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K, 0, 1, call),
            step(libc::BPF_RET | libc::BPF_K, 0, 0, libc::SECCOMP_RET_TRAP),
            step(libc::BPF_RET | libc::BPF_K, 0, 0, libc::SECCOMP_RET_ALLOW),
        ];
        let program = libc::sock_fprog {
            len: steps.len() as u16,
            filter: steps.as_mut_ptr(),
        };
        // SAFETY: the filter is valid for the call, which copies it.
        unsafe {
            assert_eq!(libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0), 0);
            let mode = libc::SECCOMP_MODE_FILTER;
            let result = libc::prctl(libc::PR_SET_SECCOMP, mode, &program);
            assert_eq!(result, 0, "{}", Error::last_os_error());
        }
    }

    #[test]
    fn a_refused_system_call_fails_instead_of_ending_the_process() {
        install();
        std::thread::spawn(|| {
            refuse(FUTEX_WAITV);
            for _ in 0..3 {
                // SAFETY: refused before its arguments are read.
                let result = unsafe { libc::syscall(i64::from(FUTEX_WAITV), 0, 0, 0, 0, 0) };
                let error = Error::last_os_error().raw_os_error();
                assert_eq!((result, error), (-1, Some(libc::ENOSYS)));
            }
            // The others still work.
            // SAFETY: takes no argument.
            assert!(unsafe { libc::getppid() } > 0);
        })
        .join()
        .unwrap();
    }
}

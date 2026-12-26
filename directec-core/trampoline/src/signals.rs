// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use libc::c_int;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const SPOKEN: c_int = libc::SIGUSR1;
const SPARE: c_int = 64;

pub struct Signals {
    owner: AtomicUsize,
    has_guest: AtomicBool,
}

impl Signals {
    pub const fn new() -> Self {
        Self {
            owner: AtomicUsize::new(0),
            has_guest: AtomicBool::new(false),
        }
    }

    pub fn handled(&self, signal: c_int, handler: usize) -> c_int {
        if signal != SPOKEN {
            return signal;
        }
        let is_handler = handler != libc::SIG_DFL && handler != libc::SIG_IGN;
        let owner = match self.owner.load(Ordering::Acquire) {
            0 if !is_handler => return signal,
            0 => (self.owner)
                .compare_exchange(0, handler, Ordering::AcqRel, Ordering::Acquire)
                .map_or_else(|other| other, |_| handler),
            owner => owner,
        };
        if owner == handler {
            signal
        } else {
            SPARE
        }
    }

    pub fn placed(&self, signal: c_int, given: c_int, handler: usize) {
        if given != signal {
            (self.has_guest).store(handler != libc::SIG_DFL, Ordering::Release);
        }
    }

    pub fn sent(&self, signal: c_int) -> c_int {
        if signal == SPOKEN && self.has_guest.load(Ordering::Acquire) {
            SPARE
        } else {
            signal
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::ptr;

    static HEARD_BY_WINE: AtomicUsize = AtomicUsize::new(0);
    static HEARD_BY_LIBRARY: AtomicUsize = AtomicUsize::new(0);

    extern "C" fn wine(_: c_int) {
        HEARD_BY_WINE.fetch_add(1, Ordering::SeqCst);
    }

    extern "C" fn library(_: c_int) {
        HEARD_BY_LIBRARY.fetch_add(1, Ordering::SeqCst);
    }

    fn address(handler: extern "C" fn(c_int)) -> usize {
        handler as *const () as usize
    }

    fn handle(signals: &Signals, handler: usize) {
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = handler;
            let given = signals.handled(libc::SIGUSR1, handler);
            assert_eq!(libc::sigaction(given, &action, ptr::null_mut()), 0);
            signals.placed(libc::SIGUSR1, given, handler);
        }
    }

    fn send(signal: c_int) {
        let refused = unsafe { libc::pthread_kill(libc::pthread_self(), signal) };
        assert_eq!(refused, 0);
    }

    fn heard() -> (usize, usize) {
        let read = |count: &AtomicUsize| count.load(Ordering::SeqCst);
        (read(&HEARD_BY_WINE), read(&HEARD_BY_LIBRARY))
    }

    #[test]
    fn a_library_does_not_take_the_messages_of_the_server() {
        let signals = Signals::new();
        handle(&signals, address(wine));
        send(libc::SIGUSR1);
        assert_eq!(heard(), (1, 0));
        handle(&signals, address(library));
        send(libc::SIGUSR1);
        assert_eq!(heard(), (2, 0));
        send(signals.sent(libc::SIGUSR1));
        assert_eq!(heard(), (2, 1));
        handle(&signals, libc::SIG_IGN);
        send(signals.sent(libc::SIGUSR1));
        send(libc::SIGUSR1);
        assert_eq!(heard(), (3, 1));
    }

    #[test]
    fn the_other_signal_is_only_sent_to_who_hears_it() {
        let signals = Signals::new();
        signals.handled(SPOKEN, address(wine));
        let given = signals.handled(SPOKEN, address(library));
        assert_eq!(given, SPARE);
        assert_eq!(signals.sent(SPOKEN), SPOKEN);
        signals.placed(SPOKEN, given, address(library));
        assert_eq!(signals.sent(SPOKEN), SPARE);
        let given = signals.handled(SPOKEN, libc::SIG_DFL);
        assert_eq!(given, SPARE);
        signals.placed(SPOKEN, given, libc::SIG_DFL);
        assert_eq!(signals.sent(SPOKEN), SPOKEN);
    }

    #[test]
    fn a_single_owner_keeps_its_signal() {
        let signals = Signals::new();
        assert_eq!(signals.handled(SPOKEN, libc::SIG_IGN), SPOKEN);
        assert_eq!(signals.handled(SPOKEN, address(wine)), SPOKEN);
        assert_eq!(signals.handled(SPOKEN, address(wine)), SPOKEN);
        assert_eq!(signals.sent(SPOKEN), SPOKEN);
    }

    #[test]
    fn the_other_signals_belong_to_whoever_asks() {
        let signals = Signals::new();
        signals.handled(SPOKEN, address(wine));
        let given = signals.handled(SPOKEN, address(library));
        signals.placed(SPOKEN, given, address(library));
        for signal in [libc::SIGUSR2, libc::SIGSEGV, libc::SIGQUIT] {
            assert_eq!(signals.handled(signal, address(library)), signal);
            assert_eq!(signals.sent(signal), signal);
        }
        assert_eq!(signals.sent(0), 0);
    }
}

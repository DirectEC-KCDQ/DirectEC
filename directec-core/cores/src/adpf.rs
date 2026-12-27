// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[cfg(not(any(target_os = "android", directec_guest)))]
pub use nothing::open;

#[cfg(not(any(target_os = "android", directec_guest)))]
mod nothing {
    use crate::nano::{Change, Nanos, System, Work};
    use crate::Power;

    pub enum Nothing {}

    impl System for Nothing {
        fn follow(&mut self, _: &[i32], _: Nanos) -> bool {
            match *self {}
        }
        fn aim(&mut self, _: Nanos) {
            match *self {}
        }
        fn report(&mut self, _: &Work) {
            match *self {}
        }
        fn warn(&mut self, _: Change) {
            match *self {}
        }
    }

    pub fn open(_: Power) -> Option<Nothing> {
        directec_flux::tell!("adpf_error", reason = "unsupported_target");
        None
    }
}

#[cfg(any(target_os = "android", directec_guest))]
pub use android::open;

#[cfg(any(target_os = "android", directec_guest))]
mod android {
    use crate::nano::{Change, Nanos, System, Work};
    use crate::Power;
    use std::ffi::{c_char, c_int, c_void, CStr};
    use std::mem::transmute;
    use std::ptr::NonNull;

    use directec_flux::tell;

    type Check = unsafe extern "C" fn(usize) -> usize;
    type Session = NonNull<c_void>;
    type Function = NonNull<c_void>;
    type GetManager = unsafe extern "C" fn() -> *mut c_void;
    type Create = unsafe extern "C" fn(*mut c_void, *const i32, usize, i64) -> *mut c_void;
    type Tell = unsafe extern "C" fn(*mut c_void, i64) -> c_int;
    type Close = unsafe extern "C" fn(*mut c_void);
    type Follow = unsafe extern "C" fn(*mut c_void, *const i32, usize) -> c_int;
    type Prefer = unsafe extern "C" fn(*mut c_void, bool) -> c_int;
    type Warn = unsafe extern "C" fn(*mut c_void, bool, bool, *const c_char) -> c_int;
    type CreateWork = unsafe extern "C" fn() -> *mut c_void;
    type SetWork = unsafe extern "C" fn(*mut c_void, i64);
    type ReportWork = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;

    struct Detailed {
        work: NonNull<c_void>,
        free: Close,
        start: SetWork,
        total: SetWork,
        cpu: SetWork,
        gpu: SetWork,
        report: ReportWork,
    }

    struct Warnings {
        increase: Warn,
        spike: Warn,
        reset: Warn,
    }

    pub struct Android {
        manager: NonNull<c_void>,
        check: Check,
        failures: u8,
        disabled: bool,
        session: Option<Session>,
        saves_power: bool,
        create: Create,
        aim: Tell,
        report: Tell,
        close: Close,
        follow: Follow,
        prefer_efficiency: Option<Prefer>,
        detailed: Option<Detailed>,
        warnings: Option<Warnings>,
    }

    #[cfg(not(directec_guest))]
    unsafe extern "C" fn local_thread(tid: usize) -> usize {
        usize::from(unsafe { libc::syscall(libc::SYS_tgkill, libc::getpid(), tid, 0) } == 0)
    }

    fn failure(reason: &str, code: i32) {
        tell!("adpf_error", reason = reason, code = code);
    }

    #[cfg(not(directec_guest))]
    pub fn open(power: Power) -> Option<Android> {
        use std::sync::OnceLock;
        static LIBRARY: OnceLock<usize> = OnceLock::new();
        let library = *LIBRARY.get_or_init(|| unsafe {
            libc::dlopen(c"libandroid.so".as_ptr(), libc::RTLD_NOW) as usize
        });
        if library == 0 {
            failure("library_unavailable", 0);
            return None;
        }
        let find = |name: &CStr| {
            NonNull::new(unsafe { libc::dlsym(library as *mut c_void, name.as_ptr()) })
        };
        open_with(power, &find, local_thread)
    }

    #[cfg(all(test, directec_guest))]
    thread_local! {
        static TEST_API: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) };
    }

    #[cfg(directec_guest)]
    pub fn open(power: Power) -> Option<Android> {
        #[cfg(test)]
        if let Some(api) = TEST_API.get() {
            return open_with(power, &|name| tests::fake(name, api), tests::check);
        }
        let Some(check) = directec_passage::hint_thread_checker() else {
            failure("unsupported_target", 0);
            return None;
        };
        if directec_passage::android_library().is_none() {
            failure("library_unavailable", 0);
            return None;
        }
        let find = |name: &CStr| NonNull::new(unsafe { directec_passage::android_function(name) });
        open_with(power, &find, check)
    }

    fn open_with(power: Power, find: Find<'_>, check: Check) -> Option<Android> {
        let required = |name: &CStr| {
            let code = find(name);
            if code.is_none() {
                tell!(
                    "adpf_error",
                    reason = "missing_symbol",
                    symbol = name.to_str().unwrap_or("?")
                );
            }
            code
        };
        unsafe {
            let manager = required(c"APerformanceHint_getManager")?;
            let manager = transmute::<Function, GetManager>(manager);
            let create = required(c"APerformanceHint_createSession")?;
            let aim = required(c"APerformanceHint_updateTargetWorkDuration")?;
            let report = required(c"APerformanceHint_reportActualWorkDuration")?;
            let close = required(c"APerformanceHint_closeSession")?;
            let follow = required(c"APerformanceHint_setThreads")?;
            let prefer = find(c"APerformanceHint_setPreferPowerEfficiency");
            let Some(manager) = NonNull::new(manager()) else {
                failure("null_manager", 0);
                return None;
            };
            let detailed = Detailed::find(find);
            let warnings = Warnings::find(find);
            tell!(
                "adpf_ready",
                guest = cfg!(directec_guest),
                detailed = detailed.is_some(),
                warnings = warnings.is_some()
            );
            Some(Android {
                create: transmute::<Function, Create>(create),
                aim: transmute::<Function, Tell>(aim),
                report: transmute::<Function, Tell>(report),
                close: transmute::<Function, Close>(close),
                follow: transmute::<Function, Follow>(follow),
                prefer_efficiency: prefer.map(|function| transmute::<Function, Prefer>(function)),
                detailed,
                warnings,
                manager,
                check,
                failures: 0,
                disabled: false,
                session: None,
                saves_power: power == Power::Battery,
            })
        }
    }

    type Find<'a> = &'a dyn Fn(&CStr) -> Option<Function>;

    impl Detailed {
        fn find(find: Find<'_>) -> Option<Self> {
            unsafe {
                let set = |name| Some(transmute::<Function, SetWork>(find(name)?));
                let create = find(c"AWorkDuration_create")?;
                let free = find(c"AWorkDuration_release")?;
                let report = find(c"APerformanceHint_reportActualWorkDuration2")?;
                Some(Self {
                    start: set(c"AWorkDuration_setWorkPeriodStartTimestampNanos")?,
                    total: set(c"AWorkDuration_setActualTotalDurationNanos")?,
                    cpu: set(c"AWorkDuration_setActualCpuDurationNanos")?,
                    gpu: set(c"AWorkDuration_setActualGpuDurationNanos")?,
                    report: transmute::<Function, ReportWork>(report),
                    free: transmute::<Function, Close>(free),
                    work: NonNull::new(transmute::<Function, CreateWork>(create)())?,
                })
            }
        }
    }

    impl Drop for Detailed {
        fn drop(&mut self) {
            unsafe { (self.free)(self.work.as_ptr()) };
        }
    }

    impl Warnings {
        fn find(find: Find<'_>) -> Option<Self> {
            let warn = |name| Some(unsafe { transmute::<Function, Warn>(find(name)?) });
            Some(Self {
                increase: warn(c"APerformanceHint_notifyWorkloadIncrease")?,
                spike: warn(c"APerformanceHint_notifyWorkloadSpike")?,
                reset: warn(c"APerformanceHint_notifyWorkloadReset")?,
            })
        }
    }

    impl Android {
        fn close_once(&mut self) {
            if let Some(session) = self.session.take() {
                unsafe { (self.close)(session.as_ptr()) };
            }
        }

        fn refused(&mut self, reason: &str, code: i32) -> bool {
            failure(reason, code);
            self.failures = self.failures.saturating_add(1);
            if self.failures >= 3 {
                self.disabled = true;
                self.close_once();
                self.detailed = None;
                tell!("adpf_disabled", reason = reason);
            }
            false
        }
    }

    impl System for Android {
        fn follow(&mut self, threads: &[i32], target: Nanos) -> bool {
            if self.disabled {
                return false;
            }
            if target <= 0 {
                return self.refused("invalid_target", 0);
            }
            if threads.is_empty()
                || threads
                    .iter()
                    .any(|&tid| tid <= 0 || unsafe { (self.check)(tid as usize) } != 1)
            {
                self.close_once();
                return self.refused("invalid_tid", 0);
            }
            let (first, count) = (threads.as_ptr(), threads.len());
            unsafe {
                if let Some(session) = self.session {
                    let status = (self.follow)(session.as_ptr(), first, count);
                    if status != 0 {
                        self.close_once();
                        return self.refused("threads_refused", status);
                    }
                    self.aim(target);
                    return !self.disabled;
                }
                let new = (self.create)(self.manager.as_ptr(), first, count, target);
                let Some(new) = NonNull::new(new) else {
                    return self.refused("creation_refused", 0);
                };
                if let (true, Some(prefer)) = (self.saves_power, self.prefer_efficiency) {
                    prefer(new.as_ptr(), true);
                }
                self.session = Some(new);
                self.failures = 0;
            }
            true
        }

        fn aim(&mut self, target: Nanos) {
            if let Some(session) = self.session {
                let status = unsafe { (self.aim)(session.as_ptr(), target) };
                if status != 0 {
                    failure("target_refused", status);
                }
            }
        }

        fn report(&mut self, work: &Work) {
            let Some(session) = self.session else {
                return;
            };
            if work.cpu <= 0 || work.total <= 0 {
                return;
            }
            if let Some(detail) = &self.detailed {
                let status = unsafe {
                    let ptr = detail.work.as_ptr();
                    (detail.start)(ptr, work.start);
                    (detail.total)(ptr, work.total);
                    (detail.cpu)(ptr, work.cpu);
                    (detail.gpu)(ptr, work.gpu.unwrap_or(0));
                    (detail.report)(session.as_ptr(), ptr)
                };
                if status == 0 {
                    self.failures = 0;
                    return;
                }
                failure("detailed_report_refused", status);
                self.detailed = None;
            }
            let status = unsafe { (self.report)(session.as_ptr(), work.cpu) };
            if status != 0 {
                self.refused("report_refused", status);
            } else {
                self.failures = 0;
            }
        }

        fn warn(&mut self, change: Change) {
            let (Some(session), Some(warnings)) = (self.session, &self.warnings) else {
                return;
            };
            let (warn, gpu, name) = match change {
                Change::More => (warnings.increase, true, c"directec-more"),
                Change::Once => (warnings.spike, false, c"directec-shaders"),
                Change::Other => (warnings.reset, true, c"directec-scene"),
            };
            let status = unsafe { warn(session.as_ptr(), true, gpu, name.as_ptr()) };
            if status != 0 {
                failure("warning_refused", status);
                if status != libc::EBUSY {
                    self.warnings = None;
                }
            }
        }
    }

    impl Drop for Android {
        fn drop(&mut self) {
            self.close_once();
        }
    }

    #[cfg(all(test, directec_guest))]
    mod tests {
        use super::*;
        use std::cell::RefCell;

        thread_local! {
            static EVENTS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
        }
        fn event(s: &'static str) {
            EVENTS.with(|v| v.borrow_mut().push(s));
        }
        fn take() -> Vec<&'static str> {
            EVENTS.with(|v| v.take())
        }
        pub(super) unsafe extern "C" fn check(id: usize) -> usize {
            usize::from(matches!(id, 41 | 42))
        }
        unsafe extern "C" fn manager() -> *mut c_void {
            NonNull::<u8>::dangling().as_ptr().cast()
        }
        unsafe extern "C" fn create(
            _: *mut c_void,
            _: *const i32,
            _: usize,
            _: i64,
        ) -> *mut c_void {
            event("create");
            NonNull::<u8>::dangling().as_ptr().cast()
        }
        unsafe extern "C" fn follow(_: *mut c_void, _: *const i32, _: usize) -> i32 {
            event("follow");
            0
        }
        unsafe extern "C" fn aim(_: *mut c_void, _: i64) -> i32 {
            event("aim");
            0
        }
        unsafe extern "C" fn cpu(_: *mut c_void, _: i64) -> i32 {
            event("cpu");
            0
        }
        unsafe extern "C" fn close(_: *mut c_void) {
            event("close");
        }
        unsafe extern "C" fn free(_: *mut c_void) {
            event("free");
        }
        unsafe extern "C" fn field(_: *mut c_void, _: i64) {
            event("set");
        }
        unsafe extern "C" fn detailed(_: *mut c_void, _: *mut c_void) -> i32 {
            event("detail");
            0
        }
        unsafe extern "C" fn refused(_: *mut c_void, _: *mut c_void) -> i32 {
            event("refused");
            22
        }
        unsafe extern "C" fn warn(_: *mut c_void, _: bool, _: bool, _: *const c_char) -> i32 {
            event("warn");
            0
        }

        pub(super) fn fake(symbol: &CStr, api: u8) -> Option<Function> {
            let code = match symbol.to_bytes() {
                b"APerformanceHint_getManager" => manager as *const (),
                b"APerformanceHint_createSession" => create as *const (),
                b"APerformanceHint_setThreads" => follow as *const (),
                b"APerformanceHint_updateTargetWorkDuration" => aim as *const (),
                b"APerformanceHint_reportActualWorkDuration" => cpu as *const (),
                b"APerformanceHint_closeSession" => close as *const (),
                b"AWorkDuration_create" if api >= 35 => manager as *const (),
                b"AWorkDuration_release" if api >= 35 => free as *const (),
                b"APerformanceHint_reportActualWorkDuration2" if api >= 35 => detailed as *const (),
                s if api >= 35 && s.starts_with(b"AWorkDuration_set") => field as *const (),
                s if api >= 36 && s.starts_with(b"APerformanceHint_notify") => warn as *const (),
                _ => return None,
            };
            NonNull::new(code as *mut c_void)
        }

        const WORK: Work = Work {
            start: 5,
            total: 14,
            cpu: 8,
            gpu: Some(6),
        };

        #[test]
        fn rate_limited_hints_can_be_sent_again() {
            unsafe extern "C" fn busy(_: *mut c_void, _: bool, _: bool, _: *const c_char) -> i32 {
                libc::EBUSY
            }
            let mut hints = open_with(Power::Balanced, &|name| fake(name, 36), check).unwrap();
            assert!(hints.follow(&[41], 16));
            hints.warnings.as_mut().unwrap().spike = busy;
            hints.warn(Change::Once);
            hints.warn(Change::More);
            drop(hints);
            assert_eq!(take(), ["create", "warn", "close", "free"]);
        }

        #[test]
        fn guest_manager_uses_the_same_session_and_closes_once() {
            for api in 34..=36 {
                TEST_API.set(Some(api));
                let mut hints = super::super::open(Power::Performance).expect("guest ADPF");
                TEST_API.set(None);
                assert!(hints.follow(&[41], 16));
                assert!(hints.follow(&[41, 42], 17));
                hints.report(&WORK);
                hints.warn(Change::More);
                drop(hints);
                let mut expected = vec!["create", "follow", "aim"];
                if api == 34 {
                    expected.push("cpu");
                } else {
                    expected.extend(["set", "set", "set", "set", "detail"]);
                }
                if api == 36 {
                    expected.push("warn");
                }
                expected.push("close");
                if api >= 35 {
                    expected.push("free");
                }
                assert_eq!(take(), expected);
            }
        }

        #[test]
        fn falling_back_releases_the_structure_once_and_rejects_foreign_threads() {
            assert!(open_with(Power::Balanced, &|_| None, check).is_none());
            let mut hints = open_with(Power::Balanced, &|name| fake(name, 35), check).unwrap();
            assert!(hints.follow(&[41], 16));
            hints.detailed.as_mut().unwrap().report = refused;
            hints.report(&WORK);
            hints.report(&WORK);
            assert!(!hints.follow(&[777], 16));
            drop(hints);
            assert_eq!(
                take(),
                ["create", "set", "set", "set", "set", "refused", "free", "cpu", "cpu", "close"]
            );
        }

        #[test]
        fn repeated_refusal_disables_a_session_without_double_close() {
            unsafe extern "C" fn no_report(_: *mut c_void, _: i64) -> i32 {
                22
            }
            unsafe extern "C" fn no_threads(_: *mut c_void, _: *const i32, _: usize) -> i32 {
                22
            }
            unsafe extern "C" fn no_session(
                _: *mut c_void,
                _: *const i32,
                _: usize,
                _: i64,
            ) -> *mut c_void {
                std::ptr::null_mut()
            }
            unsafe extern "C" fn no_manager() -> *mut c_void {
                std::ptr::null_mut()
            }
            let missing_manager = |name: &CStr| {
                if name == c"APerformanceHint_getManager" {
                    NonNull::new(no_manager as *const () as *mut c_void)
                } else {
                    fake(name, 34)
                }
            };
            assert!(open_with(Power::Balanced, &missing_manager, check).is_none());
            let mut hints = open_with(Power::Balanced, &|name| fake(name, 34), check).unwrap();
            hints.create = no_session;
            assert!(!hints.follow(&[41], 16));
            hints.create = create;
            assert!(hints.follow(&[41], 16));
            hints.follow = no_threads;
            assert!(!hints.follow(&[42], 16));
            assert!(hints.session.is_none());
            assert!(hints.follow(&[42], 16));
            hints.report = no_report;
            for _ in 0..4 {
                hints.report(&WORK);
            }
            assert!(hints.disabled);
            drop(hints);
            assert_eq!(take(), ["create", "close", "create", "close"]);
        }
    }
}

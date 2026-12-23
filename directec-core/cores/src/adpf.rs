// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The performance hints of Android, after `android/performance_hint.h` of the NDK.
//!
//! Every function is looked up when the game runs. They came one after the other: sessions
//! whose threads can change with Android 14, telling the processor from the graphics processor
//! with 15, and warning before the work changes with 16. Nothing is done before Android 14.

#[cfg(not(target_os = "android"))]
pub use nothing::open;

#[cfg(not(target_os = "android"))]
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
        None
    }
}

#[cfg(target_os = "android")]
pub use android::open;

#[cfg(target_os = "android")]
mod android {
    use crate::nano::{Change, Nanos, System, Work};
    use crate::Power;
    use std::ffi::{c_char, c_int, c_void, CStr};
    use std::mem::transmute;
    use std::ptr::NonNull;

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

    /// Android 15.
    struct Detailed {
        work: NonNull<c_void>,
        free: Close,
        start: SetWork,
        total: SetWork,
        cpu: SetWork,
        gpu: SetWork,
        report: ReportWork,
    }

    /// Android 16.
    struct Warnings {
        increase: Warn,
        spike: Warn,
        reset: Warn,
    }

    pub struct Android {
        manager: NonNull<c_void>,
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

    pub fn open(power: Power) -> Option<Android> {
        // SAFETY: a library of the system, never closed.
        let library = unsafe { libc::dlopen(c"libandroid.so".as_ptr(), libc::RTLD_NOW) };
        let library = NonNull::new(library)?;
        let find = |name: &CStr| {
            // SAFETY: the library stays open.
            NonNull::new(unsafe { libc::dlsym(library.as_ptr(), name.as_ptr()) })
        };
        // SAFETY: each function has the type that the NDK declares.
        unsafe {
            let manager = find(c"APerformanceHint_getManager")?;
            let manager = transmute::<Function, GetManager>(manager);
            let create = find(c"APerformanceHint_createSession")?;
            let aim = find(c"APerformanceHint_updateTargetWorkDuration")?;
            let report = find(c"APerformanceHint_reportActualWorkDuration")?;
            let close = find(c"APerformanceHint_closeSession")?;
            let follow = find(c"APerformanceHint_setThreads")?;
            let prefer = find(c"APerformanceHint_setPreferPowerEfficiency");
            Some(Android {
                create: transmute::<Function, Create>(create),
                aim: transmute::<Function, Tell>(aim),
                report: transmute::<Function, Tell>(report),
                close: transmute::<Function, Close>(close),
                follow: transmute::<Function, Follow>(follow),
                prefer_efficiency: prefer.map(|function| transmute::<Function, Prefer>(function)),
                detailed: Detailed::find(&find),
                warnings: Warnings::find(&find),
                manager: NonNull::new(manager())?,
                session: None,
                saves_power: power == Power::Battery,
            })
        }
    }

    type Find<'a> = &'a dyn Fn(&CStr) -> Option<Function>;

    impl Detailed {
        fn find(find: Find<'_>) -> Option<Self> {
            // SAFETY: each function has the type that the NDK declares.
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
            // SAFETY: created by `find`, and not used after this call.
            unsafe { (self.free)(self.work.as_ptr()) };
        }
    }

    impl Warnings {
        fn find(find: Find<'_>) -> Option<Self> {
            // SAFETY: each function has the type that the NDK declares.
            let warn = |name| Some(unsafe { transmute::<Function, Warn>(find(name)?) });
            Some(Self {
                increase: warn(c"APerformanceHint_notifyWorkloadIncrease")?,
                spike: warn(c"APerformanceHint_notifyWorkloadSpike")?,
                reset: warn(c"APerformanceHint_notifyWorkloadReset")?,
            })
        }
    }

    impl System for Android {
        fn follow(&mut self, threads: &[i32], target: Nanos) -> bool {
            let (first, count) = (threads.as_ptr(), threads.len());
            // SAFETY: the session is open and the threads are `count` numbers.
            unsafe {
                if let Some(session) = self.session {
                    if (self.follow)(session.as_ptr(), first, count) != 0 {
                        return false;
                    }
                    self.aim(target);
                    return true;
                }
                let new = (self.create)(self.manager.as_ptr(), first, count, target);
                let Some(new) = NonNull::new(new) else {
                    return false;
                };
                if let (true, Some(prefer)) = (self.saves_power, self.prefer_efficiency) {
                    prefer(new.as_ptr(), true);
                }
                self.session = Some(new);
            }
            true
        }

        fn aim(&mut self, target: Nanos) {
            if let Some(session) = self.session {
                // SAFETY: the session is open.
                unsafe { (self.aim)(session.as_ptr(), target) };
            }
        }

        fn report(&mut self, work: &Work) {
            let Some(session) = self.session else {
                return;
            };
            // SAFETY: the session is open, and the structure lives as long as `detailed`.
            unsafe {
                let Some(detailed) = &self.detailed else {
                    (self.report)(session.as_ptr(), work.cpu);
                    return;
                };
                let structure = detailed.work.as_ptr();
                (detailed.start)(structure, work.start);
                (detailed.total)(structure, work.total);
                (detailed.cpu)(structure, work.cpu);
                // By specification, 0 is a duration that was not measured.
                (detailed.gpu)(structure, work.gpu.unwrap_or(0));
                (detailed.report)(session.as_ptr(), structure);
            }
        }

        fn warn(&mut self, change: Change) {
            let (Some(session), Some(warnings)) = (self.session, &self.warnings) else {
                return;
            };
            let (warn, gpu, name) = match change {
                Change::More => (warnings.increase, true, c"directec-more"),
                // Shaders are compiled by the processor alone.
                Change::Once => (warnings.spike, false, c"directec-shaders"),
                Change::Other => (warnings.reset, true, c"directec-scene"),
            };
            // SAFETY: the session is open and the name ends with a zero.
            unsafe { warn(session.as_ptr(), true, gpu, name.as_ptr()) };
        }
    }

    impl Drop for Android {
        fn drop(&mut self) {
            if let Some(session) = self.session.take() {
                // SAFETY: the session is open, and not used after this call.
                unsafe { (self.close)(session.as_ptr()) };
            }
        }
    }
}

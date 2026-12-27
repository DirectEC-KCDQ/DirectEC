// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[cfg(target_os = "android")]
pub fn status() -> i32 {
    use std::ffi::c_void;

    #[link(name = "android")]
    extern "C" {
        fn AThermal_acquireManager() -> *mut c_void;
        fn AThermal_releaseManager(manager: *mut c_void);
        fn AThermal_getCurrentThermalStatus(manager: *mut c_void) -> i32;
    }

    unsafe {
        let manager = AThermal_acquireManager();
        if manager.is_null() {
            return 0;
        }
        let status = AThermal_getCurrentThermalStatus(manager);
        AThermal_releaseManager(manager);
        status.max(0)
    }
}

#[cfg(all(directec_guest, not(target_os = "android")))]
pub fn status() -> i32 {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    type Acquire = unsafe extern "C" fn() -> *mut c_void;
    type Release = unsafe extern "C" fn(*mut c_void);
    type Status = unsafe extern "C" fn(*mut c_void) -> i32;
    static API: OnceLock<Option<(Acquire, Release, Status)>> = OnceLock::new();
    let Some((acquire, release, status)) = API.get_or_init(|| unsafe {
        let find = directec_passage::android_function;
        let a = find(c"AThermal_acquireManager");
        let r = find(c"AThermal_releaseManager");
        let s = find(c"AThermal_getCurrentThermalStatus");
        if a.is_null() || r.is_null() || s.is_null() {
            return None;
        }
        Some((
            std::mem::transmute::<*mut c_void, Acquire>(a),
            std::mem::transmute::<*mut c_void, Release>(r),
            std::mem::transmute::<*mut c_void, Status>(s),
        ))
    }) else {
        return 0;
    };
    unsafe {
        let manager = acquire();
        if manager.is_null() {
            return 0;
        }
        let value = status(manager);
        release(manager);
        value.max(0)
    }
}

#[cfg(not(any(target_os = "android", directec_guest)))]
pub fn status() -> i32 {
    0
}

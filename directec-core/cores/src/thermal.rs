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

#[cfg(not(target_os = "android"))]
pub fn status() -> i32 {
    0
}

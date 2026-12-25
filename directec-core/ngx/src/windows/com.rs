// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use core::ffi::c_void;
use core::ptr;

pub type Raw = *mut c_void;

pub type Outcome = i32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

macro_rules! call {
    ($object:expr, $index:literal, fn($($kind:ty),* $(,)?) $(-> $result:ty)?, $($value:expr),* $(,)?) => {{
        let object: *mut core::ffi::c_void = $object;
        let table = *object.cast::<*const *const core::ffi::c_void>();
        let function: unsafe extern "system" fn(*mut core::ffi::c_void $(, $kind)*) $(-> $result)? =
            core::mem::transmute(*table.add($index));
        function(object $(, $value)*)
    }};
}
pub(crate) use call;

pub struct Own(Raw);

impl Own {
    pub fn raw(&self) -> Raw {
        self.0
    }

    pub fn again(&self) -> Self {
        unsafe { call!(self.0, 1, fn() -> u32,) };
        Self(self.0)
    }

    pub unsafe fn made(make: impl FnOnce(*mut Raw) -> Outcome) -> Result<Self, Outcome> {
        let mut object = ptr::null_mut();
        let outcome = make(&mut object);
        if outcome < 0 || object.is_null() {
            return Err(if outcome < 0 { outcome } else { -1 });
        }
        Ok(Self(object))
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        unsafe { call!(self.0, 2, fn() -> u32,) };
    }
}

pub fn readable(format: u32) -> u32 {
    match format {
        1 => 2,
        9 => 10,
        15 => 16,
        19..=21 => 21,
        23 => 24,
        27 => 28,
        33 => 34,
        39 | 40 => 41,
        44..=46 => 46,
        53 | 55 => 56,
        90 => 87,
        other => other,
    }
}

pub fn writable(format: u32) -> u32 {
    match readable(format) {
        29 => 28,
        91 => 87,
        other => other,
    }
}

pub const RGBA16_FLOAT: u32 = 10;
pub const R32_UINT: u32 = 42;

pub static CONVERT: &[u8] = include_bytes!("../../shaders/convert.dxbc");
pub static UPSCALE: &[u8] = include_bytes!("../../shaders/upscale.dxbc");

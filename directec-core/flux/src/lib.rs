// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[cfg(unix)]
mod series;
#[cfg(unix)]
mod stream;
#[cfg(unix)]
pub mod watch;

#[cfg(unix)]
pub use series::{Meter, Series};
#[cfg(unix)]
pub use stream::{close, is_on, join, join_from_environment, open, path, Value};

pub const VARIABLE: &str = "DIRECTEC_FLUX";

#[macro_export]
macro_rules! tell {
    ($kind:literal $(, $name:ident = $value:expr)* $(,)?) => {
        if $crate::is_on() {
            $crate::__tell($kind, &[$((stringify!($name), $crate::Value::from($value))),*]);
        }
    };
}

#[cfg(unix)]
#[doc(hidden)]
pub use stream::tell as __tell;

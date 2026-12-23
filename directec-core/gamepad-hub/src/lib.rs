// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Hands the controllers of Android to Windows programs.
//!
//! Applications cannot let other programs read `/dev/input`. The application
//! receives the events, and forwards them over a socket to the library Wine
//! loads as SDL. Vibrations take the opposite way.

#[cfg(unix)]
mod hub;
mod protocol;

#[cfg(unix)]
pub use hub::Hub;
pub use protocol::{axis, button, Pad, Rumble, Update, MAX_MESSAGE, SLOTS, SOCKET};

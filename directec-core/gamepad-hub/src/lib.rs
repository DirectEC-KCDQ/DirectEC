// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

#[cfg(unix)]
mod hub;
mod pace;
mod protocol;

#[cfg(unix)]
pub use hub::Hub;
pub use pace::Pace;
pub use protocol::{axis, button, Pad, Rumble, Update, MAX_MESSAGE, SLOTS, SOCKET};

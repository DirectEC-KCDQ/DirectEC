// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#[cfg(unix)]
mod hub;
mod pace;
mod protocol;

#[cfg(unix)]
pub use hub::Hub;
pub use pace::Pace;
pub use protocol::{axis, button, Pad, Rumble, Update, MAX_MESSAGE, SLOTS, SOCKET};

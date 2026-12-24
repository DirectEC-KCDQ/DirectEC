// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

const _: &str = include_str!("../protocol/directec-buffer-v1.xml");
const _: &str = include_str!("../protocol/directec-window-v1.xml");

#[cfg(all(unix, feature = "client"))]
#[allow(clippy::all, clippy::undocumented_unsafe_blocks, missing_docs)]
pub mod client {
    use wayland_client;
    use wayland_client::protocol::*;

    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocol/directec-buffer-v1.xml");
    }
    use self::__interfaces::*;

    wayland_scanner::generate_client_code!("protocol/directec-buffer-v1.xml");
}

#[cfg(all(unix, feature = "server"))]
#[allow(clippy::all, clippy::undocumented_unsafe_blocks, missing_docs)]
pub mod server {
    use wayland_server;
    use wayland_server::protocol::*;

    pub mod __interfaces {
        use wayland_server::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocol/directec-buffer-v1.xml");
    }
    use self::__interfaces::*;

    wayland_scanner::generate_server_code!("protocol/directec-buffer-v1.xml");
}

pub mod window {
    #[cfg(all(unix, feature = "client"))]
    #[allow(clippy::all, clippy::undocumented_unsafe_blocks, missing_docs)]
    pub mod client {
        use wayland_client;
        use wayland_client::protocol::*;

        pub mod __interfaces {
            use wayland_client::protocol::__interfaces::*;
            wayland_scanner::generate_interfaces!("protocol/directec-window-v1.xml");
        }
        use self::__interfaces::*;

        wayland_scanner::generate_client_code!("protocol/directec-window-v1.xml");
    }

    #[cfg(all(unix, feature = "server"))]
    #[allow(clippy::all, clippy::undocumented_unsafe_blocks, missing_docs)]
    pub mod server {
        use wayland_server;
        use wayland_server::protocol::*;

        pub mod __interfaces {
            use wayland_server::protocol::__interfaces::*;
            wayland_scanner::generate_interfaces!("protocol/directec-window-v1.xml");
        }
        use self::__interfaces::*;

        wayland_scanner::generate_server_code!("protocol/directec-window-v1.xml");
    }
}

const NANOSECONDS: u64 = 1_000_000_000;

pub fn split_time(time: u64) -> (u32, u32, u32) {
    let seconds = time / NANOSECONDS;
    (
        (seconds >> 32) as u32,
        seconds as u32,
        (time % NANOSECONDS) as u32,
    )
}

pub fn join_time(seconds_high: u32, seconds_low: u32, nanoseconds: u32) -> Option<u64> {
    let seconds = u64::from(seconds_high) << 32 | u64::from(seconds_low);
    if u64::from(nanoseconds) >= NANOSECONDS {
        return None;
    }
    seconds
        .checked_mul(NANOSECONDS)?
        .checked_add(nanoseconds.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_round_trip() {
        for time in [
            0,
            1,
            NANOSECONDS - 1,
            NANOSECONDS,
            5_000_000_123_456,
            u64::MAX,
        ] {
            let (high, low, nanoseconds) = split_time(time);
            assert_eq!(join_time(high, low, nanoseconds), Some(time));
        }
    }

    #[test]
    fn impossible_times_are_refused() {
        assert_eq!(join_time(0, 1, 1_000_000_000), None);
        assert_eq!(join_time(u32::MAX, 0, 0), None);
    }

    #[cfg(all(unix, feature = "server"))]
    #[test]
    fn the_server_side_is_generated() {
        use wayland_server::Resource;
        let manager = server::directec_buffer_manager_v1::DirectecBufferManagerV1::interface();
        assert_eq!(
            (manager.name, manager.version),
            ("directec_buffer_manager_v1", 4)
        );
    }

    #[cfg(all(unix, feature = "client"))]
    #[test]
    fn the_client_side_is_generated() {
        use wayland_client::Proxy;
        let sync = client::directec_surface_sync_v1::DirectecSurfaceSyncV1::interface();
        assert_eq!(
            (sync.name, sync.events.len()),
            ("directec_surface_sync_v1", 4)
        );
    }
}

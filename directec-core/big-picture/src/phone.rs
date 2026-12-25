// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::proto as p;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Battery {
    pub level: Option<u8>,
    pub is_plugged: bool,
    pub is_charging: bool,
    pub is_full: bool,
    pub seconds: Option<u32>,
}

impl Battery {
    pub(crate) fn state(&self) -> Value {
        const ON_BATTERY: u8 = 1;
        const PLUGGED: u8 = 2;
        const PLUGGED_SLOW: u8 = 3;
        const EMPTIES: u8 = 1;
        const FILLS: u8 = 2;
        const FULL: u8 = 3;
        let power = match (self.is_plugged, self.is_charging || self.is_full) {
            (false, _) => ON_BATTERY,
            (true, true) => PLUGGED,
            (true, false) => PLUGGED_SLOW,
        };
        let battery = match (self.is_full, self.is_charging) {
            (true, _) => FULL,
            (_, true) => FILLS,
            _ => EMPTIES,
        };
        json!({
            "bHasBattery": self.level.is_some(),
            "eACState": power,
            "eBatteryState": battery,
            "flLevel": f64::from(self.level.unwrap_or(100).min(100)) / 100.0,
            "nSecondsRemaining": self.seconds.unwrap_or(0),
            "bShutdownRequested": false,
            "bNotificationToastEnabled": false,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Link {
    #[default]
    None,
    Wifi,
    Cable,
    Mobile,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Network {
    pub link: Link,
    pub is_online: bool,
    pub is_connecting: bool,
    pub strength: u8,
    pub name: String,
    pub has_wifi: bool,
}

impl Network {
    pub(crate) fn devices(&self) -> p::Network {
        const WIRED: i32 = 1;
        const WIRELESS: i32 = 2;
        const GONE: i32 = 0;
        const CUT: i32 = 2;
        const CONNECTING: i32 = 4;
        const CONNECTED: i32 = 5;
        let state = match (self.link, self.is_connecting) {
            (Link::None, false) => CUT,
            (Link::None, true) => CONNECTING,
            _ => CONNECTED,
        };
        let is_used = state == CONNECTED;
        let address = |is_mine: bool| {
            Some(p::NetworkAddress {
                is_default: Some(is_used && is_mine),
                is_enabled: Some(is_used && is_mine),
            })
        };
        let cable = p::NetworkDevice {
            id: Some(1),
            kind: Some(WIRED),
            state: Some(if self.link == Link::Cable {
                state
            } else {
                GONE
            }),
            address: address(self.link == Link::Cable),
            wired: Some(p::Wired {
                has_cable: Some(self.link == Link::Cable),
                name: Some(self.name.clone()),
            }),
            wireless: None,
        };
        let is_wireless = self.link != Link::Cable;
        let radio = p::NetworkDevice {
            id: Some(2),
            kind: Some(WIRELESS),
            state: Some(if is_wireless { state } else { CUT }),
            address: address(is_wireless),
            wired: None,
            wireless: Some(p::Wireless {
                points: (is_wireless && state != CUT)
                    .then(|| p::AccessPoint {
                        id: Some(1),
                        strength: Some(i32::from(self.strength.min(4))),
                        name: Some(self.name.clone()),
                        is_active: Some(true),
                        is_known: Some(true),
                    })
                    .into_iter()
                    .collect(),
            }),
        };
        p::Network {
            devices: vec![cable, radio],
            has_wifi: Some(self.has_wifi || self.link == Link::Mobile),
        }
    }

    pub(crate) fn test(&self) -> Value {
        const UNKNOWN: u8 = 0;
        const REACHED: u8 = 1;
        const NO_NETWORK: u8 = 6;
        let result = match (self.link, self.is_online) {
            (Link::None, _) => NO_NETWORK,
            (_, true) => REACHED,
            _ => UNKNOWN,
        };
        json!({ "eConnectivityTestResult": result, "eFakeState": 0, "bChecking": false })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Pad {
    pub slot: u32,
    pub vendor: u16,
    pub product: u16,
    pub name: String,
    pub battery: Option<u8>,
    pub is_charging: bool,
    pub is_bluetooth: bool,
    pub trembles: bool,
}

mod kind {
    pub const UNKNOWN: u32 = 30;
    pub const XBOX_360: u32 = 31;
    pub const XBOX_ONE: u32 = 32;
    pub const PLAYSTATION_3: u32 = 33;
    pub const PLAYSTATION_4: u32 = 34;
    pub const SWITCH_PRO: u32 = 38;
    pub const PLAYSTATION_5: u32 = 45;
    pub const XBOX_ELITE: u32 = 46;
    pub const DUALSENSE_EDGE: u32 = 48;
}

impl Pad {
    fn kind(&self) -> u32 {
        const MICROSOFT: u16 = 0x045E;
        const SONY: u16 = 0x054C;
        const NINTENDO: u16 = 0x057E;
        match (self.vendor, self.product) {
            (MICROSOFT, 0x028E | 0x028F | 0x0291 | 0x0719 | 0x02A1) => kind::XBOX_360,
            (MICROSOFT, 0x02E3 | 0x0B00 | 0x0B05 | 0x0B22) => kind::XBOX_ELITE,
            (MICROSOFT, _) => kind::XBOX_ONE,
            (SONY, 0x0268) => kind::PLAYSTATION_3,
            (SONY, 0x0DF2) => kind::DUALSENSE_EDGE,
            (SONY, 0x0CE6) => kind::PLAYSTATION_5,
            (SONY, _) => kind::PLAYSTATION_4,
            (NINTENDO, _) => kind::SWITCH_PRO,
            (0, 0) => kind::UNKNOWN,
            _ => kind::XBOX_360,
        }
    }

    pub(crate) fn controller(&self) -> p::Controller {
        const RUMBLE: u64 = 1 << 5;
        let kind = self.kind();
        p::Controller {
            index: Some(self.slot),
            is_ready: Some(true),
            kind: Some(kind),
            style: Some(0),
            xinput: i32::try_from(self.slot).ok(),
            vendor: Some(self.vendor.into()),
            product: Some(self.product.into()),
            capabilities: Some(if self.trembles { RUMBLE } else { 0 }),
            serial: Some(format!("{:04x}-{:04x}", self.vendor, self.product)),
            name: Some(self.name.clone()),
            is_bluetooth: Some(self.is_bluetooth),
            battery: self.battery.map(u32::from),
            is_charging: Some(self.is_charging),
            trembles: Some(self.trembles),
            is_nintendo: Some(kind == self::kind::SWITCH_PRO),
        }
    }
}

const BUTTONS: [(u32, u32); 15] = [
    (0, 0),
    (1, 1),
    (2, 2),
    (3, 3),
    (4, 35),
    (5, 34),
    (6, 36),
    (7, 25),
    (8, 41),
    (9, 30),
    (10, 31),
    (11, UP),
    (12, DOWN),
    (13, LEFT),
    (14, RIGHT),
];
const UP: u32 = 20;
const DOWN: u32 = 21;
const LEFT: u32 = 22;
const RIGHT: u32 = 23;
const LEFT_TRIGGER: u32 = 28;
const RIGHT_TRIGGER: u32 = 29;
pub(crate) const GUIDE: u32 = 34;

pub(crate) fn is_direction(button: u32) -> bool {
    (UP..=RIGHT).contains(&button)
}

const PRESSED: i16 = 18_000;
const RELEASED: i16 = 13_000;

#[derive(Debug, Clone, Default)]
pub(crate) struct Held(Vec<u32>);

impl Held {
    pub(crate) fn change(&mut self, buttons: u32, axes: &[i16; 6]) -> Vec<(u32, bool)> {
        let mut now: Vec<u32> = (BUTTONS.iter())
            .filter(|(bit, _)| buttons >> bit & 1 == 1)
            .map(|(_, button)| *button)
            .collect();
        let courses = [
            (UP, axes[1].saturating_neg()),
            (DOWN, axes[1]),
            (LEFT, axes[0].saturating_neg()),
            (RIGHT, axes[0]),
            (LEFT_TRIGGER, axes[4]),
            (RIGHT_TRIGGER, axes[5]),
        ];
        let longest = axes[0].saturating_abs().max(axes[1].saturating_abs());
        for (button, course) in courses {
            let is_stick = button < LEFT_TRIGGER;
            let least = if self.0.contains(&button) {
                RELEASED
            } else {
                PRESSED
            };
            let is_held = course > least && (!is_stick || course == longest);
            if is_held && !now.contains(&button) {
                now.push(button);
            }
        }
        let gone = self.0.iter().filter(|button| !now.contains(button));
        let new = now.iter().filter(|button| !self.0.contains(button));
        let changes = (gone.map(|button| (*button, false)))
            .chain(new.map(|button| (*button, true)))
            .collect();
        self.0 = now;
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_battery_says_what_happens_to_it() {
        let on_battery = Battery {
            level: Some(64),
            ..Default::default()
        };
        let state = on_battery.state();
        assert_eq!(state["bHasBattery"], true);
        assert_eq!(state["flLevel"], 0.64);
        assert_eq!([&state["eACState"], &state["eBatteryState"]], [1, 1]);
        let plugged = Battery {
            is_plugged: true,
            ..on_battery
        };
        assert_eq!(plugged.state()["eACState"], 3);
        let charging = Battery {
            is_charging: true,
            ..plugged
        };
        let state = charging.state();
        assert_eq!([&state["eACState"], &state["eBatteryState"]], [2, 2]);
        let full = Battery {
            is_full: true,
            ..plugged
        };
        let state = full.state();
        assert_eq!([&state["eACState"], &state["eBatteryState"]], [2, 3]);
        assert_eq!(Battery::default().state()["bHasBattery"], false);
    }

    #[test]
    fn the_network_that_is_used_is_the_one_shown() {
        let wifi = Network {
            link: Link::Wifi,
            is_online: true,
            strength: 9,
            name: "Otter".into(),
            has_wifi: true,
            ..Default::default()
        };
        let devices = wifi.devices().devices;
        assert_eq!(devices[0].state, Some(0));
        assert_eq!(devices[1].state, Some(5));
        let point = &devices[1].wireless.as_ref().unwrap().points[0];
        assert_eq!(point.strength, Some(4));
        assert_eq!(wifi.test()["eConnectivityTestResult"], 1);
        let cable = Network {
            link: Link::Cable,
            ..wifi.clone()
        };
        let devices = cable.devices().devices;
        assert_eq!(devices[0].state, Some(5));
        assert_eq!(devices[0].address.as_ref().unwrap().is_default, Some(true));
        assert!(devices[1].wireless.as_ref().unwrap().points.is_empty());
        let none = Network::default();
        assert_eq!(none.devices().devices[1].state, Some(2));
        assert_eq!(none.test()["eConnectivityTestResult"], 6);
    }

    #[test]
    fn controllers_have_their_own_buttons() {
        let kind = |vendor, product| {
            let pad = Pad {
                vendor,
                product,
                ..Default::default()
            };
            pad.controller().kind
        };
        assert_eq!(kind(0x045E, 0x028E), Some(31));
        assert_eq!(kind(0x045E, 0x0B13), Some(32));
        assert_eq!(kind(0x054C, 0x09CC), Some(34));
        assert_eq!(kind(0x054C, 0x0CE6), Some(45));
        assert_eq!(kind(0x057E, 0x2009), Some(38));
        assert_eq!(kind(0x2DC8, 0x3106), Some(31));
        assert_eq!(kind(0, 0), Some(30));
    }

    #[test]
    fn a_button_is_told_once_when_it_changes() {
        let mut held = Held::default();
        let still = [0; 6];
        assert_eq!(held.change(1, &still), [(0, true)]);
        assert_eq!(held.change(1, &still), []);
        assert_eq!(held.change(1 << 5, &still), [(0, false), (GUIDE, true)]);
        assert_eq!(held.change(0, &still), [(GUIDE, false)]);
    }

    #[test]
    fn a_stick_does_not_tremble_between_two_states() {
        let mut held = Held::default();
        let up = |course: i16| [0, -course, 0, 0, 0, 0];
        assert_eq!(held.change(0, &up(15_000)), []);
        assert_eq!(held.change(0, &up(19_000)), [(UP, true)]);
        assert_eq!(held.change(0, &up(15_000)), []);
        assert_eq!(held.change(0, &up(12_000)), [(UP, false)]);
        assert_eq!(held.change(1 << 11, &up(20_000)), [(UP, true)]);
        assert_eq!(held.change(0, &up(20_000)), []);
        assert_eq!(
            held.change(0, &[25_000, -20_000, 0, 0, 0, 0]),
            [(UP, false), (RIGHT, true)]
        );
        assert_eq!(held.change(0, &[0, i16::MIN, 0, 0, 0, 0])[1], (UP, true));
    }
}

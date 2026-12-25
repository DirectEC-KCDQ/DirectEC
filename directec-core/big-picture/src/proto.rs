// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use prost::Message;

#[derive(Clone, PartialEq, Message)]
pub struct Header {
    #[prost(fixed64, optional, tag = "1")]
    pub steam_id: Option<u64>,
    #[prost(int32, optional, tag = "2")]
    pub session: Option<i32>,
    #[prost(fixed64, optional, tag = "10")]
    pub job: Option<u64>,
    #[prost(fixed64, optional, tag = "11")]
    pub answered_job: Option<u64>,
    #[prost(string, optional, tag = "12")]
    pub method: Option<String>,
    #[prost(int32, optional, tag = "13")]
    pub result: Option<i32>,
    #[prost(string, optional, tag = "14")]
    pub error: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Controllers {
    #[prost(message, repeated, tag = "1")]
    pub controllers: Vec<Controller>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Controller {
    #[prost(uint32, optional, tag = "1")]
    pub index: Option<u32>,
    #[prost(bool, optional, tag = "2")]
    pub is_ready: Option<bool>,
    #[prost(uint32, optional, tag = "3")]
    pub kind: Option<u32>,
    #[prost(uint32, optional, tag = "4")]
    pub style: Option<u32>,
    #[prost(int32, optional, tag = "5")]
    pub xinput: Option<i32>,
    #[prost(uint32, optional, tag = "7")]
    pub vendor: Option<u32>,
    #[prost(uint32, optional, tag = "8")]
    pub product: Option<u32>,
    #[prost(uint64, optional, tag = "9")]
    pub capabilities: Option<u64>,
    #[prost(string, optional, tag = "12")]
    pub serial: Option<String>,
    #[prost(string, optional, tag = "14")]
    pub name: Option<String>,
    #[prost(bool, optional, tag = "16")]
    pub is_bluetooth: Option<bool>,
    #[prost(uint32, optional, tag = "19")]
    pub battery: Option<u32>,
    #[prost(bool, optional, tag = "20")]
    pub is_charging: Option<bool>,
    #[prost(bool, optional, tag = "30")]
    pub trembles: Option<bool>,
    #[prost(bool, optional, tag = "40")]
    pub is_nintendo: Option<bool>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ControllerGone {
    #[prost(uint32, optional, tag = "1")]
    pub index: Option<u32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Named {
    #[prost(string, optional, tag = "1")]
    pub text: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Network {
    #[prost(message, repeated, tag = "1")]
    pub devices: Vec<NetworkDevice>,
    #[prost(bool, optional, tag = "2")]
    pub has_wifi: Option<bool>,
}

#[derive(Clone, PartialEq, Message)]
pub struct NetworkDevice {
    #[prost(uint32, optional, tag = "1")]
    pub id: Option<u32>,
    #[prost(int32, optional, tag = "2")]
    pub kind: Option<i32>,
    #[prost(int32, optional, tag = "3")]
    pub state: Option<i32>,
    #[prost(message, optional, tag = "7")]
    pub address: Option<NetworkAddress>,
    #[prost(message, optional, tag = "9")]
    pub wired: Option<Wired>,
    #[prost(message, optional, tag = "10")]
    pub wireless: Option<Wireless>,
}

#[derive(Clone, PartialEq, Message)]
pub struct NetworkAddress {
    #[prost(bool, optional, tag = "5")]
    pub is_default: Option<bool>,
    #[prost(bool, optional, tag = "6")]
    pub is_enabled: Option<bool>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Wired {
    #[prost(bool, optional, tag = "1")]
    pub has_cable: Option<bool>,
    #[prost(string, optional, tag = "3")]
    pub name: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Wireless {
    #[prost(message, repeated, tag = "1")]
    pub points: Vec<AccessPoint>,
}

#[derive(Clone, PartialEq, Message)]
pub struct AccessPoint {
    #[prost(uint32, optional, tag = "1")]
    pub id: Option<u32>,
    #[prost(int32, optional, tag = "2")]
    pub strength: Option<i32>,
    #[prost(string, optional, tag = "3")]
    pub name: Option<String>,
    #[prost(bool, optional, tag = "4")]
    pub is_active: Option<bool>,
    #[prost(bool, optional, tag = "12")]
    pub is_known: Option<bool>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Overviews {
    #[prost(message, repeated, tag = "1")]
    pub games: Vec<Overview>,
    #[prost(uint32, repeated, packed = "false", tag = "2")]
    pub gone: Vec<u32>,
    #[prost(bool, optional, tag = "3")]
    pub is_everything: Option<bool>,
    #[prost(bool, optional, tag = "4")]
    pub is_over: Option<bool>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Overview {
    #[prost(uint32, optional, tag = "1")]
    pub id: Option<u32>,
    #[prost(string, optional, tag = "2")]
    pub name: Option<String>,
    #[prost(bool, optional, tag = "4")]
    pub is_visible: Option<bool>,
    #[prost(bool, optional, tag = "5")]
    pub is_owned: Option<bool>,
    #[prost(string, optional, tag = "6")]
    pub sorted_as: Option<String>,
    #[prost(int32, optional, tag = "7")]
    pub kind: Option<i32>,
    #[prost(uint32, optional, tag = "13")]
    pub recent: Option<u32>,
    #[prost(uint32, optional, tag = "14")]
    pub last_activity: Option<u32>,
    #[prost(uint32, optional, tag = "16")]
    pub minutes: Option<u32>,
    #[prost(uint32, optional, tag = "17")]
    pub minutes_lately: Option<u32>,
    #[prost(uint32, optional, tag = "18")]
    pub last_played: Option<u32>,
    #[prost(uint32, repeated, packed = "false", tag = "19")]
    pub tags: Vec<u32>,
    #[prost(uint32, repeated, packed = "false", tag = "23")]
    pub categories: Vec<u32>,
    #[prost(uint32, optional, tag = "25")]
    pub released: Option<u32>,
    #[prost(uint32, optional, tag = "26")]
    pub released_on_steam: Option<u32>,
    #[prost(string, optional, tag = "27")]
    pub icon: Option<String>,
    #[prost(int32, optional, tag = "31")]
    pub controllers: Option<i32>,
    #[prost(uint32, optional, tag = "36")]
    pub metacritic: Option<u32>,
    #[prost(uint64, optional, tag = "37")]
    pub size: Option<u64>,
    #[prost(string, optional, tag = "41")]
    pub game_id: Option<String>,
    #[prost(string, optional, tag = "42")]
    pub capsule: Option<String>,
    #[prost(message, repeated, tag = "43")]
    pub places: Vec<Place>,
    #[prost(uint32, optional, tag = "46")]
    pub pictures_changed: Option<u32>,
    #[prost(uint32, optional, tag = "49")]
    pub owner: Option<u32>,
    #[prost(uint32, optional, tag = "53")]
    pub review: Option<u32>,
    #[prost(uint32, optional, tag = "54")]
    pub review_percent: Option<u32>,
    #[prost(uint32, optional, tag = "66")]
    pub bought: Option<u32>,
    #[prost(string, optional, tag = "67")]
    pub header: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Place {
    #[prost(uint64, optional, tag = "1")]
    pub client: Option<u64>,
    #[prost(string, optional, tag = "2")]
    pub name: Option<String>,
    #[prost(int32, optional, tag = "3")]
    pub status: Option<i32>,
    #[prost(uint32, optional, tag = "4")]
    pub percent: Option<u32>,
    #[prost(bool, optional, tag = "6")]
    pub is_installed: Option<bool>,
    #[prost(bool, optional, tag = "10")]
    pub is_available: Option<bool>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Displays {
    #[prost(message, repeated, tag = "1")]
    pub displays: Vec<Display>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Display {
    #[prost(int32, optional, tag = "1")]
    pub id: Option<i32>,
    #[prost(string, optional, tag = "2")]
    pub name: Option<String>,
    #[prost(bool, optional, tag = "4")]
    pub is_primary: Option<bool>,
    #[prost(bool, optional, tag = "5")]
    pub is_enabled: Option<bool>,
    #[prost(bool, optional, tag = "6")]
    pub is_internal: Option<bool>,
}

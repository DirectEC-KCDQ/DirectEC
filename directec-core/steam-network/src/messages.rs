// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use prost::Message;

pub mod kind {
    pub const MULTI: u32 = 1;
    pub const SERVICE_ANSWER: u32 = 147;
    pub const SERVICE_CALL: u32 = 151;
    pub const HEARTBEAT: u32 = 703;
    pub const LOG_OFF: u32 = 706;
    pub const LOG_ON_ANSWER: u32 = 751;
    pub const LOGGED_OFF: u32 = 757;
    pub const LICENSES: u32 = 780;
    pub const DEPOT_KEY: u32 = 5438;
    pub const DEPOT_KEY_ANSWER: u32 = 5439;
    pub const LOG_ON: u32 = 5514;
    pub const PRODUCTS: u32 = 8903;
    pub const PRODUCTS_ANSWER: u32 = 8904;
    pub const PRODUCT_TOKENS: u32 = 8905;
    pub const PRODUCT_TOKENS_ANSWER: u32 = 8906;
    pub const SERVICE_CALL_SIGNED_OUT: u32 = 9804;
    pub const HELLO: u32 = 9805;
}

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
}

#[derive(Clone, PartialEq, Message)]
pub struct Multi {
    #[prost(uint32, optional, tag = "1")]
    pub unzipped_size: Option<u32>,
    #[prost(bytes = "vec", optional, tag = "2")]
    pub body: Option<Vec<u8>>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Hello {
    #[prost(uint32, optional, tag = "1")]
    pub protocol: Option<u32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Address {
    #[prost(fixed32, optional, tag = "1")]
    pub v4: Option<u32>,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct LogOn {
    #[prost(uint32, optional, tag = "1")]
    pub protocol: Option<u32>,
    #[prost(uint32, optional, tag = "3")]
    pub cell: Option<u32>,
    #[prost(uint32, optional, tag = "5")]
    pub package_version: Option<u32>,
    #[prost(string, optional, tag = "6")]
    pub language: Option<String>,
    #[prost(uint32, optional, tag = "7")]
    pub system: Option<u32>,
    #[prost(bool, optional, tag = "8")]
    pub remember: Option<bool>,
    #[prost(message, optional, tag = "11")]
    pub login_id: Option<Address>,
    #[prost(string, optional, tag = "50")]
    pub account: Option<String>,
    #[prost(string, optional, tag = "96")]
    pub machine: Option<String>,
    #[prost(bool, optional, tag = "102")]
    pub knows_rate_limits: Option<bool>,
    #[prost(string, optional, tag = "108")]
    pub token: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct LogOnAnswer {
    #[prost(int32, optional, tag = "1")]
    pub result: Option<i32>,
    #[prost(int32, optional, tag = "3")]
    pub heartbeat: Option<i32>,
    #[prost(uint32, optional, tag = "7")]
    pub cell: Option<u32>,
    #[prost(string, optional, tag = "21")]
    pub country: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct LoggedOff {
    #[prost(int32, optional, tag = "1")]
    pub result: Option<i32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Empty {}

#[derive(Clone, PartialEq, Message)]
pub struct Licenses {
    #[prost(int32, optional, tag = "1")]
    pub result: Option<i32>,
    #[prost(message, repeated, tag = "2")]
    pub licenses: Vec<License>,
}

#[derive(Clone, PartialEq, Message)]
pub struct License {
    #[prost(uint32, optional, tag = "1")]
    pub package: Option<u32>,
    #[prost(fixed32, optional, tag = "2")]
    pub created: Option<u32>,
    #[prost(uint32, optional, tag = "7")]
    pub flags: Option<u32>,
    #[prost(uint32, optional, tag = "12")]
    pub owner: Option<u32>,
    #[prost(uint64, optional, tag = "17")]
    pub token: Option<u64>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Product {
    #[prost(uint32, optional, tag = "1")]
    pub id: Option<u32>,
    #[prost(uint64, optional, tag = "2")]
    pub token: Option<u64>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Products {
    #[prost(message, repeated, tag = "1")]
    pub packages: Vec<Product>,
    #[prost(message, repeated, tag = "2")]
    pub apps: Vec<Product>,
    #[prost(bool, optional, tag = "3")]
    pub is_summary: Option<bool>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ProductAnswer {
    #[prost(uint32, optional, tag = "1")]
    pub id: Option<u32>,
    #[prost(bytes = "vec", optional, tag = "5")]
    pub content: Option<Vec<u8>>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ProductsAnswer {
    #[prost(message, repeated, tag = "1")]
    pub apps: Vec<ProductAnswer>,
    #[prost(message, repeated, tag = "3")]
    pub packages: Vec<ProductAnswer>,
    #[prost(bool, optional, tag = "6")]
    pub has_more: Option<bool>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ProductTokens {
    #[prost(uint32, repeated, packed = "false", tag = "2")]
    pub apps: Vec<u32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ProductTokensAnswer {
    #[prost(message, repeated, tag = "3")]
    pub apps: Vec<Product>,
}

#[derive(Clone, PartialEq, Message)]
pub struct DepotKey {
    #[prost(uint32, optional, tag = "1")]
    pub depot: Option<u32>,
    #[prost(uint32, optional, tag = "2")]
    pub app: Option<u32>,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct DepotKeyAnswer {
    #[prost(int32, optional, tag = "1")]
    pub result: Option<i32>,
    #[prost(bytes = "vec", optional, tag = "3")]
    pub key: Option<Vec<u8>>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Servers {
    #[prost(uint32, optional, tag = "1")]
    pub cell: Option<u32>,
    #[prost(uint32, optional, tag = "2")]
    pub most: Option<u32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ServersAnswer {
    #[prost(message, repeated, tag = "1")]
    pub servers: Vec<ContentServer>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ContentServer {
    #[prost(string, optional, tag = "1")]
    pub kind: Option<String>,
    #[prost(float, optional, tag = "5")]
    pub load: Option<f32>,
    #[prost(bool, optional, tag = "7")]
    pub is_for_china: Option<bool>,
    #[prost(string, optional, tag = "9")]
    pub host: Option<String>,
    #[prost(string, optional, tag = "12")]
    pub https: Option<String>,
    #[prost(uint32, repeated, packed = "false", tag = "13")]
    pub only_for: Vec<u32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ManifestCode {
    #[prost(uint32, optional, tag = "1")]
    pub app: Option<u32>,
    #[prost(uint32, optional, tag = "2")]
    pub depot: Option<u32>,
    #[prost(uint64, optional, tag = "3")]
    pub manifest: Option<u64>,
    #[prost(string, optional, tag = "4")]
    pub branch: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ManifestCodeAnswer {
    #[prost(uint64, optional, tag = "1")]
    pub code: Option<u64>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Device {
    #[prost(string, optional, tag = "1")]
    pub name: Option<String>,
    #[prost(int32, optional, tag = "2")]
    pub platform: Option<i32>,
    #[prost(int32, optional, tag = "3")]
    pub system: Option<i32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct SignInByCode {
    #[prost(string, optional, tag = "1")]
    pub device_name: Option<String>,
    #[prost(int32, optional, tag = "2")]
    pub platform: Option<i32>,
    #[prost(message, optional, tag = "3")]
    pub device: Option<Device>,
    #[prost(string, optional, tag = "4")]
    pub site: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct SignInByCodeAnswer {
    #[prost(uint64, optional, tag = "1")]
    pub client: Option<u64>,
    #[prost(string, optional, tag = "2")]
    pub address: Option<String>,
    #[prost(bytes = "vec", optional, tag = "3")]
    pub request: Option<Vec<u8>>,
    #[prost(float, optional, tag = "4")]
    pub interval: Option<f32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct PasswordKey {
    #[prost(string, optional, tag = "1")]
    pub account: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct PasswordKeyAnswer {
    #[prost(string, optional, tag = "1")]
    pub modulus: Option<String>,
    #[prost(string, optional, tag = "2")]
    pub exponent: Option<String>,
    #[prost(uint64, optional, tag = "3")]
    pub time: Option<u64>,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct SignInByPassword {
    #[prost(string, optional, tag = "1")]
    pub device_name: Option<String>,
    #[prost(string, optional, tag = "2")]
    pub account: Option<String>,
    #[prost(string, optional, tag = "3")]
    pub password: Option<String>,
    #[prost(uint64, optional, tag = "4")]
    pub key_time: Option<u64>,
    #[prost(bool, optional, tag = "5")]
    pub remember: Option<bool>,
    #[prost(int32, optional, tag = "6")]
    pub platform: Option<i32>,
    #[prost(int32, optional, tag = "7")]
    pub persistence: Option<i32>,
    #[prost(string, optional, tag = "8")]
    pub site: Option<String>,
    #[prost(message, optional, tag = "9")]
    pub device: Option<Device>,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct SignInByPasswordAnswer {
    #[prost(uint64, optional, tag = "1")]
    pub client: Option<u64>,
    #[prost(bytes = "vec", optional, tag = "2")]
    pub request: Option<Vec<u8>>,
    #[prost(float, optional, tag = "3")]
    pub interval: Option<f32>,
    #[prost(message, repeated, tag = "4")]
    pub guards: Vec<Confirmation>,
    #[prost(uint64, optional, tag = "5")]
    pub steam_id: Option<u64>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Confirmation {
    #[prost(int32, optional, tag = "1")]
    pub kind: Option<i32>,
    #[prost(string, optional, tag = "2")]
    pub detail: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct GuardCode {
    #[prost(uint64, optional, tag = "1")]
    pub client: Option<u64>,
    #[prost(fixed64, optional, tag = "2")]
    pub steam_id: Option<u64>,
    #[prost(string, optional, tag = "3")]
    pub code: Option<String>,
    #[prost(int32, optional, tag = "4")]
    pub kind: Option<i32>,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct SignInState {
    #[prost(uint64, optional, tag = "1")]
    pub client: Option<u64>,
    #[prost(bytes = "vec", optional, tag = "2")]
    pub request: Option<Vec<u8>>,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct SignInStateAnswer {
    #[prost(uint64, optional, tag = "1")]
    pub new_client: Option<u64>,
    #[prost(string, optional, tag = "2")]
    pub new_address: Option<String>,
    #[prost(string, optional, tag = "3")]
    pub refresh_token: Option<String>,
    #[prost(bool, optional, tag = "5")]
    pub is_seen: Option<bool>,
    #[prost(string, optional, tag = "6")]
    pub account: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Manifest {
    #[prost(message, repeated, tag = "1")]
    pub files: Vec<ManifestFile>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ManifestFile {
    #[prost(string, optional, tag = "1")]
    pub name: Option<String>,
    #[prost(uint64, optional, tag = "2")]
    pub size: Option<u64>,
    #[prost(uint32, optional, tag = "3")]
    pub flags: Option<u32>,
    #[prost(bytes = "vec", optional, tag = "5")]
    pub sha1: Option<Vec<u8>>,
    #[prost(message, repeated, tag = "6")]
    pub chunks: Vec<ManifestChunk>,
    #[prost(string, optional, tag = "7")]
    pub link: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ManifestChunk {
    #[prost(bytes = "vec", optional, tag = "1")]
    pub sha1: Option<Vec<u8>>,
    #[prost(fixed32, optional, tag = "2")]
    pub sum: Option<u32>,
    #[prost(uint64, optional, tag = "3")]
    pub at: Option<u64>,
    #[prost(uint32, optional, tag = "4")]
    pub size: Option<u32>,
    #[prost(uint32, optional, tag = "5")]
    pub packed_size: Option<u32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ManifestDetails {
    #[prost(uint32, optional, tag = "1")]
    pub depot: Option<u32>,
    #[prost(uint64, optional, tag = "2")]
    pub manifest: Option<u64>,
    #[prost(bool, optional, tag = "4")]
    pub has_encrypted_names: Option<bool>,
}

#[derive(Clone, PartialEq, Message)]
pub struct PlayTimes {
    #[prost(message, repeated, tag = "1")]
    pub games: Vec<PlayTime>,
}

#[derive(Clone, PartialEq, Message)]
pub struct PlayTime {
    #[prost(int32, optional, tag = "1")]
    pub id: Option<i32>,
    #[prost(uint32, optional, tag = "2")]
    pub last: Option<u32>,
    #[prost(int32, optional, tag = "3")]
    pub minutes_lately: Option<i32>,
    #[prost(int32, optional, tag = "4")]
    pub minutes: Option<i32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct AccessTokenQuestion {
    #[prost(string, optional, tag = "1")]
    pub refresh_token: Option<String>,
    #[prost(fixed64, optional, tag = "2")]
    pub steam_id: Option<u64>,
}

#[derive(Clone, PartialEq, Message)]
pub struct AccessToken {
    #[prost(string, optional, tag = "1")]
    pub token: Option<String>,
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#![forbid(unsafe_code)]
#![recursion_limit = "256"]

mod addresses;
mod games;
mod host;
mod phone;
mod proto;
mod settings;
mod wire;

pub use games::{Game, LogoPlace, Look, Played, Progress, State as GameState};
pub use host::{Host, Machine, Outbox, Outgoing, Player, Storage, Wish};
pub use phone::{Battery, Link, Network, Pad};
pub use proto::Header;
pub use wire::Letter;

const MISSING: [&str; 11] = [
    "Broadcast",
    "RemotePlay.BCanAcceptInviteForGame",
    "RemotePlay.BCanCreateInviteForGame",
    "RemotePlay.UnlockH264",
    "Screenshots.GetLastScreenshotTaken",
    "SiteLicense",
    "SteamChina",
    "System.Devkit",
    "System.Dock",
    "System.RegisterForFormatStorageProgress",
    "User.RequestSupportSystemReport",
];

pub const STEAM_VERSION: u64 = 1_797_911_173;
const STEAM_DATE: &str = "Dec 21 2026, 19:46:13";

const REACT: &str = "/chunk~9302435e81.js?contenthash=DpC9ZrAj";

pub fn bridge(back: &str) -> String {
    let missing = serde_json::json!(MISSING).to_string();
    own(include_str!("bridge.js"))
        .replace("new Set(MISSING)", &format!("new Set({missing})"))
        .replace("BACK_TEXT", &serde_json::json!(back).to_string())
        .replace("REACT_FILE", REACT)
}

pub fn shop() -> String {
    own(include_str!("shop.js"))
}

fn own(script: &str) -> String {
    let typing = include_str!("typing.js");
    let function = typing.find("(page, text)").map_or("", |at| &typing[at..]);
    script.replace("TYPING", function.trim_end())
}

const PLACES: [(&str, &str); 17] = [
    ("STORE_BASE_URL", "store.steampowered.com/"),
    ("STORE_CHECKOUT_BASE_URL", "checkout.steampowered.com/"),
    ("STORE_CDN_URL", "store.akamai.steamstatic.com/"),
    (
        "STORE_ITEM_BASE_URL",
        "shared.akamai.steamstatic.com/store_item_assets/",
    ),
    ("COMMUNITY_BASE_URL", "steamcommunity.com/"),
    ("COMMUNITY_CDN_URL", "community.akamai.steamstatic.com/"),
    (
        "COMMUNITY_CDN_ASSET_URL",
        "cdn.akamai.steamstatic.com/steamcommunity/public/assets/",
    ),
    ("CHAT_BASE_URL", "steamcommunity.com/"),
    ("HELP_BASE_URL", "help.steampowered.com/"),
    ("LOGIN_BASE_URL", "login.steampowered.com/"),
    ("WEBAPI_BASE_URL", "api.steampowered.com/"),
    ("AVATAR_BASE_URL", "avatars.akamai.steamstatic.com/"),
    ("BASE_URL_SHARED_CDN", "shared.akamai.steamstatic.com/"),
    ("CLAN_CDN_ASSET_URL", "clan.akamai.steamstatic.com/"),
    ("MEDIA_CDN_URL", "cdn.akamai.steamstatic.com/"),
    (
        "MEDIA_CDN_COMMUNITY_URL",
        "shared.akamai.steamstatic.com/community_assets/",
    ),
    ("VIDEO_CDN_URL", "video.akamai.steamstatic.com/"),
];

pub fn address(origin: &str, language: &str, country: &str) -> String {
    let places = PLACES.map(|(name, place)| {
        let place = place.replace('/', "%2F");
        format!("&{name}=https%3A%2F%2F{place}")
    });
    format!(
        "{origin}/index.html?IN_CLIENT=true&IN_STEAMUI=true&PLATFORM=linux&LANGUAGE={language}\
         &COUNTRY={country}&EUNIVERSE=1&LAUNCHER_TYPE=0&WEBSITE_ID=Client{}",
        places.concat()
    )
}

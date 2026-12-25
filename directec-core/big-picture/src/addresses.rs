// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use serde_json::{json, Value};

const STORE: &str = "https://store.steampowered.com/";
const COMMUNITY: &str = "https://steamcommunity.com/";
const HELP: &str = "https://help.steampowered.com/";

pub const PICTURES: &str = "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps";

const OF_STORE: [(&str, &str); 45] = [
    ("AppHoverPublic", "apphoverpublic/%p1%"),
    ("AppHoverPublicFull", "apphoverpublic/%p1%?full=1"),
    ("AppNewsPage", "news/app/%p1%"),
    ("CommunityRecommendations", "recommended/"),
    ("EventAnnouncementPage", "news/app/%p1%/view/%p2%"),
    ("FamilyManagement", "account/familymanagement"),
    ("FamilySharing", "account/familymanagement"),
    ("HardwareSurvey", "hwsurvey"),
    ("ItemStorePage", "itemstore/%p1%/"),
    ("ItemStoreDetailPage", "itemstore/%p1%/detail/%p2%/"),
    ("LegalInformation", "legal/"),
    ("Mobile", "mobile"),
    ("NewsHomePage", "news/"),
    ("ParentalBlocked", "parental/blocked/"),
    ("ParentalSetup", "parental/set/"),
    ("PendingGift", "account/gifts/"),
    ("PointsShop", "points/shop/"),
    ("PrivacyPolicy", "privacy_agreement/"),
    ("RedeemWalletVoucher", "account/redeemwalletcode"),
    ("RegisterKey", "account/registerkey?key=%p1%"),
    ("RegisterKeyNoParams", "account/registerkey"),
    ("SSA", "subscriber_agreement/"),
    ("SteamClientNewsPage", "news/app/593110"),
    ("SteamLanguage", "account/languagepreferences"),
    ("SteamPreferences", "account/preferences"),
    ("StoreAccount", "account/"),
    ("StoreAccountGatedAccessApp", "account/preferences"),
    ("StoreAddFundsPage", "steamaccount/addfunds"),
    ("StoreAppHover", "apphover/%p1%"),
    ("StoreAppPage", "app/%p1%/"),
    ("StoreAppPageAddToCart", "app/%p1%/"),
    ("StoreCart", "cart/"),
    ("StoreDlcPage", "dlc/%p1%/"),
    ("StoreExplore", "explore/"),
    ("StoreExploreNew", "explore/new/"),
    ("StoreFreeToPlay", "genre/Free%20to%20Play/"),
    ("StoreGameSearchPage", "search/?term=%p1%"),
    ("StoreGreatOnDeck", "greatondeck"),
    ("StorePersonalCalendar", "personalcalendar"),
    ("StorePublisherPage", "publisher/%p1%"),
    ("StoreSpecials", "specials/"),
    ("StoreStats", "stats/"),
    ("StoreVR", "vr/"),
    ("UserWishlist", "wishlist/profiles/%p1%/"),
    ("YearInReview", "yearinreview/%p1%"),
];

const OF_COMMUNITY: [(&str, &str); 60] = [
    ("AllNotifications", "my/notifications/"),
    ("AsyncGames", "my/games/"),
    ("ChatRoot", "chat/"),
    ("CommentNotifications", "my/commentnotifications/"),
    ("CommunityHome", ""),
    ("CommunityFrontPage", ""),
    ("CommunityAddFriends", "my/friends/add"),
    ("CommunityFilePage", "sharedfiles/filedetails/?id=%p1%"),
    ("CommunityFriendsThatPlay", "my/friendsthatplay/%p1%"),
    ("CommunityGroupSearch", "search/groups/"),
    ("CommunityInventory", "my/inventory/"),
    ("CommunityMarket", "market/"),
    ("CommunityMarketApp", "market/search?appid=%p1%"),
    ("CommunityScreenshots", "my/screenshots/"),
    (
        "CommunitySingleScreenshot",
        "sharedfiles/filedetails/?id=%p1%",
    ),
    ("CurrentlyPlayedWith", "my/friends/coplay"),
    ("GameHub", "app/%p1%"),
    ("GameHubBroadcasts", "app/%p1%/broadcasts/"),
    ("GameHubDiscussions", "app/%p1%/discussions/"),
    ("GameHubGuides", "app/%p1%/guides/"),
    ("GameHubNews", "app/%p1%/allnews/"),
    ("GameHubReviews", "app/%p1%/reviews/"),
    ("GlobalAchievementStatsPage", "stats/%p1%/achievements/"),
    ("GlobalLeaderboardsPage", "stats/%p1%/leaderboards/"),
    ("GroupSteamIDPage", "gid/%p1%"),
    ("JoinTrade", "trade/%p1%"),
    ("LibraryAppDetails", "library/appdetails/%p1%"),
    ("LibraryAppReview", "library/appreview/%p1%"),
    ("LibraryFeaturedBroadcasts", "library/broadcasts/"),
    ("ManageGiftsPage", "my/inventory/#pending_gifts"),
    ("ModeratorMessages", "my/moderatormessages/"),
    ("OfficialGameGroupPage", "games/%p1%"),
    ("PendingFriends", "my/friends/pending"),
    ("RecommendGame", "app/%p1%/recommend/"),
    ("SteamAnnouncements", "games/593110/announcements/"),
    (
        "SteamClientBetaBugReports",
        "groups/SteamClientBeta/discussions/",
    ),
    (
        "SteamClientBetaNewsPage",
        "groups/SteamClientBeta/announcements/",
    ),
    (
        "SteamClientBetaNewsPageFancy",
        "groups/SteamClientBeta/announcements/",
    ),
    (
        "SteamClientPatchNotes",
        "groups/SteamClientBeta/announcements/",
    ),
    ("SteamDiscussions", "discussions/"),
    (
        "SteamIDAchievementsPage",
        "profiles/%p1%/stats/%p2%/achievements/",
    ),
    (
        "SteamIDAppTradingCardsPage",
        "profiles/%p1%/gamecards/%p2%/",
    ),
    ("SteamIDBadgeInfo", "profiles/%p1%/ajaxgetbadgeinfo/%p2%"),
    ("SteamIDBadgePage", "profiles/%p1%/badges/%p2%"),
    ("SteamIDBroadcastPage", "broadcast/watch/%p1%"),
    ("SteamIDEditPage", "profiles/%p1%/edit"),
    ("SteamIDEditPrivacyPage", "profiles/%p1%/edit/settings"),
    ("SteamIDFriendsList", "profiles/%p1%/friends/"),
    ("SteamIDFriendsPage", "profiles/%p1%/friends/"),
    ("SteamIDGroupsPage", "profiles/%p1%/groups/"),
    ("SteamIDMyProfile", "my/profile"),
    ("SteamIDPage", "profiles/%p1%"),
    ("SteamWorkshop", "workshop/"),
    ("SteamWorkshopPage", "app/%p1%/workshop/"),
    (
        "SteamWorkshopSubscriptions",
        "my/myworkshopfiles/?appid=%p1%&browsefilter=mysubscriptions",
    ),
    (
        "SteamWorkshopUpdatedSubscriptions",
        "my/myworkshopfiles/?appid=%p1%&browsefilter=mysubscriptions",
    ),
    ("TextFilterSettings", "my/edit/settings"),
    ("TradeOffers", "my/tradeoffers/"),
    ("UserAchievementsPage", "my/stats/%p1%/achievements/"),
    ("WorkshopEula", "sharedfiles/workshoplegalagreement"),
];

const OF_HELP: [(&str, &str); 12] = [
    ("HelpFrontPage", ""),
    ("HelpAppPage", "wizard/HelpWithGame/?appid=%p1%"),
    ("HelpChangeEmail", "wizard/HelpChangeEmail"),
    ("HelpChangePassword", "wizard/HelpChangePassword"),
    ("HelpFAQ", "faqs/view/%p1%"),
    ("HelpWithLogin", "wizard/HelpWithLogin"),
    ("HelpWithLoginInfo", "wizard/HelpWithLoginInfo"),
    ("HelpWithSteamGuardCode", "wizard/HelpWithSteamGuardCode"),
    ("HelpVacBans", "wizard/VacBans"),
    ("ManageSteamGuard", "wizard/HelpWithSteamGuardCode"),
    ("MyHelpRequests", "wizard/HelpRequests"),
    ("SupportMessages", "wizard/HelpRequests"),
];

const ELSEWHERE: [(&str, &str); 12] = [
    ("AvatarBaseURL", "https://avatars.akamai.steamstatic.com/"),
    ("BaseURLSharedCDN", "https://shared.akamai.steamstatic.com/"),
    ("ClanAssetCDN", "https://clan.akamai.steamstatic.com/"),
    ("CommunityCDN", "https://community.akamai.steamstatic.com/"),
    (
        "CommunityImages",
        "https://cdn.akamai.steamstatic.com/steamcommunity/public/",
    ),
    ("StoreAppImages", PICTURES),
    ("StoreCDN", "https://store.akamai.steamstatic.com/"),
    ("StoreFrontPage", STORE),
    (
        "StoreWebMicroTxnPage",
        "https://checkout.steampowered.com/checkout/approvetxn/%p1%/",
    ),
    ("VideoCDN", "https://video.akamai.steamstatic.com/"),
    (
        "WatchVideo",
        "https://store.steampowered.com/video/watch/%p1%",
    ),
    ("WebAPI", "https://api.steampowered.com/"),
];

fn address(name: &str) -> String {
    let among = |list: &[(&str, &str)]| {
        let found = list.iter().find(|(known, _)| *known == name);
        found.map(|(_, end)| (*end).to_owned())
    };
    let on = |site: &str, list| among(list).map(|end| format!("{site}{end}"));
    on(STORE, &OF_STORE)
        .or_else(|| on(COMMUNITY, &OF_COMMUNITY))
        .or_else(|| on(HELP, &OF_HELP))
        .or_else(|| among(&ELSEWHERE))
        .unwrap_or_else(|| STORE.to_owned())
}

pub fn list(names: Option<&Value>) -> Value {
    let names = names.and_then(Value::as_array).into_iter().flatten();
    names
        .filter_map(Value::as_str)
        .map(|name| {
            (
                name.to_owned(),
                json!({ "url": address(name), "feature": 0 }),
            )
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_has_a_page_of_valve() {
        let names = json!([
            "StoreAppPage",
            "GameHub",
            "HelpAppPage",
            "StoreAppImages",
            "Otter"
        ]);
        let list = list(Some(&names));
        let of = |name: &str| list[name]["url"].as_str().map(str::to_owned);
        let is = |name: &str, address: &str| assert_eq!(of(name).as_deref(), Some(address));
        is("StoreAppPage", "https://store.steampowered.com/app/%p1%/");
        is("GameHub", "https://steamcommunity.com/app/%p1%");
        is(
            "HelpAppPage",
            "https://help.steampowered.com/wizard/HelpWithGame/?appid=%p1%",
        );
        assert!(!of("StoreAppImages").unwrap().ends_with('/'));
        is("Otter", STORE);
    }

    #[test]
    fn no_name_is_there_twice() {
        let lists = [&OF_STORE[..], &OF_COMMUNITY, &OF_HELP, &ELSEWHERE];
        let mut names: Vec<&str> = lists.concat().iter().map(|(name, _)| *name).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}

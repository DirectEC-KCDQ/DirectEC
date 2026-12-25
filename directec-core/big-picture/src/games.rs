// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::addresses;
use crate::proto::{Overview, Place};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const FULL_CONTROLLER: u32 = 28;
const SOME_CONTROLLER: u32 = 18;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Game {
    pub id: u32,
    pub name: String,
    pub is_shared: bool,
    pub bought: u32,
    pub cover: Option<String>,
    pub banner: Option<String>,
    pub bytes: u64,
    pub look: Option<Look>,
    pub state: State,
    pub progress: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub id: u32,
    pub state: State,
    pub progress: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Look {
    pub released: u32,
    pub tags: Vec<u32>,
    pub categories: Vec<u32>,
    pub icon: Option<String>,
    pub hero: Option<String>,
    pub logo: Option<String>,
    pub logo_place: Option<LogoPlace>,
    pub pictures: u32,
    pub metacritic: Option<u32>,
    pub review: Option<u32>,
    pub review_percent: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LogoPlace {
    pub corner: String,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    #[default]
    Absent,
    Waiting,
    Downloading,
    Checking,
    Paused,
    Ready,
    Starting,
    Running,
}

impl State {
    fn number(self) -> i32 {
        match self {
            Self::Starting => 1,
            Self::Running => 4,
            Self::Checking => 5,
            Self::Downloading => 7,
            Self::Absent => 9,
            Self::Ready => 11,
            Self::Paused => 22,
            Self::Waiting => 23,
        }
    }

    pub fn is_installed(self) -> bool {
        matches!(self, Self::Ready | Self::Starting | Self::Running)
    }

    pub fn is_coming(self) -> bool {
        matches!(
            self,
            Self::Waiting | Self::Downloading | Self::Checking | Self::Paused
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Played {
    pub minutes: u32,
    pub minutes_lately: u32,
    pub last: u32,
}

impl Game {
    pub(crate) fn overview(&self, played: Played, owner: u32) -> Overview {
        const IS_GAME: i32 = 1;
        let look = self.look.clone().unwrap_or_default();
        let activity = played.last.max(self.bought);
        let place = Place {
            client: Some(0),
            name: Some("DirectEC".into()),
            status: Some(self.state.number()),
            percent: Some(self.progress.min(100).into()),
            is_installed: Some(self.state.is_installed()),
            is_available: Some(true),
        };
        let has = |category| look.categories.contains(&category);
        Overview {
            id: Some(self.id),
            name: Some(self.name.clone()),
            is_visible: Some(true),
            is_owned: Some(true),
            sorted_as: Some(sorted_as(&self.name)),
            kind: Some(IS_GAME),
            recent: Some(played.last),
            last_activity: Some(activity),
            minutes: Some(played.minutes),
            minutes_lately: Some(played.minutes_lately),
            last_played: Some(played.last),
            tags: look.tags.clone(),
            categories: look.categories.clone(),
            released: Some(look.released),
            released_on_steam: Some(look.released),
            icon: look.icon.clone(),
            controllers: Some(match (has(FULL_CONTROLLER), has(SOME_CONTROLLER)) {
                (true, _) => 2,
                (_, true) => 1,
                _ => 0,
            }),
            size: Some(if self.state.is_installed() {
                self.bytes
            } else {
                0
            }),
            game_id: Some(self.id.to_string()),
            capsule: self.cover.clone(),
            places: vec![place],
            pictures_changed: Some(look.pictures),
            owner: Some(if self.is_shared { 0 } else { owner }),
            bought: Some(self.bought),
            metacritic: look.metacritic,
            review: look.review,
            review_percent: look.review_percent,
            header: self.banner.clone(),
        }
    }

    pub(crate) fn details(&self, played: Played, language: &str) -> Value {
        let look = self.look.clone().unwrap_or_default();
        let hero = look.hero.as_ref().map(|hero| {
            let version = look.pictures;
            format!("{}/{}/{hero}?t={version}", addresses::PICTURES, self.id)
        });
        let logo_place = look.logo_place.as_ref().map(|place| {
            json!({
                "pinnedPosition": place.corner,
                "nWidthPct": place.width,
                "nHeightPct": place.height,
            })
        });
        json!({
            "unAppID": self.id,
            "strDisplayName": self.name,
            "strDeveloperName": "",
            "strLaunchOptions": "",
            "strInstallFolder": "",
            "lDiskUsageBytes": if self.state.is_installed() { self.bytes } else { 0 },
            "lDlcUsageBytes": 0,
            "eDisplayStatus": self.state.number(),
            "eAppOwnershipFlags": 1,
            "eSteamInputControllerMask": 0,
            "nPlaytimeForever": played.minutes,
            "nPlaytimeLastTwoWeeks": played.minutes_lately,
            "rtLastTimePlayed": played.last,
            "rtPurchased": self.bought,
            "rtStoreAssetModifyTime": look.pictures,
            "achievements": { "nAchieved": 0, "nTotal": 0, "vecHighlight": [], "vecAchievedHidden": [], "vecUnachieved": [] },
            "vecDLC": [],
            "vecChildConfigApps": [],
            "vecSteamOSCompatTestResults": [],
            "vecSteamMachineCompatTestResults": [],
            "vecSteamFrameCompatTestResults": [],
            "vecLanguages": [{ "strDisplayName": language, "strShortName": language }],
            "strCurrentLanguage": language,
            "strSelectedBeta": "",
            "strCompatToolName": "",
            "strCompatToolDisplayName": "",
            "nCompatToolPriority": 0,
            "eAppUpdateError": 0,
            "strOwnerSteamID": "0",
            "unEntitledContentApp": 0,
            "lDiskSpaceRequiredBytes": self.bytes,
            "vecBetas": [],
            "vecChatRooms": [],
            "vecDeckCompatTestResults": [],
            "vecMusicAlbums": [],
            "vecPlatforms": ["windows"],
            "vecScreenShots": [],
            "vecLegacyCDKeys": [],
            "vecEULA": [],
            "vecShortcutOverrides": [],
            "controllerInfo": [],
            "libraryAssets": {
                "logoPosition": logo_place,
                "strCapsuleImage": self.cover,
                "strHeaderImage": self.banner,
                "strHeroURL": hero.as_deref().unwrap_or_default(),
                "strHeroBlurURL": "",
                "strLogoImage": look.logo.as_deref().unwrap_or_default(),
            },
            "bCanMoveInstallFolder": false,
            "bCommunityMarketPresence": false,
            "bEnableAllowDesktopConfiguration": false,
            "bFreeRemovableLicense": false,
            "bHasAllLegacyCDKeys": false,
            "bHasAnyLocalContent": self.state.is_installed(),
            "bHasLockedPrivateBetas": false,
            "bIsExcludedFromSharing": false,
            "bIsSubscribedTo": true,
            "bIsThirdPartyUpdater": false,
            "bOverlayEnabled": false,
            "bOverrideInternalResolution": false,
            "bRequiresLegacyCDKey": false,
            "bShortcutIsVR": false,
            "bShowCDKeyInMenus": false,
            "bShowControllerConfig": false,
            "bSupportsCDKeyCopyToClipboard": false,
            "bVRGameTheatreEnabled": false,
            "bWorkshopVisible": false,
            "bCloudAvailable": true,
            "bCloudEnabledForAccount": true,
            "bCloudEnabledForApp": true,
            "bCloudSyncOnSuspendAvailable": false,
            "bCloudSyncOnSuspendEnabled": false,
            "eCloudStatus": 2,
            "nCloudProgressPercent": 0,
            "eCloudSync": 0,
            "lCloudUsedBytes": 0,
            "nCloudBytesAvailable": 0,
            "eAutoUpdateValue": 0,
            "nBuildID": 0,
            "nScreenshots": 0,
            "iInstallFolder": 0,
        })
    }
}

fn sorted_as(name: &str) -> String {
    let name = name.to_lowercase();
    let short = name
        .strip_prefix("the ")
        .or_else(|| name.strip_prefix("a "))
        .or_else(|| name.strip_prefix("an "));
    short.unwrap_or(&name).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_tells_where_it_stands() {
        let game = Game {
            id: 10,
            name: "The Otter".into(),
            bytes: 1000,
            bought: 5,
            look: Some(Look {
                categories: vec![2, 28],
                review_percent: Some(96),
                ..Default::default()
            }),
            ..Default::default()
        };
        let absent = game.overview(Played::default(), 7);
        assert_eq!(absent.places[0].status, Some(9));
        assert_eq!(absent.places[0].is_installed, Some(false));
        assert_eq!(absent.size, Some(0));
        assert_eq!(absent.sorted_as.as_deref(), Some("otter"));
        assert_eq!(absent.controllers, Some(2));
        assert_eq!(absent.review_percent, Some(96));
        assert_eq!(absent.last_activity, Some(5));
        let ready = Game {
            state: State::Ready,
            ..game
        };
        let played = Played {
            minutes: 90,
            last: 50,
            ..Default::default()
        };
        let overview = ready.overview(played, 7);
        assert_eq!(overview.places[0].status, Some(11));
        assert_eq!(overview.size, Some(1000));
        assert_eq!(
            [overview.last_activity, overview.minutes],
            [Some(50), Some(90)]
        );
        assert_eq!(ready.details(played, "french")["eDisplayStatus"], 11);
    }
}

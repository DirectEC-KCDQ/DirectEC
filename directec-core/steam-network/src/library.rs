// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::messages::{self as m, kind};
use crate::{Client, Code, Result};
use directec_steam::vdf::Table;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};

const REDISTRIBUTABLES: u32 = 228_980;
const APPS_AT_ONCE: usize = 200;
const PACKAGES_AT_ONCE: usize = 1000;
const UNUSABLE: u32 = 0x8 | 0x10 | 0x20 | 0x40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameDepot {
    pub id: u32,
    pub app: u32,
    pub manifest: u64,
    pub size: u64,
    pub download: u64,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub extension: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogoPlace {
    pub corner: String,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub is_shared: bool,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub build: u64,
    #[serde(default)]
    pub bought: u64,
    pub cover: Option<String>,
    pub banner: Option<String>,
    #[serde(default)]
    pub depots: Vec<GameDepot>,
    #[serde(default)]
    pub safe_mode: Option<String>,
    #[serde(default)]
    pub look: Option<Look>,
}

impl Game {
    pub fn depots_for(&self, language: &str) -> Vec<&GameDepot> {
        let has = |wanted: &str| self.depots.iter().any(|depot| depot.language == wanted);
        let language = if has(language) { language } else { "english" };
        let suits = |depot: &&GameDepot| depot.language.is_empty() || depot.language == language;
        self.depots.iter().filter(suits).collect()
    }
}

#[derive(Debug, Default)]
pub struct Library {
    apps: BTreeMap<u32, License>,
    depots: HashSet<u32>,
}

#[derive(Debug, Clone, Copy)]
struct License {
    is_shared: bool,
    bought: u32,
}

impl Library {
    pub fn read(client: &mut Client) -> Result<Self> {
        let packet = client.wait(|packet| packet.kind == kind::LICENSES)?;
        let list: m::Licenses = packet.decode()?;
        Code::check(list.result, "licenses")?;
        let me = client.steam_id() as u32;
        let mut packages = BTreeMap::new();
        for license in &list.licenses {
            let Some(id) = license
                .package
                .filter(|_| license.flags.unwrap_or(0) & UNUSABLE == 0)
            else {
                continue;
            };
            let known = License {
                is_shared: license.owner.is_some_and(|owner| owner != 0 && owner != me),
                bought: license.created.unwrap_or(0),
            };
            let entry = packages.entry(id).or_insert((known, license.token));
            if entry.0.is_shared && !known.is_shared {
                *entry = (known, license.token);
            }
        }
        let mut library = Self::default();
        let asked: Vec<m::Product> = packages
            .iter()
            .map(|(id, (_, token))| m::Product {
                id: Some(*id),
                token: Some(token.unwrap_or(0)),
            })
            .collect();
        for group in asked.chunks(PACKAGES_AT_ONCE) {
            let question = m::Products {
                packages: group.to_vec(),
                ..Default::default()
            };
            for package in products(client, &question)?.1 {
                let license = package.id.and_then(|id| packages.get(&id));
                if let (Some((license, _)), Some(content)) = (license, &package.content) {
                    library.add(*license, content);
                }
            }
        }
        Ok(library)
    }

    fn add(&mut self, license: License, content: &[u8]) {
        let Some(table) = content.get(4..).and_then(Table::parse_binary) else {
            return;
        };
        let Some((_, package)) = table.tables().next() else {
            return;
        };
        let numbers = |name: &str| -> Vec<u32> {
            let list = package.at(&[name]);
            let names = list.into_iter().flat_map(Table::entries);
            names.filter_map(|(name, _)| list?.number(name)).collect()
        };
        for app in numbers("appids") {
            let known = self.apps.entry(app).or_insert(license);
            if known.is_shared && !license.is_shared {
                *known = license;
            }
        }
        self.depots.extend(numbers("depotids"));
    }

    fn owns(&self, depot: u32) -> bool {
        self.depots.contains(&depot) || self.apps.contains_key(&depot)
    }

    pub fn games(&self, client: &mut Client) -> Result<Vec<Game>> {
        let ids: Vec<u32> = self.apps.keys().copied().collect();
        let known = apps(client, &ids)?;
        let mut others = BTreeSet::new();
        for table in known.values().filter(|table| is_game(table)) {
            others.extend(
                sources(table)
                    .into_iter()
                    .filter(|id| !known.contains_key(id)),
            );
        }
        let others: Vec<u32> = others.into_iter().collect();
        let mut known = known;
        known.extend(apps(client, &others)?);
        let mut games: Vec<Game> = (self.apps.iter())
            .filter(|(id, _)| known.get(id).is_some_and(is_game))
            .filter_map(|(id, license)| self.game(*id, *license, &known))
            .collect();
        games.sort_by_key(|game| game.name.to_lowercase());
        Ok(games)
    }

    fn game(&self, id: u32, license: License, known: &BTreeMap<u32, Table>) -> Option<Game> {
        let table = known.get(&id)?;
        let common = table.at(&["common"])?;
        let systems = common.text("oslist").unwrap_or_default();
        if !systems.is_empty() && !systems.contains("windows") {
            return None;
        }
        let image = |name: &str| {
            let image = common.at(&["library_assets_full", name, "image"])?;
            image.text("english").map(str::to_owned)
        };
        let mut depots = self.depots(id, None, table, known);
        for extension in extensions(table) {
            if let Some(table) = known
                .get(&extension)
                .filter(|_| self.apps.contains_key(&extension))
            {
                depots.extend(self.depots(extension, Some(extension), table, known));
            }
        }
        let build = table.at(&["depots", "branches", "public"]);
        Some(Game {
            id,
            name: common.text("name")?.to_owned(),
            is_shared: license.is_shared,
            folder: (table.at(&["config"]))
                .and_then(|config| config.text("installdir"))
                .unwrap_or_default()
                .to_owned(),
            build: build.and_then(|build| build.number("buildid")).unwrap_or(0),
            bought: u64::from(license.bought),
            cover: image("library_capsule"),
            banner: image("library_header")
                .or_else(|| Some(common.at(&["header_image"])?.text("english")?.to_owned())),
            depots,
            safe_mode: safe_mode(table),
            look: Some(look(common)),
        })
    }

    fn depots(
        &self,
        app: u32,
        extension: Option<u32>,
        table: &Table,
        known: &BTreeMap<u32, Table>,
    ) -> Vec<GameDepot> {
        let Some(list) = table.at(&["depots"]) else {
            return Vec::new();
        };
        let mut depots = Vec::new();
        for (name, depot) in list.tables() {
            let Ok(id) = name.parse::<u32>() else {
                continue;
            };
            let option = |name: &str| {
                let config = depot.at(&["config"]);
                config
                    .and_then(|config| config.text(name))
                    .unwrap_or_default()
            };
            let is_for_windows =
                option("oslist").is_empty() || option("oslist").contains("windows");
            let suits = is_for_windows
                && option("osarch") != "32"
                && option("lowviolence") != "1"
                && depot.text("sharedinstall") != Some("1")
                && self.owns(id);
            let source = depot.number::<u32>("depotfromapp");
            if !suits || source == Some(REDISTRIBUTABLES) {
                continue;
            }
            let id_text = id.to_string();
            let described = match source {
                Some(source) => known
                    .get(&source)
                    .and_then(|table| table.at(&["depots", &id_text])),
                None => Some(depot),
            };
            let Some(manifests) = described.and_then(|depot| depot.at(&["manifests"])) else {
                continue;
            };
            let (manifest, size, download) = match manifests.at(&["public"]) {
                Some(public) => (
                    public.number("gid"),
                    public.number("size").unwrap_or(0),
                    public.number("download").unwrap_or(0),
                ),
                None => (manifests.number("public"), 0, 0),
            };
            let Some(manifest) = manifest else { continue };
            depots.push(GameDepot {
                id,
                app: source.unwrap_or(app),
                manifest,
                size,
                download,
                language: option("language").to_lowercase(),
                extension: depot.number("dlcappid").or(extension),
            });
        }
        depots.sort_by_key(|depot| depot.id);
        depots
    }
}

fn look(common: &Table) -> Look {
    let image = |name: &str| {
        let image = common.at(&["library_assets_full", name, "image"])?;
        image.text("english").map(str::to_owned)
    };
    let date = |name| common.number(name).filter(|date| *date != 0);
    let categories = common.at(&["category"]);
    let categories = categories.into_iter().flat_map(Table::entries);
    let tags = common.at(&["store_tags"]);
    let names = tags.into_iter().flat_map(Table::entries);
    let place = common.at(&["library_assets_full", "library_logo", "logo_position"]);
    Look {
        released: date("original_release_date")
            .or_else(|| date("steam_release_date"))
            .unwrap_or(0),
        tags: names.filter_map(|(name, _)| tags?.number(name)).collect(),
        categories: categories
            .filter_map(|(name, _)| name.strip_prefix("category_")?.parse().ok())
            .collect(),
        icon: common.text("icon").map(str::to_owned),
        hero: image("library_hero"),
        logo: image("library_logo"),
        logo_place: place.and_then(|place| {
            Some(LogoPlace {
                corner: place.text("pinned_position")?.to_owned(),
                width: place.number("width_pct")?,
                height: place.number("height_pct")?,
            })
        }),
        pictures: common.number("store_asset_mtime").unwrap_or(0),
        metacritic: common.number("metacritic_score"),
        review: common.number("review_score"),
        review_percent: common.number("review_percentage"),
    }
}

fn safe_mode(app: &Table) -> Option<String> {
    struct Way<'a> {
        program: String,
        arguments: &'a str,
        kind: &'a str,
        description: String,
    }
    let list = app.at(&["config", "launch"])?;
    let ways: Vec<Way> = (list.tables())
        .filter(|(_, way)| {
            let option = |name| way.at(&["config"]).and_then(|config| config.text(name));
            let systems = option("oslist").unwrap_or_default();
            (systems.is_empty() || systems.contains("windows"))
                && option("betakey").is_none()
                && option("ownsdlc").is_none()
        })
        .map(|(_, way)| {
            let english = way
                .at(&["description_loc"])
                .and_then(|all| all.text("english"));
            let description = english.or_else(|| way.text("description"));
            Way {
                program: way.text("executable").unwrap_or_default().to_lowercase(),
                arguments: way.text("arguments").unwrap_or_default().trim(),
                kind: way.text("type").unwrap_or_default(),
                description: description.unwrap_or_default().to_lowercase(),
            }
        })
        .collect();
    let usual = (ways.iter()).find(|way| ["", "none", "default"].contains(&way.kind))?;
    let says = |way: &Way, words: &[&str]| words.iter().any(|word| way.description.contains(word));
    let others = || {
        ways.iter()
            .filter(|way| way.program == usual.program && way.arguments != usual.arguments)
    };
    others()
        .find(|way| way.kind == "safemode" || says(way, &["compatib", "safe mode"]))
        .or_else(|| others().find(|way| says(way, &["directx 11", "dx11", "d3d11"])))
        .map(|way| way.arguments.to_owned())
        .filter(|arguments| !arguments.is_empty())
}

fn is_game(app: &Table) -> bool {
    let kind = app.at(&["common"]).and_then(|common| common.text("type"));
    kind.is_some_and(|kind| ["game", "demo", "application"].contains(&&*kind.to_lowercase()))
}

fn extensions(app: &Table) -> Vec<u32> {
    let has_some = app
        .at(&["depots"])
        .and_then(|depots| depots.text("hasdepotsindlc"));
    let list = app
        .at(&["extended"])
        .and_then(|extended| extended.text("listofdlc"));
    match (has_some, list) {
        (Some("1"), Some(list)) => list
            .split(',')
            .filter_map(|id| id.trim().parse().ok())
            .collect(),
        _ => Vec::new(),
    }
}

fn sources(app: &Table) -> BTreeSet<u32> {
    let depots = app.at(&["depots"]);
    let from = (depots.into_iter().flat_map(Table::tables))
        .filter_map(|(_, depot)| depot.number("depotfromapp"));
    from.chain(extensions(app))
        .filter(|id| *id != REDISTRIBUTABLES)
        .collect()
}

fn products(
    client: &mut Client,
    question: &m::Products,
) -> Result<(Vec<m::ProductAnswer>, Vec<m::ProductAnswer>)> {
    let question = m::Products {
        is_summary: Some(false),
        ..question.clone()
    };
    let job = client.ask(kind::PRODUCTS, &question)?;
    let (mut apps, mut packages) = (Vec::new(), Vec::new());
    loop {
        let packet = client.answer(kind::PRODUCTS_ANSWER, job)?;
        let answer: m::ProductsAnswer = packet.decode()?;
        apps.extend(answer.apps);
        packages.extend(answer.packages);
        if answer.has_more != Some(true) {
            return Ok((apps, packages));
        }
    }
}

fn apps(client: &mut Client, ids: &[u32]) -> Result<BTreeMap<u32, Table>> {
    let mut known = BTreeMap::new();
    for group in ids.chunks(APPS_AT_ONCE) {
        let question = m::ProductTokens {
            apps: group.to_vec(),
        };
        let job = client.ask(kind::PRODUCT_TOKENS, &question)?;
        let packet = client.answer(kind::PRODUCT_TOKENS_ANSWER, job)?;
        let tokens: m::ProductTokensAnswer = packet.decode()?;
        let token = |id: u32| {
            let token = tokens.apps.iter().find(|app| app.id == Some(id));
            token.and_then(|app| app.token).unwrap_or(0)
        };
        let question = m::Products {
            apps: group
                .iter()
                .map(|id| m::Product {
                    id: Some(*id),
                    token: Some(token(*id)),
                })
                .collect(),
            ..Default::default()
        };
        for app in products(client, &question)?.0 {
            if let (Some(id), Some(content)) = (app.id, app.content) {
                let text = String::from_utf8_lossy(&content);
                let table = Table::parse(text.trim_end_matches('\0'));
                let game = table.tables().next().map(|(_, game)| game.clone());
                known.extend(game.map(|game| (id, game)));
            }
        }
    }
    Ok(known)
}

pub(crate) fn one(client: &mut Client, id: u32) -> Result<Option<Game>> {
    let mut known = apps(client, &[id])?;
    let Some(table) = known.get(&id).cloned() else {
        return Ok(None);
    };
    let others: Vec<u32> = sources(&table)
        .into_iter()
        .filter(|other| *other != id)
        .collect();
    known.extend(apps(client, &others)?);
    let mut library = Library::default();
    let license = License {
        is_shared: false,
        bought: 0,
    };
    library.apps.insert(id, license);
    let depots = table.at(&["depots"]);
    let names = depots.into_iter().flat_map(Table::tables);
    (library.depots).extend(names.filter_map(|(name, _)| name.parse::<u32>().ok()));
    Ok(library.game(id, license, &known))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::tests::{client, reply};
    use crate::client::Packet;
    use crate::Session;
    use prost::Message;

    const GAME: &str = r#""appinfo" { "appid" "10" "public_only" "1"
        "common" { "name" "Otter Quest" "type" "Game" "oslist" "windows,linux"
            "library_assets_full" { "library_capsule" { "image" { "english" "ab/library_600x900.jpg" } }
                "library_hero" { "image" { "english" "ab/hero.jpg" } }
                "library_logo" { "image" { "english" "logo.png" } "logo_position" {
                    "pinned_position" "BottomLeft" "width_pct" "77.5" "height_pct" "43" } } }
            "icon" "abcd" "category" { "category_2" "1" "category_28" "1" }
            "store_tags" { "0" "19" "1" "21" } "steam_release_date" "911462400"
            "store_asset_mtime" "1745368459" "review_score" "9" "review_percentage" "96"
            "header_image" { "english" "header.jpg" } }
        "extended" { "listofdlc" "20,21" }
        "config" { "installdir" "Otter Quest" }
        "depots" { "baselanguages" "english,french" "hasdepotsindlc" "1"
            "11" { "manifests" { "public" { "gid" "111" "size" "1000" "download" "400" } } }
            "12" { "config" { "oslist" "linux" } "manifests" { "public" { "gid" "112" } } }
            "13" { "config" { "oslist" "windows" "osarch" "32" } "manifests" { "public" { "gid" "113" } } }
            "14" { "config" { "language" "french" } "manifests" { "public" "114" } }
            "15" { "config" { "language" "english" } "manifests" { "public" { "gid" "115" } } }
            "16" { "dlcappid" "22" "manifests" { "public" { "gid" "116" } } }
            "17" { "depotfromapp" "30" }
            "18" { "manifests" { "beta" { "gid" "118" } } }
            "228981" { "depotfromapp" "228980" "sharedinstall" "1" }
            "branches" { "public" { "buildid" "77" } } } }"#;
    const EXTENSION: &str = r#""appinfo" { "common" { "name" "Hats" "type" "DLC" }
        "depots" { "20" { "manifests" { "public" { "gid" "120" } } } } }"#;
    const OTHER: &str = r#""appinfo" { "common" { "name" "Engine" "type" "Tool" }
        "depots" { "17" { "manifests" { "public" { "gid" "117" } } } } }"#;

    fn package(id: u32, apps: &[u32], depots: &[u32]) -> Vec<u8> {
        let mut bytes = id.to_le_bytes().to_vec();
        let text = |bytes: &mut Vec<u8>, text: &str| {
            bytes.extend(text.as_bytes());
            bytes.push(0);
        };
        bytes.push(0);
        text(&mut bytes, &id.to_string());
        for (name, list) in [("appids", apps), ("depotids", depots)] {
            bytes.push(0);
            text(&mut bytes, name);
            for (at, id) in list.iter().enumerate() {
                bytes.push(2);
                text(&mut bytes, &at.to_string());
                bytes.extend(id.to_le_bytes());
            }
            bytes.push(8);
        }
        bytes.extend([8, 8]);
        bytes
    }

    fn steam(question: &Packet) -> Vec<Vec<u8>> {
        match question.kind {
            kind::LOG_ON => {
                let license = |id, owner, flags| m::License {
                    package: Some(id),
                    created: Some(1000),
                    owner: Some(owner),
                    flags: Some(flags),
                    token: Some(u64::from(id) * 2),
                };
                let answer = m::LogOnAnswer {
                    result: Some(1),
                    ..Default::default()
                };
                let licenses = m::Licenses {
                    result: Some(1),
                    licenses: vec![license(1, 42, 0), license(2, 42, 0x8), license(3, 43, 0)],
                };
                vec![
                    reply(question, kind::LOG_ON_ANSWER, &answer),
                    reply(question, kind::LICENSES, &licenses),
                ]
            }
            kind::PRODUCT_TOKENS => {
                let asked = m::ProductTokens::decode(&*question.body).unwrap();
                let token = |id: &u32| m::Product {
                    id: Some(*id),
                    token: Some(u64::from(*id) + 1),
                };
                let apps = asked.apps.iter().map(token).collect();
                let answer = m::ProductTokensAnswer { apps };
                vec![reply(question, kind::PRODUCT_TOKENS_ANSWER, &answer)]
            }
            kind::PRODUCTS => {
                let asked = m::Products::decode(&*question.body).unwrap();
                let mut answers = Vec::new();
                for app in &asked.apps {
                    let id = app.id.unwrap();
                    assert_eq!(app.token, Some(u64::from(id) + 1));
                    let text = match id {
                        10 => GAME,
                        20 => EXTENSION,
                        30 => OTHER,
                        _ => continue,
                    };
                    answers.push(m::ProductsAnswer {
                        apps: vec![m::ProductAnswer {
                            id: Some(id),
                            content: Some([text.as_bytes(), b"\0"].concat()),
                        }],
                        has_more: Some(true),
                        ..Default::default()
                    });
                }
                for asked in &asked.packages {
                    let id = asked.id.unwrap();
                    assert_eq!(asked.token, Some(u64::from(id) * 2));
                    let content = match id {
                        1 => package(1, &[10], &[11, 12, 13, 14, 15, 17, 18]),
                        3 => package(3, &[20], &[20]),
                        _ => panic!("not paid"),
                    };
                    answers.push(m::ProductsAnswer {
                        packages: vec![m::ProductAnswer {
                            id: Some(id),
                            content: Some(content),
                        }],
                        has_more: Some(true),
                        ..Default::default()
                    });
                }
                answers.push(m::ProductsAnswer::default());
                (answers.iter())
                    .map(|answer| reply(question, kind::PRODUCTS_ANSWER, answer))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    #[test]
    fn the_way_to_start_made_for_difficult_devices_is_found() {
        let of = |ways: &str| {
            let table = Table::parse(&format!(r#""config" {{ "launch" {{ {ways} }} }}"#));
            safe_mode(&table)
        };
        let usual =
            r#""0" { "executable" "b1.exe" "type" "default" "config" { "oslist" "windows" } }"#;
        let safe = r#""1" { "executable" "b1.exe" "arguments" "-saferender" "type" "none"
            "description" "Compatibility Mode" "config" { "oslist" "windows" }
            "description_loc" { "english" "Play Black Myth: Wukong (Compatibility Mode)" } }"#;
        assert_eq!(
            of(&format!("{usual} {safe}")).as_deref(),
            Some("-saferender")
        );
        assert_eq!(of(usual), None);
        assert_eq!(of(""), None);
        let other = safe.replace("b1.exe", "safe.exe");
        assert_eq!(of(&format!("{usual} {other}")), None);
        let beta = safe.replace(r#""oslist" "windows""#, r#""betakey" "test""#);
        assert_eq!(of(&format!("{usual} {beta}")), None);
        let old = r#""2" { "executable" "b1.exe" "arguments" "-dx11" "description" "Play (DirectX 11)" }"#;
        assert_eq!(of(&format!("{usual} {old}")).as_deref(), Some("-dx11"));
        assert_eq!(
            of(&format!("{usual} {old} {safe}")).as_deref(),
            Some("-saferender")
        );
    }

    #[test]
    fn only_what_windows_and_the_account_can_use_is_kept() {
        let (mut client, _) = client(Box::new(steam));
        let session = Session {
            account: "otter".into(),
            token: "secret".into(),
        };
        client.sign_in(&session, "phone").unwrap();
        let library = Library::read(&mut client).unwrap();
        let games = library.games(&mut client).unwrap();
        let [game] = &games[..] else {
            panic!("{games:?}");
        };
        assert_eq!((game.id, &*game.name, game.build), (10, "Otter Quest", 77));
        assert_eq!(
            (&*game.folder, game.is_shared, game.bought),
            ("Otter Quest", false, 1000)
        );
        assert_eq!(game.cover.as_deref(), Some("ab/library_600x900.jpg"));
        assert_eq!(game.banner.as_deref(), Some("header.jpg"));
        let look = Look {
            released: 911_462_400,
            tags: vec![19, 21],
            categories: vec![2, 28],
            icon: Some("abcd".into()),
            hero: Some("ab/hero.jpg".into()),
            logo: Some("logo.png".into()),
            logo_place: Some(LogoPlace {
                corner: "BottomLeft".into(),
                width: 77.5,
                height: 43.0,
            }),
            pictures: 1_745_368_459,
            metacritic: None,
            review: Some(9),
            review_percent: Some(96),
        };
        assert_eq!(game.look, Some(look));
        let found: Vec<_> = (game.depots.iter())
            .map(|depot| (depot.id, depot.app, depot.manifest, depot.extension))
            .collect();
        let expected = [
            (11, 10, 111, None),
            (14, 10, 114, None),
            (15, 10, 115, None),
            (17, 30, 117, None),
            (20, 20, 120, Some(20)),
        ];
        assert_eq!(found, expected);
        assert_eq!((game.depots[0].size, game.depots[0].download), (1000, 400));

        let ids = |language| -> Vec<u32> {
            game.depots_for(language)
                .iter()
                .map(|depot| depot.id)
                .collect()
        };
        assert_eq!(ids("french"), [11, 14, 17, 20]);
        assert_eq!(ids("spanish"), [11, 15, 17, 20]);
    }
}

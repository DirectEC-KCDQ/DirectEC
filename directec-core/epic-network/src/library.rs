// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Epic, Error, Result, Session};
use directec_content::Ask;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

const ENGINE: &str = "ue";
const AT_ONCE: usize = 25;
const QUESTIONS: usize = 8;
const ATTEMPTS: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extension {
    pub app: String,
    pub namespace: String,
    pub item: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub app: String,
    pub namespace: String,
    pub item: String,
    pub name: String,
    pub version: String,
    pub folder: String,
    pub cover: Option<String>,
    pub banner: Option<String>,
    #[serde(default)]
    pub is_offline: bool,
    #[serde(default)]
    pub wants_proof: bool,
    pub other_launcher: Option<String>,
    #[serde(default)]
    pub extensions: Vec<Extension>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Asset {
    app_name: String,
    build_version: String,
    catalog_item_id: String,
    namespace: String,
}

fn or_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(
    from: D,
) -> std::result::Result<T, D::Error> {
    Ok(Option::deserialize(from)?.unwrap_or_default())
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Item {
    #[serde(deserialize_with = "or_default")]
    title: String,
    #[serde(deserialize_with = "or_default")]
    key_images: Vec<Picture>,
    #[serde(deserialize_with = "or_default")]
    categories: Vec<Category>,
    #[serde(deserialize_with = "or_default")]
    custom_attributes: HashMap<String, Attribute>,
    main_game_item: Option<Main>,
}

#[derive(Debug, Deserialize)]
struct Picture {
    #[serde(rename = "type")]
    kind: String,
    url: String,
}

#[derive(Debug, Deserialize)]
struct Category {
    path: String,
}

#[derive(Debug, Deserialize)]
struct Attribute {
    #[serde(default, deserialize_with = "or_default")]
    value: String,
}

#[derive(Debug, Deserialize)]
struct Main {
    id: String,
}

impl Item {
    fn is_game(&self) -> bool {
        let has = |name: &str| self.categories.iter().any(|one| one.path == name);
        has("games") && !has("addons") && self.main_game_item.is_none()
    }

    fn attribute(&self, name: &str) -> Option<&str> {
        let value = self.custom_attributes.get(name)?.value.trim();
        (!value.is_empty()).then_some(value)
    }

    fn picture(&self, kinds: &[&str]) -> Option<String> {
        let find = |kind: &&str| self.key_images.iter().find(|image| image.kind == **kind);
        let found = kinds.iter().find_map(find)?;
        found.url.starts_with("https://").then(|| found.url.clone())
    }

    fn game(&self, asset: &Asset) -> Game {
        let is = |name| {
            self.attribute(name)
                .is_some_and(|v| v.eq_ignore_ascii_case("true"))
        };
        Game {
            app: asset.app_name.clone(),
            namespace: asset.namespace.clone(),
            item: asset.catalog_item_id.clone(),
            name: self.title.trim().to_owned(),
            version: asset.build_version.clone(),
            folder: [
                self.attribute("FolderName"),
                Some(&self.title),
                Some(&asset.app_name),
            ]
            .into_iter()
            .flatten()
            .map(folder_name)
            .find(|name| !name.is_empty())
            .unwrap_or_else(|| asset.catalog_item_id.clone()),
            cover: self.picture(&["DieselGameBoxTall", "OfferImageTall"]),
            banner: self.picture(&["DieselGameBox", "OfferImageWide"]),
            is_offline: is("CanRunOffline"),
            wants_proof: is("OwnershipToken"),
            other_launcher: self.attribute("ThirdPartyManagedApp").map(str::to_owned),
            extensions: Vec::new(),
        }
    }
}

fn folder_name(name: &str) -> String {
    let is_kept = |c: &char| !c.is_control() && !"\\/:*?\"<>|".contains(*c);
    let name: String = name.chars().filter(is_kept).collect();
    name.trim_matches([' ', '.']).to_owned()
}

pub(crate) fn encoded(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte.into());
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn sorted(assets: &[Asset], items: &HashMap<String, Item>) -> Vec<Game> {
    let mut games = Vec::new();
    for asset in assets {
        let Some(item) = items
            .get(&asset.catalog_item_id)
            .filter(|item| item.is_game())
        else {
            continue;
        };
        let mut game = item.game(asset);
        let completes = |other: &&Asset| {
            let main = items
                .get(&other.catalog_item_id)
                .and_then(|i| i.main_game_item.as_ref());
            main.is_some_and(|main| main.id == asset.catalog_item_id)
        };
        game.extensions = (assets.iter().filter(completes))
            .map(|other| Extension {
                app: other.app_name.clone(),
                namespace: other.namespace.clone(),
                item: other.catalog_item_id.clone(),
            })
            .collect();
        games.push(game);
    }
    games.sort_by_key(|game| game.name.to_lowercase());
    games
}

impl Epic {
    pub fn games(&self, session: &Session, language: &str) -> Result<Vec<Game>> {
        let host = &self.hosts.launcher;
        let address = format!("{host}/launcher/api/public/assets/Windows?label=Live");
        let mut assets: Vec<Asset> = self.json(session, &address, Ask::Get)?;
        assets.retain(|asset| asset.namespace != ENGINE);

        let mut spaces: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for asset in &assets {
            let items = spaces.entry(&asset.namespace).or_default();
            if !items.contains(&&*asset.catalog_item_id) {
                items.push(&asset.catalog_item_id);
            }
        }
        let questions: Vec<String> = (spaces.iter())
            .flat_map(|(space, items)| items.chunks(AT_ONCE).map(move |items| (space, items)))
            .map(|(space, items)| {
                let ids: String = items.iter().map(|id| format!("id={}&", encoded(id))).collect();
                format!(
                    "{}/catalog/api/shared/namespace/{}/bulk/items?{ids}includeMainGameDetails=true&country=US&locale={}",
                    self.hosts.catalog, encoded(space), encoded(language)
                )
            })
            .collect();
        let items = self.all(session, &questions)?;
        Ok(sorted(&assets, &items))
    }

    fn all(&self, session: &Session, questions: &[String]) -> Result<HashMap<String, Item>> {
        let next = AtomicUsize::new(0);
        let found = Mutex::new(Ok(HashMap::new()));
        std::thread::scope(|scope| {
            for _ in 0..QUESTIONS.min(questions.len()) {
                scope.spawn(|| {
                    while let Some(address) = questions.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let answer = self.insist(session, address);
                        let mut found = found.lock().unwrap_or_else(PoisonError::into_inner);
                        match (&mut *found, answer) {
                            (Ok(found), Ok(items)) => found.extend(items),
                            (Err(_), _) => return,
                            (Ok(_), Err(error)) => {
                                *found = Err(error);
                                return;
                            }
                        }
                    }
                });
            }
        });
        found.into_inner().unwrap_or_else(PoisonError::into_inner)
    }

    fn insist(&self, session: &Session, address: &str) -> Result<HashMap<String, Item>> {
        let mut attempt = 1;
        loop {
            match self.json(session, address, Ask::Get) {
                Err(error @ Error::Refused(_)) if error.name() == "epic-refused" => {
                    return Ok(HashMap::new());
                }
                Err(Error::Content(_)) if attempt < ATTEMPTS => attempt += 1,
                answer => return answer,
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::service::decode;

    #[test]
    fn games_are_told_from_what_completes_them() {
        let assets: Vec<Asset> = decode(
            br#"[{"appName":"Otter","labelName":"Live","buildVersion":"1.0","catalogItemId":"i1","namespace":"n1","assetId":"x"},
                {"appName":"Fish","labelName":"Live","buildVersion":"1.0","catalogItemId":"i2","namespace":"n1","assetId":"x"},
                {"appName":"Tool","labelName":"Live","buildVersion":"1.0","catalogItemId":"i3","namespace":"n2","assetId":"x"},
                {"appName":"Gone","labelName":"Live","buildVersion":"1.0","catalogItemId":"i4","namespace":"n2","assetId":"x"},
                {"appName":"Ant","labelName":"Live","buildVersion":"2.0","catalogItemId":"i5","namespace":"n3","assetId":"x"}]"#,
        )
        .unwrap();
        let items: HashMap<String, Item> = decode(
            br#"{"i1":{"id":"i1","title":" Otter: Quest. ","keyImages":[
                    {"type":"DieselGameBox","url":"https://cdn/w.jpg","md5":""},
                    {"type":"DieselGameBoxTall","url":"https://cdn/t.jpg","md5":""}],
                  "categories":[{"path":"public"},{"path":"games"}],
                  "customAttributes":{"CanRunOffline":{"type":"STRING","value":"true"},
                    "OwnershipToken":{"type":"STRING","value":"True"}},"mainGameItem":null},
                "i2":{"title":"Fish","categories":[{"path":"addons"},{"path":"games"}],"mainGameItem":{"id":"i1"},"keyImages":null},
                "i3":{"title":"Tool","categories":[{"path":"software"}]},
                "i5":{"title":"Ant","categories":[{"path":"games"}],"keyImages":[{"type":"DieselGameBoxTall","url":"file:///etc"}],
                  "customAttributes":{"FolderName":{"value":"../Ant"},"ThirdPartyManagedApp":{"value":"Origin"}}}}"#,
        )
        .unwrap();
        let games = sorted(&assets, &items);
        let names: Vec<&str> = games.iter().map(|game| &*game.app).collect();
        assert_eq!(names, ["Ant", "Otter"]);
        let [ant, otter] = &games[..] else { panic!() };
        assert_eq!((&*ant.folder, &ant.cover), ("Ant", &None));
        assert_eq!(ant.other_launcher.as_deref(), Some("Origin"));
        assert!(!ant.is_offline && !ant.wants_proof && ant.extensions.is_empty());
        assert_eq!(
            (&*otter.name, &*otter.folder),
            ("Otter: Quest.", "Otter Quest")
        );
        assert!(otter.is_offline && otter.wants_proof);
        assert_eq!(otter.cover.as_deref(), Some("https://cdn/t.jpg"));
        assert_eq!(otter.banner.as_deref(), Some("https://cdn/w.jpg"));
        assert_eq!(otter.extensions[0].app, "Fish");
    }
}

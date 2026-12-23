// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the shared library offers for one version of a game, signed.
//!
//! A manifest is a text file: the signature on the first line, then the JSON it covers.
//! It names every pack by its SHA-256, so the signature covers them too.

use crate::profile::Profile;
use crate::{hex, is_plain, Error, Result};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use std::collections::BTreeSet;

pub const SCHEMA: u32 = 1;
/// A manifest is read whole in memory.
pub const LARGEST: usize = 4 << 20;
const PREFIX: &str = "ed25519 ";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    pub sha256: String,
    pub bytes: u64,
    /// How many can be compiled with this pack and those before it.
    pub pipelines: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    #[serde(flatten)]
    pub profile: Profile,
    /// Versions of Android they were met on. Only told to the player: what counts is the
    /// driver, which changes with the system.
    #[serde(default)]
    pub systems: BTreeSet<u32>,
    /// In the order of use in the game: each one only needs those before it.
    pub packs: Vec<Pack>,
}

/// How close to this phone the ones an offer comes from are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// Another chip and another driver: most would be refused, or never used.
    Other,
    /// The same generation of chips, or the same driver.
    Close,
    Same,
}

/// Which recipes these are.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Subject {
    /// `steam-<number>`, or `exe-<fingerprint>` for the other games.
    pub app: String,
    /// Fingerprint of the program: an update changes the shaders.
    pub version: String,
    /// What translated Direct3D, as `dxvk-3.2.1`.
    pub stack: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    /// Only grows: an older manifest is not taken after a newer one.
    #[serde(default)]
    pub revision: u64,
    #[serde(flatten)]
    pub subject: Subject,
    pub offers: Vec<Offer>,
}

impl Subject {
    pub fn check(&self) -> Result<()> {
        let parts = [&self.app, &self.version, &self.stack];
        if parts.into_iter().all(|part| is_plain(part)) {
            Ok(())
        } else {
            Err(Error::BadManifest("name of the game".into()))
        }
    }

    /// Where the manifest is, from the root of the library.
    pub fn path(&self) -> String {
        format!("{}/{}/{}.json", self.app, self.version, self.stack)
    }
}

impl Pack {
    /// Where the pack of `subject` is, from the root of the library.
    pub fn path(&self, subject: &Subject) -> String {
        format!("{}/packs/{}.foz", subject.app, self.sha256)
    }
}

/// `content` as text, after its signature.
pub(crate) fn seal(content: &impl Serialize, key: &SigningKey) -> Result<String> {
    let json = serde_json::to_string_pretty(content)
        .map_err(|error| Error::BadManifest(error.to_string()))?;
    let signature = key.sign(json.as_bytes());
    Ok(format!("{PREFIX}{}\n{json}", hex(&signature.to_bytes())))
}

/// Reads what [`seal`] wrote, if one of `keys` signed it.
pub(crate) fn unseal<T: DeserializeOwned>(text: &str, keys: &[VerifyingKey]) -> Result<T> {
    let (signature, json) = text.split_once('\n').ok_or(Error::BadSignature)?;
    let signature = signature
        .trim_end()
        .strip_prefix(PREFIX)
        .and_then(unhex::<64>)
        .ok_or(Error::BadSignature)?;
    let signature = Signature::from_bytes(&signature);
    let is_right = |key: &VerifyingKey| key.verify_strict(json.as_bytes(), &signature).is_ok();
    if !keys.iter().any(is_right) {
        return Err(Error::BadSignature);
    }
    serde_json::from_str(json).map_err(|error| Error::BadManifest(error.to_string()))
}

impl Manifest {
    pub fn new(subject: Subject) -> Self {
        Self {
            schema: SCHEMA,
            revision: 0,
            subject,
            offers: Vec::new(),
        }
    }

    pub fn sign(&self, key: &SigningKey) -> Result<String> {
        seal(self, key)
    }

    /// Reads the manifest of `subject`, if it was signed with one of `keys`.
    pub fn open(text: &str, keys: &[VerifyingKey], subject: &Subject) -> Result<Self> {
        let bad = |reason: &str| Error::BadManifest(reason.into());
        let manifest: Self = unseal(text, keys)?;
        if manifest.schema != SCHEMA {
            return Err(bad("made for another version of DirectEC"));
        }
        // Otherwise the manifest of a game could be given for another one.
        if manifest.subject != *subject {
            return Err(bad("for another game"));
        }
        let mut packs = manifest.offers.iter().flat_map(|offer| &offer.packs);
        if packs.any(|pack| unhex::<32>(&pack.sha256).is_none()) {
            return Err(bad("name of a pack"));
        }
        Ok(manifest)
    }

    /// The best offer for this phone: same driver, or same generation of chips. The recipes
    /// are compiled here in any case; what others validated only makes it less likely that
    /// the driver refuses them.
    pub fn best(&self, profile: &Profile) -> Option<&Offer> {
        let count = |offer: &Offer| offer.packs.last().map_or(0, |pack| pack.pipelines);
        self.offers
            .iter()
            .filter(|offer| count(offer) > 0 && offer.fit(profile) > Fit::Other)
            .max_by_key(|offer| {
                (
                    offer.profile == *profile,
                    offer.profile.family == profile.family,
                    name(&offer.profile.driver) == name(&profile.driver),
                    count(offer),
                )
            })
    }
}

/// Of a driver, without its version.
fn name(driver: &str) -> &str {
    driver.split('-').next().unwrap_or_default()
}

impl Offer {
    pub fn fit(&self, profile: &Profile) -> Fit {
        if self.profile == *profile {
            Fit::Same
        } else if self.profile.family == profile.family
            || name(&self.profile.driver) == name(&profile.driver)
        {
            Fit::Close
        } else {
            Fit::Other
        }
    }
}

/// Exactly `N` bytes.
pub fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; N];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subject() -> Subject {
        Subject {
            app: "steam-329050".into(),
            version: "abc".into(),
            stack: "dxvk-3.2.1".into(),
        }
    }

    fn offer(family: &str, driver: &str, pipelines: u32) -> Offer {
        Offer {
            profile: Profile {
                family: family.into(),
                driver: driver.into(),
            },
            systems: BTreeSet::new(),
            packs: vec![Pack {
                sha256: "ab".repeat(32),
                bytes: 10,
                pipelines,
            }],
        }
    }

    #[test]
    fn only_what_the_keeper_signed_for_this_game_is_read() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let mut manifest = Manifest::new(subject());
        manifest.offers.push(offer("adreno-8xx", "qualcomm-1", 3));
        let text = manifest.sign(&key).unwrap();
        let public = key.verifying_key();
        let other = SigningKey::from_bytes(&[8; 32]).verifying_key();
        for keys in [&[public][..], &[other, public]] {
            assert_eq!(Manifest::open(&text, keys, &subject()).unwrap(), manifest);
        }

        let is_refused = |text: &str, key: &VerifyingKey| {
            matches!(
                Manifest::open(text, &[*key], &subject()),
                Err(Error::BadSignature)
            )
        };
        assert!(is_refused(
            &text.replace("\"bytes\": 10", "\"bytes\": 11"),
            &public
        ));
        assert!(is_refused(text.split_once('\n').unwrap().1, &public));
        assert!(is_refused("", &public));
        assert!(is_refused(&text, &other));
        assert!(Manifest::open(&text, &[], &subject()).is_err());

        let another = Subject {
            app: "steam-1".into(),
            ..subject()
        };
        assert!(matches!(
            Manifest::open(&text, &[public], &another),
            Err(Error::BadManifest(_))
        ));
        manifest.offers[0].packs[0].sha256 = "../../x".into();
        let text = manifest.sign(&key).unwrap();
        assert!(Manifest::open(&text, &[public], &subject()).is_err());
    }

    #[test]
    fn the_closest_phones_are_preferred() {
        let mut manifest = Manifest::new(subject());
        let mine = Profile {
            family: "adreno-8xx".into(),
            driver: "turnip-26.0".into(),
        };
        assert_eq!(manifest.best(&mine), None);
        let closer = [
            offer("adreno-8xx", "turnip-26.0", 0),
            offer("mali-g715", "arm-1", 900),
            offer("adreno-7xx", "turnip-26.0", 5),
            offer("adreno-8xx", "qualcomm-1", 800),
            offer("adreno-8xx", "turnip-25.3", 4),
            offer("adreno-8xx", "turnip-26.0", 2),
        ];
        for (index, offer) in closer.iter().enumerate() {
            manifest.offers.insert(0, offer.clone());
            let best = manifest.best(&mine);
            // Neither what is empty, nor what comes from another chip and another driver.
            assert_eq!(best, (index > 1).then_some(offer));
        }
        let fits: Vec<Fit> = closer.iter().map(|offer| offer.fit(&mine)).collect();
        assert_eq!(fits[..3], [Fit::Same, Fit::Other, Fit::Close]);
    }
}

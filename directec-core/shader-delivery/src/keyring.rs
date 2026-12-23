// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The keys that may sign what is published.
//!
//! The one of the workflow is on a server, so it may leak. Another one, the root, never
//! leaves the keeper of the library: it signs the list of the keys to trust. A new list
//! withdraws a key without a new version of the application.

use crate::manifest::{seal, unhex, unseal};
use crate::{Error, Result};
use ed25519_dalek::{SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Where the list is, from the root of the library.
pub const PATH: &str = "keys.json";
const SCHEMA: u32 = 1;
const MOST_KEYS: usize = 8;
const ROOT: &str = "3ad645dff077be850d4df2621f0ce3706a64cc71f8443369352eb0d3d0bbe519";
/// Trusted until a list says otherwise. Its other half is a secret of the repository.
const FIRST: &str = "50a968a4ea0760dcdd78ca915ebd42228c0b4867554dd3e9605275fa5ff6ce8d";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keyring {
    schema: u32,
    /// Only grows: an older list may trust a key that was withdrawn since.
    pub revision: u64,
    keys: Vec<String>,
}

fn key(text: &str) -> Option<VerifyingKey> {
    let key = VerifyingKey::from_bytes(&unhex(text)?).ok()?;
    (!key.is_weak()).then_some(key)
}

/// Who signs the lists.
///
/// # Panics
/// Never: a test reads it.
pub fn root() -> VerifyingKey {
    key(ROOT).expect("the key above is valid")
}

impl Default for Keyring {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            revision: 0,
            keys: vec![FIRST.into()],
        }
    }
}

impl Keyring {
    pub fn new(revision: u64, keys: Vec<String>) -> Result<Self> {
        let is_right = (1..=MOST_KEYS).contains(&keys.len());
        if !is_right || keys.iter().any(|text| key(text).is_none()) {
            return Err(Error::BadManifest("list of keys".into()));
        }
        Ok(Self {
            schema: SCHEMA,
            revision,
            keys,
        })
    }

    pub fn sign(&self, root: &SigningKey) -> Result<String> {
        seal(self, root)
    }

    pub fn open(text: &str, root: &VerifyingKey) -> Result<Self> {
        let list: Self = unseal(text, &[*root])?;
        if list.schema != SCHEMA {
            return Err(Error::BadManifest(
                "made for another version of DirectEC".into(),
            ));
        }
        Self::new(list.revision, list.keys)
    }

    /// The list kept in `path`, or the one of the application.
    pub fn kept(path: &Path, root: &VerifyingKey) -> Self {
        let text = std::fs::read_to_string(path).ok();
        text.and_then(|text| Self::open(&text, root).ok())
            .unwrap_or_default()
    }

    /// Keeps the list `text` in `path`, unless a newer one is there. Returns the newest.
    pub fn receive(path: &Path, text: &str, root: &VerifyingKey) -> Result<Self> {
        let list = Self::open(text, root)?;
        let kept = Self::kept(path, root);
        if list.revision <= kept.revision {
            return Ok(kept);
        }
        crate::replace(path, text.as_bytes())?;
        Ok(list)
    }

    pub fn trusted(&self) -> Vec<VerifyingKey> {
        self.keys.iter().filter_map(|text| key(text)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex;

    fn public(key: &SigningKey) -> String {
        hex(key.verifying_key().as_bytes())
    }

    #[test]
    fn a_key_is_withdrawn_by_the_root_alone_and_never_comes_back() {
        assert_eq!(Keyring::default().trusted().len(), 1);
        assert_ne!(Keyring::default().trusted()[0], root());
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("dsd/keys.json");
        let [boss, old, new] = [1, 2, 3].map(|seed| SigningKey::from_bytes(&[seed; 32]));
        let list = |revision, key: &SigningKey, signer: &SigningKey| {
            let list = Keyring::new(revision, vec![public(key)]).unwrap();
            list.sign(signer).unwrap()
        };
        let boss_key = boss.verifying_key();
        let receive = |text: &str| Keyring::receive(&path, text, &boss_key);
        let first = list(1, &old, &boss);
        assert_eq!(receive(&first).unwrap().trusted(), [old.verifying_key()]);
        // A key that leaked cannot name its successor.
        assert!(matches!(
            receive(&list(2, &old, &old)),
            Err(Error::BadSignature)
        ));
        let second = list(2, &new, &boss);
        assert_eq!(receive(&second).unwrap().revision, 2);
        assert_eq!(receive(&first).unwrap().trusted(), [new.verifying_key()]);
        assert_eq!(Keyring::kept(&path, &boss_key).revision, 2);
        // A damaged file is as no file.
        std::fs::write(&path, "damaged").unwrap();
        assert_eq!(Keyring::kept(&path, &boss_key), Keyring::default());
    }

    #[test]
    fn a_list_without_a_right_key_is_refused() {
        for keys in [vec![], vec!["ab".into()], vec!["00".repeat(32)]] {
            assert!(Keyring::new(1, keys).is_err());
        }
        assert!(Keyring::new(1, vec![ROOT.into(); MOST_KEYS + 1]).is_err());
    }
}

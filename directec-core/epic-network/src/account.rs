// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::service::decode;
use crate::{Epic, Error, Game, Result};
use directec_content::Ask;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const SIGN_IN: &str = "https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode";

const LAUNCHER: &str = "Basic MzRhMDJjZjhmNDQxNGUyOWIxNTkyMTg3NmRhMzZmOWE6ZGFhZmJjY2M3Mzc3NDUwMzlkZmZlNTNkOTRmYzc2Y2Y=";
const PROOFS: &str = ".egstore";
const MARGIN: u64 = 30 * 60;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub account: String,
    pub id: String,
    access: String,
    refresh: String,
    ends: u64,
    refresh_ends: u64,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Session")
    }
}

impl Session {
    pub(crate) fn authorization(&self) -> String {
        format!("bearer {}", self.access)
    }
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
    refresh_expires: u64,
    account_id: String,
    #[serde(rename = "displayName", default)]
    name: String,
}

#[derive(Deserialize)]
struct Exchange {
    code: String,
}

#[derive(Deserialize)]
struct Ownership {
    token: String,
}

fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs())
}

impl Epic {
    pub fn sign_in(&self, code: &str) -> Result<Session> {
        self.tokens(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("token_type", "eg1"),
        ])
    }

    pub fn renew(&self, session: &Session) -> Result<Option<Session>> {
        if session.ends > now() + MARGIN {
            return Ok(None);
        }
        if session.refresh_ends <= now() {
            return Err(Error::Refused("invalid_refresh_token".into()));
        }
        let new = self.tokens(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", &session.refresh),
            ("token_type", "eg1"),
        ])?;
        Ok(Some(new))
    }

    fn tokens(&self, form: &[(&str, &str)]) -> Result<Session> {
        let address = format!("{}/account/api/oauth/token", self.hosts.account);
        let new: Tokens = decode(&self.ask(&address, LAUNCHER, Ask::Form(form))?)?;
        let now = now();
        Ok(Session {
            account: if new.name.is_empty() {
                new.account_id.clone()
            } else {
                new.name
            },
            id: new.account_id,
            access: new.access_token,
            refresh: new.refresh_token,
            ends: now + new.expires_in,
            refresh_ends: now + new.refresh_expires,
        })
    }

    pub fn sign_out(&self, session: &Session) -> Result<()> {
        let service = format!("{}/account/api/oauth/sessions/kill", self.hosts.account);
        let address = format!("{service}/{}", session.access);
        self.ask(&address, &session.authorization(), Ask::Delete)?;
        Ok(())
    }

    pub fn greeting(
        &self,
        session: &Session,
        game: &Game,
        folder: &Path,
        locale: &str,
    ) -> Result<Vec<String>> {
        let address = format!("{}/account/api/oauth/exchange", self.hosts.account);
        let exchange: Exchange = self.json(session, &address, Ask::Get)?;
        let mut words = vec![
            "-AUTH_LOGIN=unused".into(),
            format!("-AUTH_PASSWORD={}", exchange.code),
            "-AUTH_TYPE=exchangecode".into(),
            format!("-epicapp={}", game.app),
            "-epicenv=Prod".into(),
            "-EpicPortal".into(),
            format!("-epicusername={}", session.account),
            format!("-epicuserid={}", session.id),
            format!("-epiclocale={locale}"),
            format!("-epicsandboxid={}", game.namespace),
        ];
        if let Some(proof) = self.ownership(session, game)? {
            let name = format!("{}{}.ovt", game.namespace, game.item);
            let place = folder.join(PROOFS);
            fs::create_dir_all(&place)?;
            fs::write(place.join(&name), proof)?;
            words.push(format!("-epicovt=G:\\{PROOFS}\\{name}"));
        }
        Ok(words)
    }

    fn ownership(&self, session: &Session, game: &Game) -> Result<Option<Vec<u8>>> {
        if !game.wants_proof {
            return Ok(None);
        }
        let address = format!(
            "{}/ecommerceintegration/api/public/platforms/EPIC/identities/{}/ownershipToken",
            self.hosts.commerce, session.id
        );
        let item = format!("{}:{}", game.namespace, game.item);
        let form = [("nsCatalogItemId", item.as_str())];
        let proof: Ownership = self.json(session, &address, Ask::Form(&form))?;
        Ok(Some(proof.token.into_bytes()))
    }
}

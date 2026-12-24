// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::content::is_plain;
use crate::service::decode;
use crate::{Epic, Error, Game, Result};
use directec_content::Ask;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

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

    pub fn presentation(&self, game: &Game, locale: &str) -> Vec<String> {
        vec![
            format!("-epicapp={}", game.app),
            "-epicenv=Prod".into(),
            "-EpicPortal".into(),
            format!("-epicusername={}", self.account),
            format!("-epicuserid={}", self.id),
            format!("-epiclocale={locale}"),
            format!("-epicsandboxid={}", game.namespace),
        ]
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
        ];
        words.extend(session.presentation(game, locale));
        if let Some(proof) = self.ownership(session, game)? {
            let name = format!("{}{}.ovt", game.namespace, game.item);
            if !is_plain(&name) {
                return Err(Error::Unexpected("the proof has no name".into()));
            }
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::service::fake::{refusal, Store};

    pub fn session() -> Session {
        Session {
            account: "Otter".into(),
            id: "a1".into(),
            access: "access-1".into(),
            refresh: "refresh-1".into(),
            ends: now() + 2 * MARGIN,
            refresh_ends: now() + 4 * MARGIN,
        }
    }

    pub fn game() -> Game {
        serde_json::from_str(
            r#"{"app":"Fish","namespace":"n1","item":"i1","name":"Fish","version":"1","folder":"Fish",
                "cover":null,"banner":null,"is_offline":true,"wants_proof":false,
                "other_launcher":null,"extensions":[]}"#,
        )
        .unwrap()
    }

    fn tokens() -> Vec<u8> {
        br#"{"access_token":"access-2","refresh_token":"refresh-2","expires_in":7200,
            "refresh_expires":28800,"account_id":"a1","displayName":"Otter","token_type":"bearer"}"#
            .to_vec()
    }

    #[test]
    fn a_code_gives_a_session() {
        let store = Store::open(|_| (200, tokens()));
        let session = store.epic().sign_in("c&1").unwrap();
        assert_eq!((&*session.account, &*session.id), ("Otter", "a1"));
        assert_eq!(session.authorization(), "bearer access-2");
        assert_eq!(format!("{session:?}"), "Session");
        let asked = &store.asked()[0];
        assert_eq!(asked.line, "POST /account/api/oauth/token");
        assert_eq!(asked.authorization, LAUNCHER);
        assert_eq!(
            asked.body,
            "grant_type=authorization_code&code=c%261&token_type=eg1"
        );
        let kept = serde_json::to_string(&session).unwrap();
        assert!(serde_json::from_str::<Session>(&kept).unwrap() == session);
    }

    #[test]
    fn a_refusal_says_why() {
        for (status, code, name) in [
            (
                400,
                "account.oauth.authorization_code_not_found",
                "wrong-code",
            ),
            (400, "oauth.corrective_action_required", "epic-asks"),
            (
                400,
                "account.auth_token.invalid_refresh_token",
                "sign-in-expired",
            ),
            (403, "common.missing_permission", "epic-refused"),
        ] {
            let store = Store::open(move |_| (status, refusal(code)));
            let error = store.epic().sign_in("c1").unwrap_err();
            assert_eq!(error.name(), name, "{code}");
        }
        let down = Store::open(|_| (503, b"<html>".to_vec()));
        assert_eq!(down.epic().sign_in("c1").unwrap_err().name(), "offline");
    }

    #[test]
    fn an_answer_that_is_not_understood_is_not_repeated() {
        let store = Store::open(|_| {
            (
                200,
                br#"{"access_token":"hidden","expires_in":"x"}"#.to_vec(),
            )
        });
        let error = store.epic().sign_in("c1").unwrap_err();
        assert_eq!(error.name(), "store-changed");
        assert!(!format!("{error} {error:?}").contains("hidden"));
    }

    #[test]
    fn a_session_is_renewed_when_it_ends() {
        let store = Store::open(|_| (200, tokens()));
        let epic = store.epic();
        assert!(epic.renew(&session()).unwrap().is_none());
        let mut over = session();
        over.refresh_ends = now();
        assert!(epic.renew(&over).unwrap().is_none());
        over.ends = now() + MARGIN / 2;
        assert_eq!(epic.renew(&over).unwrap_err().name(), "sign-in-expired");
        assert!(store.asked().is_empty());

        let mut old = session();
        old.ends = now() + MARGIN / 2;
        let new = epic.renew(&old).unwrap().unwrap();
        assert_eq!((&*new.access, &*new.refresh), ("access-2", "refresh-2"));
        assert!(new.ends > now() + 7000 && new.refresh_ends > now() + 28000);
        let body = &store.asked()[0].body;
        assert_eq!(
            body,
            "grant_type=refresh_token&refresh_token=refresh-1&token_type=eg1"
        );
    }

    #[test]
    fn leaving_is_told_to_epic() {
        let store = Store::open(|_| (204, Vec::new()));
        store.epic().sign_out(&session()).unwrap();
        let asked = &store.asked()[0];
        assert_eq!(
            asked.line,
            "DELETE /account/api/oauth/sessions/kill/access-1"
        );
        assert_eq!(asked.authorization, "bearer access-1");
    }

    #[test]
    fn a_game_is_told_who_plays() {
        let store = Store::open(|asked| match asked.line.split('/').next_back().unwrap() {
            "exchange" => (200, br#"{"expiresInSeconds":299,"code":"e1"}"#.to_vec()),
            "ownershipToken" => (200, br#"{"token":"proof"}"#.to_vec()),
            _ => (404, Vec::new()),
        });
        let folder = tempfile::tempdir().unwrap();
        let mut game = game();
        let epic = store.epic();
        let words = epic
            .greeting(&session(), &game, folder.path(), "fr")
            .unwrap();
        assert_eq!(
            words,
            [
                "-AUTH_LOGIN=unused",
                "-AUTH_PASSWORD=e1",
                "-AUTH_TYPE=exchangecode",
                "-epicapp=Fish",
                "-epicenv=Prod",
                "-EpicPortal",
                "-epicusername=Otter",
                "-epicuserid=a1",
                "-epiclocale=fr",
                "-epicsandboxid=n1",
            ]
        );
        assert_eq!(session().presentation(&game, "fr"), words[3..]);
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);

        game.wants_proof = true;
        let words = epic
            .greeting(&session(), &game, folder.path(), "fr")
            .unwrap();
        assert_eq!(words[10], "-epicovt=G:\\.egstore\\n1i1.ovt");
        let proof = std::fs::read(folder.path().join(".egstore/n1i1.ovt")).unwrap();
        assert_eq!(proof, b"proof");
        let last = store.asked().pop().unwrap();
        assert_eq!(last.body, "nsCatalogItemId=n1%3Ai1");

        game.namespace = "../n1".into();
        let refused = epic.greeting(&session(), &game, folder.path(), "fr");
        assert!(matches!(refused, Err(Error::Unexpected(_))));
        assert!(!folder.path().join("n1i1.ovt").exists());
    }
}

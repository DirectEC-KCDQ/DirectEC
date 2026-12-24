// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::messages as m;
use crate::{Client, Code, Error, Result};
use directec_steam::handover;
use rand_core::RngCore;
use rsa::{BigUint, Pkcs1v15Encrypt, RsaPublicKey};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const STEAM_CLIENT: i32 = 1;
const PERSISTENT: i32 = 1;
const SITE: &str = "Client";
const SYSTEM: i32 = 20;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub account: String,
    pub token: String,
}

impl Session {
    pub fn id(&self) -> Option<u64> {
        #[derive(Deserialize)]
        struct Claims {
            sub: String,
        }
        let claims = from_base64_url(self.token.split('.').nth(1)?)?;
        let claims: Claims = serde_json::from_slice(&claims).ok()?;
        claims.sub.parse().ok()
    }

    pub fn hand_over(&self, root: &Path, local: &Path) -> io::Result<bool> {
        let id = self
            .id()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "unknown token"))?;
        let account = handover::Account {
            name: &self.account,
            id,
            token: &self.token,
        };
        let mut salt = [0; 16];
        rand_core::OsRng.fill_bytes(&mut salt);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        handover::hand_over(root, local, &account, &salt, now.as_secs())
    }
}

fn from_base64_url(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut value, mut bits) = (0u32, 0);
    for letter in text.bytes() {
        let digit = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        value = value << 6 | u32::from(digit);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((value >> bits) as u8);
            value &= (1 << bits) - 1;
        }
    }
    Some(bytes)
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Session")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GuardKind {
    Email,
    Application,
    Approval,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Guard {
    pub kind: GuardKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Waiting {
        address: Option<String>,
        is_seen: bool,
    },
    Done(Session),
}

pub struct SignIn {
    client: Client,
    number: u64,
    request: Vec<u8>,
    steam_id: u64,
    pub interval: Duration,
    pub address: Option<String>,
    pub guards: Vec<Guard>,
}

fn device(name: &str) -> m::Device {
    m::Device {
        name: Some(name.into()),
        platform: Some(STEAM_CLIENT),
        system: Some(SYSTEM),
    }
}

fn interval(seconds: Option<f32>) -> Duration {
    Duration::from_secs_f32(
        seconds
            .filter(|s| s.is_finite())
            .unwrap_or(5.0)
            .clamp(1.0, 30.0),
    )
}

fn missing(what: &str) -> Error {
    Error::Unexpected(format!("no {what}"))
}

fn encrypted(password: &str, key: &m::PasswordKeyAnswer) -> Result<String> {
    let number = |text: &Option<String>| {
        let text = text.as_deref().unwrap_or_default();
        BigUint::parse_bytes(text.as_bytes(), 16).ok_or_else(|| missing("key"))
    };
    let key = RsaPublicKey::new(number(&key.modulus)?, number(&key.exponent)?)
        .map_err(|error| Error::Unexpected(error.to_string()))?;
    let bytes = key
        .encrypt(&mut rand_core::OsRng, Pkcs1v15Encrypt, password.as_bytes())
        .map_err(|error| Error::Unexpected(error.to_string()))?;
    Ok(base64(&bytes))
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for group in bytes.chunks(3) {
        let value = (0..3).fold(0, |v, at| v << 8 | u32::from(*group.get(at).unwrap_or(&0)));
        for at in 0..4 {
            if at <= group.len() {
                text.push(char::from(LETTERS[(value >> (18 - 6 * at)) as usize & 63]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

impl SignIn {
    pub fn by_application(mut client: Client, name: &str) -> Result<Self> {
        let question = m::SignInByCode {
            device_name: Some(name.into()),
            platform: Some(STEAM_CLIENT),
            device: Some(device(name)),
            site: Some(SITE.into()),
        };
        let answer: m::SignInByCodeAnswer =
            client.call("Authentication.BeginAuthSessionViaQR#1", &question)?;
        Ok(Self {
            client,
            number: answer.client.ok_or_else(|| missing("number"))?,
            request: answer.request.ok_or_else(|| missing("request"))?,
            steam_id: 0,
            interval: interval(answer.interval),
            address: answer.address,
            guards: Vec::new(),
        })
    }

    pub fn by_password(
        mut client: Client,
        name: &str,
        account: &str,
        password: &str,
    ) -> Result<Self> {
        let account = account.trim();
        let key: m::PasswordKeyAnswer = client.call(
            "Authentication.GetPasswordRSAPublicKey#1",
            &m::PasswordKey {
                account: Some(account.into()),
            },
        )?;
        let question = m::SignInByPassword {
            device_name: Some(name.into()),
            account: Some(account.into()),
            password: Some(encrypted(password, &key)?),
            key_time: key.time,
            remember: Some(true),
            platform: Some(STEAM_CLIENT),
            persistence: Some(PERSISTENT),
            site: Some(SITE.into()),
            device: Some(device(name)),
        };
        let answer: m::SignInByPasswordAnswer =
            client.call("Authentication.BeginAuthSessionViaCredentials#1", &question)?;
        let guards = answer.guards.iter().filter_map(|guard| {
            let kind = match guard.kind? {
                2 => GuardKind::Email,
                3 => GuardKind::Application,
                4 | 5 => GuardKind::Approval,
                _ => return None,
            };
            Some(Guard {
                kind,
                detail: guard.detail.clone().unwrap_or_default(),
            })
        });
        Ok(Self {
            client,
            number: answer.client.ok_or_else(|| missing("number"))?,
            request: answer.request.ok_or_else(|| missing("request"))?,
            steam_id: answer.steam_id.unwrap_or(0),
            interval: interval(answer.interval),
            address: None,
            guards: guards.collect(),
        })
    }

    pub fn go_on_with(&mut self, client: Client) {
        self.client = client;
    }

    pub fn confirm(&mut self, kind: GuardKind, code: &str) -> Result<()> {
        let kind = match kind {
            GuardKind::Email => 2,
            GuardKind::Application => 3,
            GuardKind::Approval => return Ok(()),
        };
        let question = m::GuardCode {
            client: Some(self.number),
            steam_id: Some(self.steam_id),
            code: Some(code.trim().to_uppercase()),
            kind: Some(kind),
        };
        let method = "Authentication.UpdateAuthSessionWithSteamGuardCode#1";
        match self.client.call::<m::Empty>(method, &question) {
            Err(Error::Steam(Code::DUPLICATE_REQUEST, _)) => Ok(()),
            answer => answer.map(drop),
        }
    }

    pub fn step(&mut self) -> Result<Step> {
        let question = m::SignInState {
            client: Some(self.number),
            request: Some(self.request.clone()),
        };
        let answer: m::SignInStateAnswer =
            (self.client).call("Authentication.PollAuthSessionStatus#1", &question)?;
        if let Some(token) = answer.refresh_token.filter(|token| !token.is_empty()) {
            let account = answer.account.ok_or_else(|| missing("account"))?;
            return Ok(Step::Done(Session { account, token }));
        }
        if let Some(number) = answer.new_client {
            self.number = number;
        }
        if answer.new_address.is_some() {
            self.address = answer.new_address;
        }
        Ok(Step::Waiting {
            address: self.address.clone(),
            is_seen: answer.is_seen.unwrap_or(false),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::tests::{client, reply};
    use crate::client::Packet;
    use crate::messages::kind;
    use prost::Message;
    use rsa::traits::PublicKeyParts;
    use rsa::RsaPrivateKey;
    use std::sync::{Arc, Mutex};

    fn service(question: &Packet) -> &str {
        question.header.method.as_deref().unwrap_or_default()
    }

    #[test]
    fn the_number_of_the_account_is_in_its_token() {
        let session = |token: &str| Session {
            account: "otter".into(),
            token: token.into(),
        };
        let token = "e30.eyJpc3MiOiJzdGVhbSIsInN1YiI6Ijc2NTYxMTk3OTYwMjY1NzI5In0.c2ln";
        assert_eq!(session(token).id(), Some(76_561_197_960_265_729));
        for damaged in ["", "secret", "a.!.b", "a.e30.b"] {
            assert_eq!(session(damaged).id(), None);
        }
        let folder = tempfile::tempdir().unwrap();
        let (root, local) = (folder.path().join("a"), folder.path().join("b"));
        assert!(session("secret").hand_over(&root, &local).is_err());
        assert!(session(token).hand_over(&root, &local).unwrap());
        assert!(!session(token).hand_over(&root, &local).unwrap());
        assert!(root.join("config/loginusers.vdf").exists());
    }

    #[test]
    fn the_application_of_steam_signs_in() {
        let mut polls = 0;
        let script = move |question: &Packet| match service(question) {
            "Authentication.BeginAuthSessionViaQR#1" => {
                assert_eq!(question.kind, kind::SERVICE_CALL_SIGNED_OUT);
                let answer = m::SignInByCodeAnswer {
                    client: Some(1),
                    address: Some("https://s.team/q/1/2".into()),
                    request: Some(vec![9]),
                    interval: Some(0.1),
                };
                vec![reply(question, kind::SERVICE_ANSWER, &answer)]
            }
            "Authentication.PollAuthSessionStatus#1" => {
                let asked = m::SignInState::decode(&*question.body).unwrap();
                polls += 1;
                let answer = if polls == 1 {
                    assert_eq!(asked.client, Some(1));
                    m::SignInStateAnswer {
                        new_client: Some(2),
                        new_address: Some("https://s.team/q/1/3".into()),
                        ..Default::default()
                    }
                } else {
                    assert_eq!(asked.client, Some(2));
                    m::SignInStateAnswer {
                        refresh_token: Some("token".into()),
                        account: Some("otter".into()),
                        ..Default::default()
                    }
                };
                vec![reply(question, kind::SERVICE_ANSWER, &answer)]
            }
            _ => Vec::new(),
        };
        let (client, _) = client(Box::new(script));
        let mut sign_in = SignIn::by_application(client, "phone").unwrap();
        assert_eq!(sign_in.address.as_deref(), Some("https://s.team/q/1/2"));
        assert_eq!(sign_in.interval, Duration::from_secs(1));
        let waiting = Step::Waiting {
            address: Some("https://s.team/q/1/3".into()),
            is_seen: false,
        };
        assert_eq!(sign_in.step().unwrap(), waiting);
        let Step::Done(session) = sign_in.step().unwrap() else {
            panic!("still waiting");
        };
        assert_eq!((&*session.account, &*session.token), ("otter", "token"));
        assert_eq!(format!("{session:?}"), "Session");
    }

    #[test]
    fn a_password_only_leaves_encrypted() {
        let key = RsaPrivateKey::new(&mut rand_core::OsRng, 1024).unwrap();
        let answer = m::PasswordKeyAnswer {
            modulus: Some(key.n().to_str_radix(16)),
            exponent: Some(key.e().to_str_radix(16)),
            time: Some(5),
        };
        let codes = Arc::new(Mutex::new(Vec::new()));
        let seen = codes.clone();
        let script = move |question: &Packet| match service(question) {
            "Authentication.GetPasswordRSAPublicKey#1" => {
                vec![reply(question, kind::SERVICE_ANSWER, &answer)]
            }
            "Authentication.BeginAuthSessionViaCredentials#1" => {
                let guard = |kind, detail: &str| m::Confirmation {
                    kind: Some(kind),
                    detail: Some(detail.into()),
                };
                let answer = m::SignInByPasswordAnswer {
                    client: Some(1),
                    request: Some(vec![9]),
                    guards: vec![guard(2, "otter.com"), guard(6, "")],
                    steam_id: Some(42),
                    ..Default::default()
                };
                vec![reply(question, kind::SERVICE_ANSWER, &answer)]
            }
            "Authentication.UpdateAuthSessionWithSteamGuardCode#1" => {
                let code = m::GuardCode::decode(&*question.body).unwrap();
                seen.lock()
                    .unwrap()
                    .push((code.code, code.kind, code.steam_id));
                vec![reply(question, kind::SERVICE_ANSWER, &m::Empty {})]
            }
            _ => Vec::new(),
        };
        let (client, asked) = client(Box::new(script));
        let mut sign_in = SignIn::by_password(client, "phone", " otter ", "s3cret pass").unwrap();
        let email = Guard {
            kind: GuardKind::Email,
            detail: "otter.com".into(),
        };
        assert_eq!(sign_in.guards, [email]);
        sign_in.confirm(GuardKind::Email, " ab12c\n").unwrap();
        let sent = codes.lock().unwrap().remove(0);
        assert_eq!(sent, (Some("AB12C".into()), Some(2), Some(42)));

        let asked = asked.lock().unwrap();
        let is_clear = |packet: &Packet| packet.body.windows(6).any(|part| part == b"s3cret");
        assert!(!asked.iter().any(is_clear));
        let sent = m::SignInByPassword::decode(&*asked[2].body).unwrap();
        assert_eq!(sent.account.as_deref(), Some("otter"));
        assert_eq!(sent.password.unwrap().len(), 172);
    }

    #[test]
    fn base64_is_the_usual_one() {
        for (bytes, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
        ] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
        assert_eq!(base64(&[0xFB, 0xFF]), "+/8=");
    }
}

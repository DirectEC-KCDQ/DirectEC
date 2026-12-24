// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Error, Result, Session};
use directec_content::{Ask, Web};
use serde::de::DeserializeOwned;
use serde::Deserialize;

const LAUNCHER: &str =
    "UELauncher/17.0.1-37584233+++Portal+Release-Live Windows/10.0.19043.1.0.64bit";
const UNAUTHORIZED: u16 = 401;

#[derive(Debug, Clone)]
pub struct Hosts {
    pub account: String,
    pub launcher: String,
    pub catalog: String,
    pub commerce: String,
}

impl Default for Hosts {
    fn default() -> Self {
        let host = |name| format!("https://{name}.ol.epicgames.com");
        Self {
            account: host("account-public-service-prod03"),
            launcher: host("launcher-public-service-prod06"),
            catalog: host("catalog-public-service-prod06"),
            commerce: host("ecommerceintegration-public-service-ecomprod02"),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Refusal {
    error_code: String,
}

#[derive(Clone)]
pub struct Epic {
    pub(crate) web: Web,
    pub(crate) hosts: Hosts,
}

impl Epic {
    pub fn new(connections: usize) -> Self {
        Self::at(Hosts::default(), connections)
    }

    pub fn at(hosts: Hosts, connections: usize) -> Self {
        Self {
            web: Web::new(connections),
            hosts,
        }
    }

    pub(crate) fn ask(&self, address: &str, authorization: &str, ask: Ask) -> Result<Vec<u8>> {
        let headers = [("Authorization", authorization), ("User-Agent", LAUNCHER)];
        let (status, body) = self.web.ask(address, &headers, ask)?;
        if (200..300).contains(&status) {
            return Ok(body);
        }
        match serde_json::from_slice::<Refusal>(&body) {
            Ok(refusal) => Err(Error::Refused(refusal.error_code)),
            Err(_) if status == UNAUTHORIZED => Err(Error::Refused("invalid_token".into())),
            Err(_) => {
                Err(directec_content::Error::Network(format!("Epic answers {status}")).into())
            }
        }
    }

    pub(crate) fn json<T: DeserializeOwned>(
        &self,
        session: &Session,
        address: &str,
        ask: Ask,
    ) -> Result<T> {
        let body = self.ask(address, &session.authorization(), ask)?;
        decode(&body)
    }
}

pub(crate) fn decode<T: DeserializeOwned>(body: &[u8]) -> Result<T> {
    serde_json::from_slice(body).map_err(|error| {
        let (line, column) = (error.line(), error.column());
        Error::Unexpected(format!("{:?} at {line}:{column}", error.classify()))
    })
}

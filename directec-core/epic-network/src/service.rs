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

#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone, Default)]
    pub struct Asked {
        pub line: String,
        pub authorization: String,
        pub body: String,
    }

    pub struct Store {
        pub address: String,
        asked: Arc<Mutex<Vec<Asked>>>,
    }

    fn heard(stream: &TcpStream) -> Option<Asked> {
        let mut reader = BufReader::new(stream);
        let mut asked = Asked::default();
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        asked.line = line.trim_end().strip_suffix(" HTTP/1.1")?.to_owned();
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).ok()?;
            let Some((name, value)) = line.trim_end().split_once(": ") else {
                break;
            };
            match &*name.to_lowercase() {
                "authorization" => asked.authorization = value.to_owned(),
                "content-length" => length = value.parse().ok()?,
                _ => {}
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).ok()?;
        asked.body = String::from_utf8(body).ok()?;
        Some(asked)
    }

    impl Store {
        pub fn open(answer: impl Fn(&Asked) -> (u16, Vec<u8>) + Send + Sync + 'static) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", listener.local_addr().unwrap());
            let asked = Arc::new(Mutex::new(Vec::new()));
            let all = asked.clone();
            let answer = Arc::new(answer);
            std::thread::spawn(move || {
                for mut stream in listener.incoming().flatten() {
                    let (all, answer) = (all.clone(), answer.clone());
                    std::thread::spawn(move || {
                        let Some(asked) = heard(&stream) else { return };
                        let (status, body) = answer(&asked);
                        all.lock().unwrap().push(asked);
                        let head = format!(
                            "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(&[head.as_bytes(), &body].concat());
                    });
                }
            });
            Self { address, asked }
        }

        pub fn epic(&self) -> Epic {
            let host = || self.address.clone();
            let hosts = Hosts {
                account: host(),
                launcher: host(),
                catalog: host(),
                commerce: host(),
            };
            Epic::at(hosts, 2)
        }

        pub fn asked(&self) -> Vec<Asked> {
            self.asked.lock().unwrap().clone()
        }
    }

    pub fn refusal(code: &str) -> Vec<u8> {
        format!(r#"{{"errorCode":"errors.com.epicgames.{code}","errorMessage":"No."}}"#).into()
    }
}

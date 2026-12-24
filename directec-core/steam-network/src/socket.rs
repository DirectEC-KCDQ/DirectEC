// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Error, Result, Web};
use serde::Deserialize;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

const DIRECTORY: &str = "https://api.steampowered.com/ISteamDirectory/GetCMListForConnect/v1/?cellid=0&cmtype=websockets&maxcount=20";
const KNOWN: [&str; 2] = [
    "cmp1-fra1.steamserver.net:443",
    "ext1-ams1.steamserver.net:443",
];
const TRIES: usize = 5;
const CONNECTION_LIMIT: Duration = Duration::from_secs(8);
const ANSWER_LIMIT: Duration = Duration::from_secs(30);

pub trait Line: Send {
    fn send(&mut self, message: Vec<u8>) -> Result<()>;
    fn receive(&mut self) -> Result<Vec<u8>>;
}

fn network(error: impl std::fmt::Display) -> Error {
    Error::Network(error.to_string())
}

fn servers() -> Vec<String> {
    #[derive(Deserialize)]
    struct Answer {
        response: Response,
    }
    #[derive(Deserialize)]
    struct Response {
        serverlist: Vec<Server>,
    }
    #[derive(Deserialize)]
    struct Server {
        endpoint: String,
        realm: String,
    }
    let list = Web::new(1).get(DIRECTORY).ok();
    let answer = list.and_then(|(_, body)| serde_json::from_slice::<Answer>(&body).ok());
    let found = answer.map(|answer| answer.response.serverlist);
    let found = found
        .into_iter()
        .flatten()
        .filter(|s| s.realm == "steamglobal");
    (found.map(|server| server.endpoint))
        .chain(KNOWN.map(str::to_owned))
        .collect()
}

pub fn connect() -> Result<Box<dyn Line>> {
    let mut failure = Error::Network("no server".into());
    for server in servers().iter().take(TRIES) {
        match open(server) {
            Ok(socket) => return Ok(Box::new(socket)),
            Err(error) => failure = error,
        }
    }
    Err(failure)
}

fn open(server: &str) -> Result<WebSocket<MaybeTlsStream<TcpStream>>> {
    let mut failure = Error::Network(format!("{server}: no address"));
    for address in server.to_socket_addrs().map_err(network)? {
        let stream = match TcpStream::connect_timeout(&address, CONNECTION_LIMIT) {
            Ok(stream) => stream,
            Err(error) => {
                failure = network(error);
                continue;
            }
        };
        stream
            .set_read_timeout(Some(ANSWER_LIMIT))
            .map_err(network)?;
        stream
            .set_write_timeout(Some(ANSWER_LIMIT))
            .map_err(network)?;
        stream.set_nodelay(true).map_err(network)?;
        let (socket, _) = tungstenite::client_tls(format!("wss://{server}/cmsocket/"), stream)
            .map_err(network)?;
        return Ok(socket);
    }
    Err(failure)
}

impl Line for WebSocket<MaybeTlsStream<TcpStream>> {
    fn send(&mut self, message: Vec<u8>) -> Result<()> {
        WebSocket::send(self, Message::Binary(message.into())).map_err(network)
    }

    fn receive(&mut self) -> Result<Vec<u8>> {
        loop {
            match self.read().map_err(network)? {
                Message::Binary(bytes) => return Ok(bytes.into()),
                Message::Close(_) => return Err(Error::Network("closed by Steam".into())),
                _ => {}
            }
        }
    }
}

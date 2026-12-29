// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::{Error, Result, Web};
use serde::Deserialize;
use std::io;
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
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
    fn take(&mut self) -> Result<Option<Vec<u8>>>;
    fn ear(&self) -> Result<Box<dyn Ear>>;
    fn close(&mut self);
}

pub trait Ear: Send {
    fn wait(&self, limit: Duration) -> Result<()>;
}

const AT_ONCE: Duration = Duration::from_millis(1);

impl Ear for TcpStream {
    fn wait(&self, limit: Duration) -> Result<()> {
        self.set_read_timeout(Some(limit.max(AT_ONCE)))
            .map_err(network)?;
        match self.peek(&mut [0]) {
            Err(error) if !is_late(&error) => Err(network(error)),
            _ => Ok(()),
        }
    }
}

fn is_late(error: &io::Error) -> bool {
    use io::ErrorKind::{Interrupted, TimedOut, WouldBlock};
    matches!(error.kind(), WouldBlock | TimedOut | Interrupted)
}

fn stream(socket: &WebSocket<MaybeTlsStream<TcpStream>>) -> Result<&TcpStream> {
    match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => Ok(stream),
        MaybeTlsStream::Rustls(stream) => Ok(stream.get_ref()),
        _ => Err(Error::Network("unknown line".into())),
    }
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
    let mut endpoints = Vec::new();
    for server in found.map(|server| server.endpoint) {
        if !endpoints.contains(&server) {
            endpoints.push(server);
        }
        if endpoints.len() >= TRIES {
            break;
        }
    }
    for server in KNOWN.map(str::to_owned) {
        if !endpoints.contains(&server) {
            endpoints.push(server);
        }
    }
    endpoints
}

pub fn connect() -> Result<Box<dyn Line>> {
    let mut failure = Error::Network("no server".into());
    for server in &servers() {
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

    fn take(&mut self) -> Result<Option<Vec<u8>>> {
        stream(self)?
            .set_read_timeout(Some(AT_ONCE))
            .map_err(network)?;
        loop {
            match self.read() {
                Ok(Message::Binary(bytes)) => return Ok(Some(bytes.into())),
                Ok(Message::Close(_)) => return Err(Error::Network("closed by Steam".into())),
                Ok(_) => {}
                Err(tungstenite::Error::Io(error)) if is_late(&error) => return Ok(None),
                Err(error) => return Err(network(error)),
            }
        }
    }

    fn ear(&self) -> Result<Box<dyn Ear>> {
        Ok(Box::new(stream(self)?.try_clone().map_err(network)?))
    }

    fn close(&mut self) {
        let _ = stream(self).map(|stream| stream.shutdown(Shutdown::Both));
    }
}

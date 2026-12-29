// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::{Error, Result};
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const LARGEST: u64 = 512 << 20;
const AT_ONCE: u64 = 64 << 10;

#[derive(Debug, Clone, Copy)]
pub enum Ask<'a> {
    Get,
    Form(&'a [(&'a str, &'a str)]),
    Delete,
}

#[derive(Clone)]
pub struct Web {
    agent: Arc<Mutex<ureq::Agent>>,
    connections: usize,
}

fn agent(connections: usize) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .timeout_recv_body(Some(Duration::from_secs(120)))
        .max_idle_connections(2 * connections)
        .max_idle_connections_per_host(connections)
        .http_status_as_error(false)
        .user_agent("DirectEC")
        .build()
        .into()
}

fn with<B>(request: ureq::RequestBuilder<B>, headers: &[(&str, &str)]) -> ureq::RequestBuilder<B> {
    (headers.iter()).fold(request, |request, (name, value)| {
        request.header(*name, *value)
    })
}

impl Web {
    pub fn new(connections: usize) -> Self {
        Self {
            agent: Arc::new(Mutex::new(agent(connections))),
            connections,
        }
    }

    fn agent(&self) -> ureq::Agent {
        let agent = self.agent.lock().unwrap_or_else(PoisonError::into_inner);
        agent.clone()
    }

    pub fn hang_up(&self) {
        let new = agent(self.connections);
        let mut agent = self.agent.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *agent, new).shutdown();
    }

    pub fn open(&self, address: &str, from: u64) -> Result<(u16, Box<dyn Read>)> {
        self.open_file(address, from, None)
    }

    pub fn open_file(
        &self,
        address: &str,
        from: u64,
        limit: Option<Duration>,
    ) -> Result<(u16, Box<dyn Read>)> {
        let mut request = self.agent().get(address);
        if let Some(limit) = limit {
            request = request.config().timeout_recv_body(Some(limit)).build();
        }
        if from > 0 {
            request = request.header("Range", format!("bytes={from}-"));
        }
        let answer = request
            .call()
            .map_err(|error| Error::Network(error.to_string()))?;
        let status = answer.status().as_u16();
        if status == 206 && limit.is_some() {
            let range = answer
                .headers()
                .get("Content-Range")
                .and_then(|value| value.to_str().ok());
            let start = range
                .and_then(|value| value.strip_prefix("bytes "))
                .and_then(|value| value.split_once('-'))
                .and_then(|(start, _)| start.parse::<u64>().ok());
            if start != Some(from) {
                return Err(Error::Network("unexpected range".into()));
            }
        }
        Ok((status, Box::new(answer.into_body().into_reader())))
    }

    pub fn ask(&self, address: &str, headers: &[(&str, &str)], ask: Ask) -> Result<(u16, Vec<u8>)> {
        let agent = self.agent();
        let answer = match ask {
            Ask::Get => with(agent.get(address), headers).call(),
            Ask::Form(form) => with(agent.post(address), headers).send_form(form.iter().copied()),
            Ask::Delete => with(agent.delete(address), headers).call(),
        };
        let mut answer = answer.map_err(|error| Error::Network(error.to_string()))?;
        let body = answer.body_mut().with_config().limit(LARGEST);
        let body = (body.read_to_vec()).map_err(|error| Error::Network(error.to_string()))?;
        Ok((answer.status().as_u16(), body))
    }

    pub fn get(&self, address: &str) -> Result<(u16, Vec<u8>)> {
        self.follow(address, &AtomicU64::new(0))
    }

    pub fn follow(&self, address: &str, received: &AtomicU64) -> Result<(u16, Vec<u8>)> {
        let mut answer = (self.agent().get(address).call())
            .map_err(|error| Error::Network(error.to_string()))?;
        let status = answer.status().as_u16();
        if status != 200 {
            return Ok((status, Vec::new()));
        }
        let length = answer.body().content_length().unwrap_or(0).min(LARGEST);
        let mut body = Vec::with_capacity(length as usize);
        let mut reader = answer.body_mut().with_config().limit(LARGEST).reader();
        loop {
            let read = (&mut reader).take(AT_ONCE).read_to_end(&mut body);
            match read.map_err(|error| Error::Network(error.to_string()))? {
                0 => return Ok((status, body)),
                count => received.fetch_add(count as u64, Ordering::Relaxed),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};
    #[cfg(unix)]
    use std::time::Instant;

    fn server(answer: &'static [u8]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut open: Vec<TcpStream> = Vec::new();
            for mut stream in listener.incoming().flatten() {
                let _ = stream.read(&mut [0; 2048]);
                stream.write_all(answer).unwrap();
                open.push(stream);
            }
        });
        address
    }

    #[test]
    fn a_refusal_says_why() {
        let address = server(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 3\r\n\r\nwhy");
        let refused = (400, b"why".to_vec());
        for ask in [Ask::Get, Ask::Form(&[("code", "a&b")]), Ask::Delete] {
            let answer = Web::new(1).ask(&address, &[("X", "1")], ask).unwrap();
            assert_eq!(answer, refused);
        }
        assert_eq!(Web::new(1).get(&address).unwrap(), (400, Vec::new()));
    }

    #[test]
    fn what_comes_is_counted() {
        let address = server(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello");
        let received = AtomicU64::new(2);
        let answer = Web::new(1).follow(&address, &received).unwrap();
        assert_eq!(answer, (200, b"hello".to_vec()));
        assert_eq!(received.into_inner(), 7);
    }

    #[cfg(unix)]
    #[test]
    fn a_silent_server_can_be_left() {
        let address = server(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhe");
        let web = Web::new(1);
        let start = Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(200));
                web.hang_up();
            });
            assert!(web.get(&address).is_err());
        });
        assert!(start.elapsed() < Duration::from_secs(2));
        let other = server(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        assert_eq!(web.get(&other).unwrap(), (200, b"ok".to_vec()));
    }
}

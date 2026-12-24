// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Error, Result};
use std::io::Read;
use std::time::Duration;

const LARGEST: u64 = 512 << 20;

#[derive(Clone)]
pub struct Web(ureq::Agent);

impl Web {
    pub fn new(connections: usize) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(20)))
            .timeout_recv_body(Some(Duration::from_secs(120)))
            .max_idle_connections(connections)
            .max_idle_connections_per_host(connections)
            .http_status_as_error(false)
            .user_agent("DirectEC")
            .build();
        Self(config.into())
    }

    pub fn open(&self, address: &str, from: u64) -> Result<(u16, Box<dyn Read>)> {
        let mut request = self.0.get(address);
        if from > 0 {
            request = request.header("Range", format!("bytes={from}-"));
        }
        let answer = request
            .call()
            .map_err(|error| Error::Network(error.to_string()))?;
        let status = answer.status().as_u16();
        Ok((status, Box::new(answer.into_body().into_reader())))
    }

    pub fn get(&self, address: &str) -> Result<(u16, Vec<u8>)> {
        let network = |error: ureq::Error| Error::Network(error.to_string());
        let mut answer = self.0.get(address).call().map_err(network)?;
        let status = answer.status().as_u16();
        if status != 200 {
            return Ok((status, Vec::new()));
        }
        let body = answer.body_mut().with_config().limit(LARGEST).read_to_vec();
        Ok((status, body.map_err(network)?))
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Error, Result, Web};
use std::sync::atomic::AtomicU64;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const WORTH_MEASURING: usize = 200_000;
const FROZEN: Duration = Duration::from_secs(1);
const NEWEST: f64 = 0.3;
const SHARED_BY: f64 = 8.0;
const LOOK_AROUND: u64 = 100;

#[derive(Debug, Clone, Copy, Default)]
struct Server {
    speed: Option<f64>,
    active: u32,
    last_choice: u64,
}

impl Server {
    fn worth(&self) -> f64 {
        let share = SHARED_BY / (SHARED_BY + f64::from(self.active));
        self.speed.unwrap_or(0.0) * share
    }
}

fn by_distance(servers: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..servers).collect();
    order.sort_by_key(|&at| (at as u32).reverse_bits());
    order
}

#[derive(Debug, Default)]
struct State {
    servers: Vec<Server>,
    choices: u64,
}

#[derive(Debug)]
pub struct Ranking(Mutex<State>);

impl Ranking {
    pub fn new(servers: usize) -> Self {
        Self(Mutex::new(State {
            servers: vec![Server::default(); servers],
            choices: 0,
        }))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn best(&self) -> usize {
        let state = &mut *self.state();
        let key = |server: &Server| (server.worth(), std::cmp::Reverse(server.active));
        let order = by_distance(state.servers.len()).into_iter().rev();
        let best = order.max_by(|&a, &b| {
            let (a, b) = (key(&state.servers[a]), key(&state.servers[b]));
            a.partial_cmp(&b).expect("a speed is a number")
        });
        let at = best.expect("there is a server");
        state.servers[at].active += 1;
        at
    }

    pub fn choose(&self, attempt: u32) -> usize {
        let state = &mut *self.state();
        state.choices += 1;
        let active = |is_known: bool| -> u32 {
            let same = |server: &&Server| server.speed.is_some() == is_known;
            state.servers.iter().filter(same).map(|s| s.active).sum()
        };
        let explores = active(true) >= 2 * active(false)
            || state.servers.iter().all(|server| server.speed.is_none());
        let mut order = by_distance(state.servers.len());
        if state.choices % LOOK_AROUND == 0 {
            order.sort_by_key(|&at| state.servers[at].last_choice);
        } else {
            let key = |at: usize| {
                let server = &state.servers[at];
                let is_new = explores && server.speed.is_none() && server.active == 0;
                (!is_new, -server.worth(), server.active)
            };
            order.sort_by(|&a, &b| key(a).partial_cmp(&key(b)).expect("a speed is a number"));
        }
        let at = order[attempt as usize % order.len()];
        state.servers[at].active += 1;
        state.servers[at].last_choice = state.choices;
        at
    }

    pub fn answered(&self, at: usize, received: Option<usize>, asked: Instant) {
        self.measured(at, received, asked.elapsed());
    }

    pub fn left(&self, at: usize) {
        let server = &mut self.state().servers[at];
        server.active = server.active.saturating_sub(1);
    }

    fn measured(&self, at: usize, received: Option<usize>, time: Duration) {
        let server = &mut self.state().servers[at];
        server.active = server.active.saturating_sub(1);
        match received {
            Some(bytes) if bytes >= WORTH_MEASURING || time > FROZEN => {
                let now = bytes as f64 / time.as_secs_f64().max(0.001);
                let before = server.speed.filter(|speed| *speed > 0.0).unwrap_or(now);
                let time = (1.0 - NEWEST) / before + NEWEST / now.max(1.0);
                server.speed = Some(1.0 / time);
            }
            Some(_) => {}
            None => server.speed = Some(0.0),
        }
    }
}

pub struct Servers {
    pub list: Vec<String>,
    pub ranking: Ranking,
    pub web: Web,
}

impl Servers {
    pub fn new(list: Vec<String>, web: Web) -> Self {
        let ranking = Ranking::new(list.len());
        Self { list, ranking, web }
    }

    pub fn get(&self, path: &str, attempt: u32, received: &AtomicU64) -> Result<Vec<u8>> {
        if self.list.is_empty() {
            return Err(Error::Network("no server".into()));
        }
        let at = self.ranking.choose(attempt);
        let address = &self.list[at];
        let start = Instant::now();
        let failure = match self.web.follow(&format!("{address}{path}"), received) {
            Ok((200, body)) => {
                self.ranking.answered(at, Some(body.len()), start);
                return Ok(body);
            }
            Ok((status, _)) => format!("{address} answers {status}"),
            Err(error) => format!("{address}: {error}"),
        };
        self.ranking.answered(at, None, start);
        Err(Error::Network(failure))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIECE: usize = 1_000_000;

    fn play(ranking: &Ranking, speeds: &[f64], connections: usize, choices: usize) -> Vec<usize> {
        let mut given = vec![0; speeds.len()];
        let mut running: Vec<(f64, usize)> = Vec::new();
        let mut now = 0.0;
        for _ in 0..choices {
            if running.len() == connections {
                let first =
                    (0..running.len()).min_by(|&a, &b| running[a].0.total_cmp(&running[b].0));
                let (end, at) = running.swap_remove(first.unwrap());
                now = end;
                let time = Duration::from_secs_f64(1.0 / speeds[at]);
                ranking.measured(at, Some(PIECE), time);
            }
            let at = ranking.choose(0);
            given[at] += 1;
            running.push((now + 1.0 / speeds[at], at));
        }
        given
    }

    #[test]
    fn the_fast_servers_do_the_work_wherever_steam_puts_them() {
        let speeds: Vec<f64> = (0..20).map(|at| if at < 12 { 0.4 } else { 2.2 }).collect();
        let given = play(&Ranking::new(20), &speeds, 64, 4000);
        let slow: usize = given[..12].iter().sum();
        assert!(slow < 4000 / 12, "{given:?}");
        assert!(
            given[12..].iter().all(|count| (300..700).contains(count)),
            "{given:?}"
        );
    }

    #[test]
    fn a_server_that_becomes_fast_again_is_found() {
        let ranking = Ranking::new(3);
        play(&ranking, &[2.0, 0.1, 0.1], 4, 200);
        for server in &mut ranking.state().servers {
            server.active = 0;
        }
        let given = play(&ranking, &[0.1, 0.1, 5.0], 4, 2000);
        assert!(given[2] > 1000, "{given:?}");
    }

    #[test]
    fn a_failure_sends_to_the_others() {
        let ranking = Ranking::new(3);
        let first: Vec<usize> = (0..3).map(|_| ranking.choose(0)).collect();
        assert_eq!(first, [0, 2, 1]);
        ranking.measured(0, Some(PIECE), Duration::from_millis(100));
        ranking.measured(1, Some(PIECE), Duration::from_millis(200));
        ranking.measured(2, Some(PIECE), Duration::from_millis(400));
        let best = ranking.choose(0);
        assert_eq!(best, 0);
        ranking.measured(best, None, Duration::from_secs(1));
        assert_eq!(ranking.choose(1), 2);
        assert_eq!(ranking.choose(0), 1);
        let alone = Ranking::new(1);
        for attempt in 0..3 {
            assert_eq!(alone.choose(attempt), 0);
            alone.measured(0, None, Duration::from_secs(1));
        }
    }

    #[test]
    fn a_list_is_asked_to_the_best_one_or_to_distant_ones() {
        let ranking = Ranking::new(20);
        let asked: Vec<usize> = (0..4).map(|_| ranking.best()).collect();
        assert_eq!(asked, [0, 16, 8, 4]);
        ranking.measured(16, Some(PIECE), Duration::from_millis(500));
        for at in [0, 8, 4] {
            ranking.left(at);
        }
        assert_eq!(ranking.best(), 16);
        assert!(ranking.state().servers.iter().all(|s| s.active <= 1));
    }

    #[test]
    fn a_server_that_freezes_is_left() {
        let ranking = Ranking::new(2);
        for at in [0, 1] {
            ranking.choose(0);
            let time = Duration::from_millis(50 * (at as u64 + 1));
            ranking.measured(at, Some(PIECE), time);
        }
        let best = ranking.choose(0);
        assert_eq!(best, 0);
        ranking.measured(best, Some(3000), Duration::from_secs(7));
        assert_eq!(ranking.choose(0), 1);
    }

    #[test]
    fn a_small_piece_says_nothing_of_the_speed() {
        let ranking = Ranking::new(2);
        let at = ranking.choose(0);
        ranking.measured(at, Some(500), Duration::from_millis(50));
        assert_eq!(ranking.state().servers[at].speed, None);
    }
}

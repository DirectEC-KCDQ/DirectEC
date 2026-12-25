// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::client::Packet;
use crate::messages::{self as m, kind};
use crate::{Client, Code, Error, Result, Session};
use prost::Message;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const FIRST_PAUSE: Duration = Duration::from_secs(2);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);
const OWN: [u32; 4] = [kind::HEARTBEAT, kind::LOG_OFF, kind::LOG_ON, kind::HELLO];

const PLAY_TIMES: &str = "Player.ClientGetLastPlayedTimes#1";
const NEW_PLAY_TIMES: &str = "PlayerClient.NotifyLastPlayedTimes#1";
const ACCESS_TOKEN: &str = "Authentication.GenerateAccessTokenForApp#1";
const TOKEN_LIFE: Duration = Duration::from_secs(12 * 3600);

#[derive(Debug, Clone, PartialEq)]
pub struct Letter {
    pub kind: u32,
    pub method: Option<String>,
    pub result: Option<i32>,
    pub body: Vec<u8>,
}

impl From<Packet> for Letter {
    fn from(packet: Packet) -> Self {
        Self {
            kind: packet.kind,
            method: packet.header.method,
            result: packet.header.result,
            body: packet.body,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayTime {
    pub game: u32,
    pub minutes: u32,
    pub minutes_lately: u32,
    pub last: u32,
}

#[derive(Clone, PartialEq, Eq)]
pub struct WebSession(String);

impl WebSession {
    pub const COOKIE: &str = "steamLoginSecure";

    pub fn value(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for WebSession {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("WebSession")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    SignedIn { steam_id: u64, country: String },
    Answer { ticket: u64, letter: Letter },
    Unanswered { ticket: u64 },
    Said(Letter),
    Played(Vec<PlayTime>),
    Web(WebSession),
    Lost { reason: &'static str, is_over: bool },
}

enum Own {
    PlayTimes,
    AccessToken,
}

#[derive(Default)]
struct State {
    client: Option<Client>,
    tickets: HashMap<u64, u64>,
    own: HashMap<u64, Own>,
    is_over: bool,
    is_hurried: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|lost| lost.into_inner())
    }
}

pub struct Live {
    shared: Arc<Shared>,
}

type Hear = Box<dyn Fn(Event) + Send>;

impl Live {
    pub fn open(session: Session, machine: String, hear: Hear) -> Result<Self> {
        let token = m::AccessTokenQuestion {
            refresh_token: Some(session.token.clone()),
            steam_id: session.id(),
        };
        let open = move || {
            let mut client = Client::connect()?;
            client.sign_in(&session, &machine)?;
            Ok(client)
        };
        Self::over(open, token, hear)
    }

    fn over(
        open: impl FnMut() -> Result<Client> + Send + 'static,
        token: m::AccessTokenQuestion,
        hear: Hear,
    ) -> Result<Self> {
        let shared = Arc::new(Shared::default());
        let own = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("steam".into())
            .spawn(move || keep(&own, open, &token.encode_to_vec(), &hear))
            .map_err(|error| Error::Unexpected(error.to_string()))?;
        Ok(Self { shared })
    }

    pub fn send(
        &self,
        kind: u32,
        method: Option<String>,
        body: &[u8],
        ticket: Option<u64>,
    ) -> Result<()> {
        if OWN.contains(&kind) {
            return Err(Error::Unexpected(format!("message {kind}")));
        }
        let mut state = self.shared.state();
        let client = state.client.as_mut();
        let client = client.ok_or_else(|| Error::Network("not connected".into()))?;
        let job = client.post(kind, method, body)?;
        if let Some(ticket) = ticket {
            state.tickets.insert(job, ticket);
        }
        Ok(())
    }

    pub fn hurry(&self) {
        self.shared.state().is_hurried = true;
        self.shared.wake.notify_all();
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let mut state = self.shared.state();
        state.is_over = true;
        if let Some(client) = &mut state.client {
            client.leave();
        }
        self.shared.wake.notify_all();
    }
}

fn keep(shared: &Shared, mut open: impl FnMut() -> Result<Client>, token: &[u8], hear: &Hear) {
    let mut pause = FIRST_PAUSE;
    loop {
        let error = match open() {
            Ok(client) => {
                pause = FIRST_PAUSE;
                listen(shared, client, token, hear)
            }
            Err(error) => error,
        };
        let mut state = shared.state();
        state.client = None;
        let tickets = std::mem::take(&mut state.tickets);
        state.own.clear();
        if state.is_over {
            return;
        }
        drop(state);
        for ticket in tickets.into_values() {
            hear(Event::Unanswered { ticket });
        }
        let is_over = !error.is_passing();
        hear(Event::Lost {
            reason: error.name(),
            is_over,
        });
        if is_over {
            return;
        }
        let (mut state, _) = (shared.wake)
            .wait_timeout_while(shared.state(), pause, |state| {
                !state.is_over && !state.is_hurried
            })
            .unwrap_or_else(|lost| lost.into_inner());
        if state.is_over {
            return;
        }
        state.is_hurried = false;
        pause = (pause * 2).min(LONGEST_PAUSE);
    }
}

fn listen(shared: &Shared, client: Client, token: &[u8], hear: &Hear) -> Error {
    let ear = match client.ear() {
        Ok(ear) => ear,
        Err(error) => return error,
    };
    let every = client.heartbeat();
    let signed_in = Event::SignedIn {
        steam_id: client.steam_id(),
        country: client.country().to_owned(),
    };
    let mut state = shared.state();
    if state.is_over {
        return Error::Network("left".into());
    }
    state.client = Some(client);
    state.is_hurried = false;
    drop(state);
    hear(signed_in);
    if let Err(error) = ask(shared, PLAY_TIMES, &[], Own::PlayTimes) {
        return error;
    }
    let mut beat = Instant::now() + every;
    let mut renewal = Instant::now();
    loop {
        if renewal <= Instant::now() {
            if let Err(error) = ask(shared, ACCESS_TOKEN, token, Own::AccessToken) {
                return error;
            }
            renewal += TOKEN_LIFE;
        }
        if let Err(error) = hear_all(shared, hear) {
            return error;
        }
        let left = beat.saturating_duration_since(Instant::now());
        if left.is_zero() {
            let mut state = shared.state();
            if let Some(Err(error)) = state.client.as_mut().map(Client::beat) {
                return error;
            }
            beat = Instant::now() + every;
        } else if let Err(error) = ear.wait(left) {
            return error;
        }
    }
}

fn ask(shared: &Shared, method: &str, body: &[u8], own: Own) -> Result<()> {
    let mut state = shared.state();
    if let Some(client) = &mut state.client {
        let job = client.post(kind::SERVICE_CALL, Some(method.into()), body)?;
        state.own.insert(job, own);
    }
    Ok(())
}

fn answered(own: &Own, packet: &Packet, steam_id: u64) -> Option<Event> {
    Code::check(packet.header.result, "own question").ok()?;
    match own {
        Own::PlayTimes => played(packet),
        Own::AccessToken => {
            let answer: m::AccessToken = packet.decode().ok()?;
            let session = format!("{steam_id}%7C%7C{}", answer.token?);
            Some(Event::Web(WebSession(session)))
        }
    }
}

fn played(packet: &Packet) -> Option<Event> {
    let times: m::PlayTimes = packet.decode().ok()?;
    let minutes = |minutes: Option<i32>| minutes.unwrap_or(0).max(0).unsigned_abs();
    let times = times.games.iter().filter_map(|time| {
        Some(PlayTime {
            game: time.id?.try_into().ok()?,
            minutes: minutes(time.minutes),
            minutes_lately: minutes(time.minutes_lately),
            last: time.last.unwrap_or(0),
        })
    });
    Some(Event::Played(times.collect()))
}

fn hear_all(shared: &Shared, hear: &Hear) -> Result<()> {
    let mut state = shared.state();
    if state.is_over {
        return Err(Error::Network("left".into()));
    }
    let Some(client) = &mut state.client else {
        return Err(Error::Network("not connected".into()));
    };
    let mut events = Vec::new();
    let steam_id = client.steam_id();
    for packet in client.take()? {
        if packet.kind == kind::LOGGED_OFF {
            let reason: m::LoggedOff = packet.decode()?;
            return Err(Error::Steam(Code(reason.result.unwrap_or(2)), "logged off"));
        }
        let asked = packet.header.answered_job;
        if let Some(own) = asked.and_then(|job| state.own.remove(&job)) {
            events.extend(answered(&own, &packet, steam_id));
            continue;
        }
        if packet.header.method.as_deref() == Some(NEW_PLAY_TIMES) {
            events.extend(played(&packet));
        }
        events.push(match asked.and_then(|job| state.tickets.remove(&job)) {
            Some(ticket) => Event::Answer {
                ticket,
                letter: packet.into(),
            },
            None => Event::Said(packet.into()),
        });
    }
    drop(state);
    events.into_iter().for_each(hear);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::tests::{client, logged_on, reply, session};
    use std::sync::mpsc::{channel, Receiver};

    const NEWS: u32 = 5500;
    const QUESTION: u32 = 9802;
    const ANSWER: u32 = 9803;
    const LOSE: u32 = 1234;

    fn live(mut refusal: Option<Error>) -> (Live, Receiver<Event>) {
        let (tell, events) = channel();
        let open = move || {
            if let Some(error) = refusal.take() {
                return Err(error);
            }
            let (mut client, _) = client(Box::new(|question| match question.kind {
                kind::LOG_ON => {
                    let news = reply(question, NEWS, &m::Empty {});
                    vec![logged_on(question), news]
                }
                kind::SERVICE_CALL => match question.header.method.as_deref().unwrap() {
                    PLAY_TIMES => {
                        let time = m::PlayTime {
                            id: Some(70),
                            last: Some(1000),
                            minutes_lately: None,
                            minutes: Some(90),
                        };
                        let times = m::PlayTimes { games: vec![time] };
                        vec![reply(question, kind::SERVICE_ANSWER, &times)]
                    }
                    ACCESS_TOKEN => {
                        let asked = m::AccessTokenQuestion::decode(&*question.body).unwrap();
                        assert_eq!(asked.refresh_token.as_deref(), Some("secret"));
                        let token = m::AccessToken {
                            token: Some("otter".into()),
                        };
                        vec![reply(question, kind::SERVICE_ANSWER, &token)]
                    }
                    method => panic!("{method}"),
                },
                QUESTION => vec![reply(question, ANSWER, &m::Hello { protocol: Some(3) })],
                LOSE => vec![Vec::new()],
                _ => Vec::new(),
            }));
            client.sign_in(&session(), "phone")?;
            Ok(client)
        };
        let hear = move |event| drop(tell.send(event));
        let token = m::AccessTokenQuestion {
            refresh_token: Some("secret".into()),
            steam_id: Some(42),
        };
        (Live::over(open, token, Box::new(hear)).unwrap(), events)
    }

    fn next(events: &Receiver<Event>) -> Event {
        events.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    fn is_signed_in(events: &Receiver<Event>) {
        assert!(matches!(next(events), Event::SignedIn { steam_id, .. } if steam_id as u32 == 42));
        assert!(matches!(next(events), Event::Said(letter) if letter.kind == NEWS));
        let time = PlayTime {
            game: 70,
            minutes: 90,
            minutes_lately: 0,
            last: 1000,
        };
        assert_eq!(next(events), Event::Played(vec![time]));
        let web = next(events);
        assert_eq!(format!("{web:?}"), "Web(WebSession)");
        assert!(matches!(web, Event::Web(web) if web.value().ends_with("%7C%7Cotter")));
    }

    #[test]
    fn answers_carry_the_ticket_of_their_question() {
        let (live, events) = live(None);
        is_signed_in(&events);
        live.send(QUESTION, None, &[], Some(77)).unwrap();
        let Event::Answer { ticket, letter } = next(&events) else {
            panic!("an answer");
        };
        assert_eq!((ticket, letter.kind, letter.result), (77, ANSWER, Some(1)));
        assert_eq!(letter.body, [8, 3]);
        for own in OWN {
            assert!(live.send(own, None, &[], None).is_err());
        }
    }

    #[test]
    fn it_comes_back_with_the_network() {
        let (live, events) = live(None);
        is_signed_in(&events);
        live.send(5, None, &[], Some(1)).unwrap();
        live.send(LOSE, None, &[], None).unwrap();
        assert_eq!(next(&events), Event::Unanswered { ticket: 1 });
        let lost = Event::Lost {
            reason: "offline",
            is_over: false,
        };
        assert_eq!(next(&events), lost);
        assert!(live.send(QUESTION, None, &[], None).is_err());
        live.hurry();
        is_signed_in(&events);
    }

    #[test]
    fn a_refusal_is_not_asked_twice() {
        let (live, events) = live(Some(Error::Steam(Code::EXPIRED, "log on")));
        let over = Event::Lost {
            reason: "sign-in-expired",
            is_over: true,
        };
        assert_eq!(next(&events), over);
        live.hurry();
        assert!(events.recv_timeout(Duration::from_secs(10)).is_err());
    }

    #[test]
    #[ignore = "asks Steam"]
    fn a_real_line_lasts() {
        let (tell, events) = channel();
        let open = || {
            let mut client = Client::connect()?;
            client.sign_in_as_nobody()?;
            Ok(client)
        };
        let hear = move |event| drop(tell.send(event));
        let nobody = m::AccessTokenQuestion::default();
        let live = Live::over(open, nobody, Box::new(hear)).unwrap();
        let mut ticket = 0;
        for pause in [0, 1, 45] {
            std::thread::sleep(Duration::from_secs(pause));
            ticket += 1;
            loop {
                let service = Some("Store.GetTagList#1".into());
                match live.send(kind::SERVICE_CALL, service, &[], Some(ticket)) {
                    Err(Error::Network(_)) if ticket == 1 => {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    sent => break sent.unwrap(),
                }
            }
            loop {
                match next(&events) {
                    Event::Answer {
                        ticket: own,
                        letter,
                    } => {
                        assert_eq!((own, letter.kind), (ticket, kind::SERVICE_ANSWER));
                        break;
                    }
                    event @ Event::Lost { .. } => panic!("{event:?}"),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn left_it_says_nothing_more() {
        let (live, events) = live(None);
        is_signed_in(&events);
        drop(live);
        assert!(events.recv_timeout(Duration::from_secs(10)).is_err());
    }
}

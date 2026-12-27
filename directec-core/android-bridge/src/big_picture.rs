// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::core::{answer, lock, read, Core, Failure};
use directec_big_picture::{
    address, bridge, shop, Battery, Game, Header, Host, Letter, Machine, Network, Pad, Played,
    Player, Progress, Storage, Wish, STEAM_VERSION,
};
use directec_steam_network::{Event, Interface, Live, PlayTime, Session, Web, WebSession};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ORIGIN: &str = "https://steamloopback.host";
const SITES: [&str; 4] = [
    "https://store.steampowered.com",
    "https://steamcommunity.com",
    "https://help.steampowered.com",
    "https://checkout.steampowered.com",
];
const FOLDER: &str = "big-picture";
const LONGEST_WAIT: Duration = Duration::from_secs(10);
const CONNECTIONS: usize = 4;

pub(crate) struct Open {
    account: String,
    session: Option<Session>,
    address: String,
    language: String,
    host: Host,
    live: Mutex<Option<Live>>,
    web: Mutex<Option<WebSession>>,
}

pub(crate) type Shown = Mutex<Option<Arc<Open>>>;

#[derive(Deserialize)]
struct Opening {
    machine: Machine,
    #[serde(default)]
    session: Option<Session>,
    country: String,
    back: String,
}

#[derive(Deserialize)]
struct Address {
    address: String,
}

#[derive(Deserialize)]
struct Rest {
    is_resting: bool,
}

#[derive(Deserialize)]
struct JobName {
    job: String,
}

#[derive(Deserialize)]
struct Hold {
    slot: u32,
    buttons: u32,
    axes: [i16; 6],
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct News {
    battery: Option<Battery>,
    network: Option<Network>,
    storage: Option<Storage>,
    pads: Option<Vec<Pad>>,
    games: Option<Vec<Game>>,
    steps: Vec<Progress>,
    speed: u64,
}

#[derive(Deserialize)]
struct ViewEvent {
    id: u32,
    name: String,
    #[serde(default)]
    values: Value,
}

pub(crate) fn dispatch(core: &Core, method: &str, request: &str) -> Option<Result<Value, Failure>> {
    let shown = |work: &dyn Fn(&Open) -> Result<Value, Failure>| {
        let open = lock(&core.big_picture).clone();
        open.map_or_else(|| Err(closed()), |open| work(&open))
    };
    Some(match method {
        "big-picture/status" => Ok(json!({
            "is_there": interface(core).is_there(),
            "bytes": Interface::size(),
        })),
        "big-picture/download" => read(request).and_then(|job| download(core, &job)),
        "big-picture/place" => read(request).and_then(|address| place(core, &address)),
        "big-picture/open" => read(request).and_then(|opening| open(core, opening)),
        "big-picture/receive" => shown(&|open| {
            open.receive(request);
            Ok(Value::Null)
        }),
        "big-picture/next" => shown(&|open| open.next()),
        "big-picture/tell" => shown(&|open| {
            open.tell(read(request)?);
            Ok(Value::Null)
        }),
        "big-picture/hold" => shown(&|open| {
            let held: Hold = read(request)?;
            open.host.hold(held.slot, held.buttons, held.axes);
            Ok(Value::Null)
        }),
        "big-picture/view" => shown(&|open| {
            let event: ViewEvent = read(request)?;
            open.host.view_says(event.id, &event.name, event.values);
            Ok(Value::Null)
        }),
        "big-picture/follow" => shown(&|open| {
            let Address { address } = read(request)?;
            open.host.follow(&address);
            Ok(Value::Null)
        }),
        "big-picture/rest" => {
            let open = lock(&core.big_picture).clone();
            open.map_or_else(
                || Err(closed()),
                |open| {
                    let Rest { is_resting } = read(request)?;
                    open.rest(is_resting)?;
                    Ok(Value::Null)
                },
            )
        }
        "big-picture/cookies" => shown(&|open| Ok(open.cookies())),
        "big-picture/hurry" => shown(&|open| {
            if let Some(live) = &*lock(&open.live) {
                live.hurry();
            }
            Ok(Value::Null)
        }),
        "big-picture/close" => {
            close(core);
            Ok(Value::Null)
        }
        _ => return None,
    })
}

#[cfg(test)]
pub(crate) fn is_online(method: &str) -> bool {
    ["big-picture/open", "big-picture/download"].contains(&method)
}

#[cfg(test)]
pub(crate) fn understand(method: &str, request: &str) -> Result<(), Failure> {
    match method {
        "big-picture/open" => read::<Opening>(request).map(drop),
        _ => read::<JobName>(request).map(drop),
    }
}

fn closed() -> Failure {
    Failure::new("big-picture-closed", "nothing is open")
}

fn folder(core: &Core) -> PathBuf {
    core.layout().files.join(FOLDER)
}

fn interface(core: &Core) -> Interface {
    Interface::new(&folder(core).join("pages"))
}

fn choices(core: &Core, session: Option<&Session>) -> PathBuf {
    let id = session.and_then(Session::id).unwrap_or(0);
    folder(core).join("choices").join(format!("{id}.json"))
}

pub(crate) fn close(core: &Core) {
    let open = lock(&core.big_picture).take();
    if let Some(open) = open {
        *lock(&open.live) = None;
    }
}

pub(crate) fn forget(core: &Core) -> std::io::Result<()> {
    close(core);
    gone(std::fs::remove_dir_all(folder(core).join("choices")))
}

pub(crate) fn forget_one(core: &Core, session: &Session, is_playing: bool) -> std::io::Result<()> {
    if is_playing {
        close(core);
    }
    gone(std::fs::remove_file(choices(core, Some(session))))
}

fn gone(left: std::io::Result<()>) -> std::io::Result<()> {
    match left {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn download(core: &Core, name: &JobName) -> Result<Value, Failure> {
    core.follow(&name.job, |job| {
        job.show("downloading");
        interface(core).download(&Web::new(CONNECTIONS), &job.progress)?;
        Ok(Value::Null)
    })
}

fn place(core: &Core, asked: &Address) -> Result<Value, Failure> {
    let address = asked.address.strip_prefix(ORIGIN);
    let address = address.unwrap_or(&asked.address);
    let path = address.split(['?', '#']).next().unwrap_or_default();
    let open = lock(&core.big_picture).clone();
    if let Some(text) = open.and_then(|open| open.host.file(path)) {
        return Ok(json!({ "kind": "application/json", "text": text }));
    }
    Ok(match interface(core).place(address) {
        Some(place) => json!({ "kind": place.kind, "file": place.file, "entry": place.entry }),
        None => Value::Null,
    })
}

fn open(core: &Core, opening: Opening) -> Result<Value, Failure> {
    let Opening {
        machine,
        session,
        country,
        back,
    } = opening;
    let account = session.as_ref().map(|session| session.account.clone());
    let account = account.unwrap_or_default();
    let address = address(ORIGIN, &machine.language, &country);
    let described = json!({
        "origin": ORIGIN,
        "address": address,
        "version": STEAM_VERSION,
        "script": bridge(&back),
        "sites": SITES,
        "shop": shop(),
    });
    let is_same = |open: &Arc<Open>| open.session == session && open.address == address;
    if lock(&core.big_picture).as_ref().is_some_and(is_same) {
        return Ok(described);
    }
    close(core);
    let language = machine.language.clone();
    let choices = choices(core, session.as_ref());
    if let Some(folder) = choices.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let open = Arc::new(Open {
        account: account.clone(),
        session,
        address,
        language,
        host: Host::new(machine, choices),
        live: Mutex::default(),
        web: Mutex::default(),
    });
    if let Some(session) = &open.session {
        open.host.set_player(Some(Player {
            account,
            steam_id: session.id().unwrap_or(0),
            country,
            ..Default::default()
        }));
        open.rest(false)?;
    }
    *lock(&core.big_picture) = Some(open);
    Ok(described)
}

impl Open {
    fn rest(self: &Arc<Self>, is_resting: bool) -> Result<(), Failure> {
        let mut live = lock(&self.live);
        if is_resting {
            let before = live.take();
            drop(live);
            if before.is_some() {
                self.host.rest();
            }
            return Ok(());
        }
        let Some(session) = self.session.as_ref().filter(|_| live.is_none()) else {
            return Ok(());
        };
        let own = Arc::downgrade(self);
        let hear = move |event| {
            if let Some(open) = own.upgrade() {
                open.hear(event);
            }
        };
        let device = crate::steam::DEVICE.into();
        *live = Some(Live::open(session.clone(), device, Box::new(hear))?);
        Ok(())
    }

    fn receive(&self, messages: &str) {
        for outgoing in self.host.receive(messages) {
            let letter = outgoing.letter;
            let live = lock(&self.live);
            let is_sent = live.as_ref().is_some_and(|live| {
                let method = letter.header.method;
                live.send(letter.kind, method, &letter.body, outgoing.ticket)
                    .is_ok()
            });
            drop(live);
            if let Some(ticket) = outgoing.ticket.filter(|_| !is_sent) {
                self.host.steam_is_silent(ticket);
            }
        }
    }

    fn next(&self) -> Result<Value, Failure> {
        let out = self.host.next(LONGEST_WAIT);
        let page = (!out.page.is_empty()).then(|| Value::Array(out.page).to_string());
        Ok(json!({ "page": page, "wishes": answer(out.wishes)? }))
    }

    fn tell(&self, news: News) {
        let host = &self.host;
        if let Some(battery) = news.battery {
            host.set_battery(battery);
        }
        if let Some(network) = news.network {
            host.set_network(network);
        }
        if let Some(storage) = news.storage {
            host.set_storage(storage);
        }
        if let Some(pads) = news.pads {
            host.set_pads(pads);
        }
        if let Some(games) = news.games {
            host.set_games(games, news.speed);
        } else if !news.steps.is_empty() {
            host.advance(&news.steps, news.speed);
        }
    }

    fn hear(&self, event: Event) {
        match event {
            Event::SignedIn { steam_id, country } => self.host.set_player(Some(Player {
                account: self.account.clone(),
                steam_id,
                country,
                is_online: true,
                is_offline: false,
            })),
            Event::Answer { ticket, letter } => {
                self.host.steam_says(written(letter), Some(ticket));
            }
            Event::Unanswered { ticket } => self.host.steam_is_silent(ticket),
            Event::Said(letter) => self.host.steam_says(written(letter), None),
            Event::Played(times) => {
                let played = |time: PlayTime| Played {
                    minutes: time.minutes,
                    minutes_lately: time.minutes_lately,
                    last: time.last,
                };
                let times = times.into_iter().map(|time| (time.game, played(time)));
                self.host.add_played(times.collect());
            }
            Event::Web(session) => {
                *lock(&self.web) = Some(session);
                self.host.wish(Wish::Cookies);
            }
            Event::Lost { reason, is_over } => {
                self.host.lose_steam();
                if is_over && reason == "sign-in-expired" {
                    self.host.wish(Wish::SignIn);
                }
            }
        }
    }

    fn cookies(&self) -> Value {
        const REACH: &str = "Path=/; Secure; SameSite=None";
        let language = format!("Steam_Language={}; {REACH}", self.language);
        let web = lock(&self.web);
        let session = web.iter().map(|session| {
            let name = WebSession::COOKIE;
            format!("{name}={}; HttpOnly; {REACH}", session.value())
        });
        let cookies = std::iter::once(language).chain(session);
        let given = cookies
            .flat_map(|cookie| SITES.map(|site| json!({ "address": site, "cookie": cookie })));
        given.collect()
    }
}

fn written(letter: directec_steam_network::Letter) -> Letter {
    Letter {
        kind: letter.kind,
        header: Header {
            method: letter.method,
            result: letter.result,
            ..Default::default()
        },
        body: letter.body,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> (tempfile::TempDir, Core) {
        let files = tempfile::tempdir().unwrap();
        let core = Core::new(files.path().to_str().unwrap(), "/none").unwrap();
        (files, core)
    }

    fn ask(core: &Core, method: &str, request: Value) -> Result<Value, &'static str> {
        let result = dispatch(core, method, &request.to_string()).unwrap();
        result.map_err(|failure| failure.code)
    }

    fn opened(core: &Core) -> Value {
        let opening = json!({
            "machine": { "language": "french" }, "country": "FR", "back": "Retour \"DEC\"",
        });
        ask(core, "big-picture/open", opening).unwrap()
    }

    #[test]
    fn the_account_that_leaves_only_takes_its_own_choices() {
        let (_files, core) = core();
        let [otter, badger] = [
            "e30.eyJzdWIiOiI3NjU2MTE5Nzk2MDI2NTcyOSJ9.c2ln",
            "e30.eyJzdWIiOiI3NjU2MTE5Nzk2MDI2NTczMCJ9.c2ln",
        ]
        .map(|token| Session {
            account: "one".into(),
            token: token.into(),
        });
        let write = |session: &Session| {
            let path = choices(&core, Some(session));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "{}").unwrap();
            path
        };
        let (mine, other) = (write(&otter), write(&badger));
        assert_ne!(mine, other);
        opened(&core);
        forget_one(&core, &badger, false).unwrap();
        assert!(mine.exists() && !other.exists());
        assert!(lock(&core.big_picture).is_some());
        write(&badger);
        forget_one(&core, &otter, true).unwrap();
        assert!(!mine.exists() && other.exists());
        assert!(lock(&core.big_picture).is_none());
        forget_one(&core, &otter, true).unwrap();
        forget(&core).unwrap();
        assert!(!other.exists());
    }

    #[test]
    fn the_pages_find_their_files_and_nothing_else() {
        let (files, core) = core();
        let place =
            |address: &str| ask(&core, "big-picture/place", json!({ "address": address })).unwrap();
        let index = place("https://steamloopback.host/index.html?LANGUAGE=french");
        assert_eq!(index["kind"], "text/html");
        assert!(index["file"].as_str().unwrap().contains("pages"));
        assert_eq!(place("https://steamloopback.host/other"), Value::Null);

        opened(&core);
        let write = json!({ "p": "CloudStorage.WriteKey", "a": ["library", "[1]"] });
        ask(&core, "big-picture/receive", json!([write])).unwrap();
        let kept = place("https://steamloopback.host/cloudstorage/library.json?v=1");
        let expected = json!({ "kind": "application/json", "text": "[1]" });
        assert_eq!(kept, expected);
        let choices = files.path().join("big-picture/choices");
        assert!(choices.exists());
        forget(&core).unwrap();
        assert!(!choices.exists());
        forget(&core).unwrap();
    }

    #[test]
    fn the_page_speaks_and_is_answered() {
        let (_files, core) = core();
        assert_eq!(
            ask(&core, "big-picture/next", json!({})),
            Err("big-picture-closed")
        );
        let described = opened(&core);
        let address = described["address"].as_str().unwrap();
        assert!(address.starts_with("https://steamloopback.host/index.html?"));
        assert!((described["script"].as_str().unwrap()).contains(r#""Retour \"DEC\"""#));

        let call = json!({ "i": 1, "p": "User.StartShutdown", "a": [true] });
        ask(&core, "big-picture/receive", json!([call])).unwrap();
        let next = ask(&core, "big-picture/next", json!({})).unwrap();
        let expected = json!({ "page": r#"[{"r":1}]"#, "wishes": [{ "do": "close" }] });
        assert_eq!(next, expected);

        let news = json!({
            "battery": { "level": 42 }, "storage": { "all": 10, "free": 4 },
            "games": [{ "id": 70, "name": "Otter", "depots": [], "state": "ready" }], "speed": 3,
        });
        ask(&core, "big-picture/tell", news).unwrap();
        let steps = json!({ "steps": [{ "id": 70, "state": "running" }] });
        ask(&core, "big-picture/tell", steps).unwrap();
        let run = json!({ "address": "steam://run/70" });
        ask(&core, "big-picture/follow", run).unwrap();
        let next = ask(&core, "big-picture/next", json!({})).unwrap();
        assert_eq!(next["wishes"], json!([{ "do": "play", "app": 70 }]));
        for is_resting in [true, false] {
            let rest = json!({ "is_resting": is_resting });
            ask(&core, "big-picture/rest", rest).unwrap();
        }
        let hold = json!({ "slot": 0, "buttons": 1, "axes": [0, 0, 0, 0, 0, 0] });
        ask(&core, "big-picture/hold", hold).unwrap();
        let cookies = ask(&core, "big-picture/cookies", json!({})).unwrap();
        let cookies = cookies.as_array().unwrap();
        assert_eq!(cookies.len(), SITES.len());
        for cookie in cookies {
            let cookie = cookie["cookie"].as_str().unwrap();
            assert!(cookie.starts_with("Steam_Language=french;"), "{cookie}");
        }
        opened(&core);
        ask(&core, "big-picture/close", json!({})).unwrap();
        assert_eq!(
            ask(&core, "big-picture/cookies", json!({})),
            Err("big-picture-closed")
        );
    }

    #[test]
    fn what_steam_says_reaches_the_page() {
        let open = Open {
            account: "otter".into(),
            session: None,
            address: String::new(),
            language: "french".into(),
            host: Host::new(Machine::default(), PathBuf::new()),
            live: Mutex::default(),
            web: Mutex::default(),
        };
        open.hear(Event::SignedIn {
            steam_id: 42,
            country: "FR".into(),
        });
        let listen =
            json!({ "p": "SharedConnection.RegisterOnLogonInfoChanged", "a": [{ "$f": 1 }] });
        open.receive(&json!([listen]).to_string());
        let page = |open: &Open| open.host.next(Duration::ZERO).page;
        assert_eq!(page(&open)[0]["a"][0]["bLoggedOn"], true);
        open.hear(Event::Lost {
            reason: "offline",
            is_over: false,
        });
        assert_eq!(page(&open)[0]["a"][0]["bLoggedOn"], false);
        open.hear(Event::Lost {
            reason: "sign-in-expired",
            is_over: true,
        });
        assert_eq!(open.host.next(Duration::ZERO).wishes, [Wish::SignIn]);
        let question = Letter {
            kind: 151,
            header: Header::default(),
            body: Vec::new(),
        };
        let content = data_encoding::BASE64.encode(&question.write());
        let path = "SharedConnection.SendMsgAndAwaitBinaryResponse";
        let ask = json!({ "i": 5, "p": path, "a": [1, { "$b": content }] });
        open.receive(&json!([ask]).to_string());
        assert_eq!(page(&open)[0]["r"], 5);
    }
}

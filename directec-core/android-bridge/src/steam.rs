// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::big_picture;
use crate::core::{answer, lock, read, Core, Failure, Job};
use directec_content::Pace;
use directec_runtime::{RegistryFile, Value as Registered};
use directec_steam::{handover, Speed};
#[cfg(any(target_os = "android", test))]
use directec_steam_agent::end::End;
use directec_steam_network::{
    Choice, Client, Depots, Error, Game, GuardKind, Installation, Library, Official, Session,
    SignIn, Step, Web,
};
use qrcodegen::{QrCode, QrCodeEcc};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;

pub(crate) const DEVICE: &str = "DirectEC";
const SLOW: u64 = 1 << 20;

const CLIENT: &str = "Software\\Valve\\Steam";
const LOCAL: &str = "drive_c/users/steamuser/AppData/Local/Steam";

pub(crate) type Waiting = Mutex<Option<SignIn>>;

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::new(error.name(), error)
    }
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn refused(end: End) -> Failure {
    let code = match end {
        End::SignIn(0 | 3 | 16 | 20 | 35 | 55) | End::Start(6) => "offline",
        End::SignIn(6) | End::Start(35) => "signed-in-elsewhere",
        End::SignIn(84 | 87) => "too-many-tries",
        End::SignIn(_) => "sign-in-expired",
        End::Offline => "steam-offline-first",
        End::Start(5) => "steam-refused",
        End::Start(18) => "steam-game-missing",
        _ => "start-failed",
    };
    Failure::new(code, format!("{end:?}"))
}

#[derive(Deserialize)]
#[serde(tag = "way", rename_all = "kebab-case")]
enum Way {
    Application,
    Password { account: String, password: String },
}

#[derive(Deserialize)]
struct Code {
    kind: GuardKind,
    code: String,
}

#[derive(Deserialize)]
struct Account {
    session: Session,
    language: String,
}

#[derive(Deserialize)]
struct Name {
    account: String,
    #[serde(default)]
    token: Option<String>,
    #[serde(default = "yes")]
    is_playing: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
struct Install {
    job: String,
    session: Session,
    game: Game,
    language: String,
    speed: Speed,
    #[serde(default)]
    is_repair: bool,
    #[serde(default)]
    disk: Option<PathBuf>,
}

#[derive(Deserialize)]
struct Installed {
    id: u32,
    folder: String,
}

#[derive(Deserialize)]
struct JobName {
    job: String,
}

pub(crate) fn pace(speed: Speed) -> Pace {
    let (connections, limit) = match speed {
        Speed::Slow => (4, Some(SLOW)),
        Speed::Automatic => (16, None),
        Speed::Extreme => (64, None),
    };
    Pace { connections, limit }
}

fn signed_in(session: &Session) -> Result<Client, Failure> {
    let mut client = Client::connect()?;
    client.sign_in(session, DEVICE)?;
    Ok(client)
}

pub(crate) fn dispatch(core: &Core, method: &str, request: &str) -> Option<Result<Value, Failure>> {
    Some(match method {
        "steam/sign-in" => read(request).and_then(|way| sign_in(core, way)),
        "steam/sign-in-code" => read(request).and_then(|code| confirm(core, &code)),
        "steam/sign-in-state" => state(core),
        "steam/sign-in-end" => {
            *lock(&core.sign_in) = None;
            Ok(Value::Null)
        }
        "steam/hand-over" => read(request).and_then(|account| hand_over(core, &account)),
        "steam/forget" => read(request).and_then(|name| forget(core, &name)),
        "steam/games" => read(request).and_then(|account| games(&account)),
        "steam/install" => read(request).and_then(|request| install(core, &request)),
        "steam/remove" => read(request).and_then(|game| remove(core, &game)),
        "steam/client" => read(request).and_then(|job| client(core, &job)),
        _ => return None,
    })
}

fn sign_in(core: &Core, way: Way) -> Result<Value, Failure> {
    *lock(&core.sign_in) = None;
    let client = Client::connect()?;
    let waiting = match way {
        Way::Application => SignIn::by_application(client, DEVICE)?,
        Way::Password { account, password } => {
            SignIn::by_password(client, DEVICE, &account, &password)?
        }
    };
    let described = json!({
        "address": waiting.address,
        "code": picture_of(waiting.address.as_deref()),
        "guards": waiting.guards,
        "interval": waiting.interval.as_millis() as u64,
    });
    *lock(&core.sign_in) = Some(waiting);
    Ok(described)
}

fn picture_of(address: Option<&str>) -> Option<Vec<String>> {
    let code = QrCode::encode_text(address?, QrCodeEcc::Medium).ok()?;
    let side = code.size();
    let dot = |x, y| if code.get_module(x, y) { '1' } else { '0' };
    let lines = (0..side).map(|y| (0..side).map(|x| dot(x, y)).collect());
    Some(lines.collect())
}

fn nobody_waits() -> Failure {
    Failure::new("sign-in-expired", "no sign-in in progress")
}

fn even_cut<T>(
    waiting: &mut SignIn,
    ask: impl Fn(&mut SignIn) -> directec_steam_network::Result<T>,
) -> Result<T, Failure> {
    match ask(waiting) {
        Err(Error::Network(_)) => {
            waiting.go_on_with(Client::connect()?);
            Ok(ask(waiting)?)
        }
        answer => Ok(answer?),
    }
}

fn confirm(core: &Core, code: &Code) -> Result<Value, Failure> {
    let mut waiting = lock(&core.sign_in);
    let waiting = waiting.as_mut().ok_or_else(nobody_waits)?;
    even_cut(waiting, |waiting| waiting.confirm(code.kind, &code.code))?;
    Ok(Value::Null)
}

fn state(core: &Core) -> Result<Value, Failure> {
    let mut waiting = lock(&core.sign_in);
    let step = even_cut(waiting.as_mut().ok_or_else(nobody_waits)?, SignIn::step)?;
    Ok(match step {
        Step::Waiting { address, is_seen } => {
            json!({ "address": address, "code": picture_of(address.as_deref()), "is_seen": is_seen })
        }
        Step::Done(session) => {
            *waiting = None;
            json!({ "session": session })
        }
    })
}

fn games(account: &Account) -> Result<Value, Failure> {
    let mut client = signed_in(&account.session)?;
    let library = Library::read(&mut client)?;
    let games = library.games(&mut client)?;
    let described: Result<Vec<Value>, Failure> = games
        .iter()
        .map(|game| {
            let mut described = answer(game)?;
            let depots = game.depots_for(&account.language);
            described["bytes"] = depots.iter().map(|depot| depot.size).sum::<u64>().into();
            Ok(described)
        })
        .collect();
    Ok(described?.into())
}

fn steam_folder(core: &Core) -> Result<PathBuf, Failure> {
    let folder = core.steam_folder();
    if directec_steam::program_in(&folder).is_none() {
        return Err(Failure::new("steam-missing", "the client is not installed"));
    }
    Ok(folder)
}

fn install(core: &Core, request: &Install) -> Result<Value, Failure> {
    let steamapps = steam_folder(core)?.join("steamapps");
    let place = Installation::new(&steamapps, request.game.id, &request.game.folder)?;
    if let Some(disk) = &request.disk {
        place.put_on(disk)?;
    }
    if place.is_away() {
        return Err(Failure::new("disk-away", "the disk is not plugged in"));
    }
    core.follow(&request.job, |job| {
        job.show("preparing");
        let pace = pace(request.speed);
        let choice = Choice {
            language: request.language.clone(),
        };
        let mut client = signed_in(&request.session)?;
        let depots = Depots::prepare(&mut client, &request.game, &choice, pace.connections)?;
        drop(client);
        job.show("downloading");
        let folder = depots.install(&place, pace, request.is_repair, &job.progress)?;
        answer(folder)
    })
}

fn remove(core: &Core, game: &Installed) -> Result<Value, Failure> {
    let steamapps = core.steam_folder().join("steamapps");
    Installation::new(&steamapps, game.id, &game.folder)?.remove()?;
    Ok(Value::Null)
}

fn hand_over(core: &Core, account: &Account) -> Result<Value, Failure> {
    let steam = steam_folder(core)?;
    let prefix = core.steam_prefix();
    let is_new = account.session.hand_over(&steam, &prefix.join(LOCAL))?;
    let path = prefix.join("user.reg");
    let mut registry = RegistryFile::load(&path)?;
    let before = registry.to_text();
    let name = Registered::String(account.session.account.clone());
    registry.set(CLIENT, "AutoLoginUser", &name);
    registry.set(CLIENT, "RememberPassword", &Registered::Dword(1));
    if is_new {
        let language = Registered::String(account.language.clone());
        registry.set(CLIENT, "Language", &language);
    }
    if registry.to_text() != before {
        registry.save(&path)?;
    }
    Ok(Value::Null)
}

fn forget(core: &Core, name: &Name) -> Result<Value, Failure> {
    match &name.token {
        Some(token) => {
            let session = Session {
                account: name.account.clone(),
                token: token.clone(),
            };
            big_picture::forget_one(core, &session, name.is_playing)?;
        }
        None => big_picture::forget(core)?,
    }
    let prefix = core.steam_prefix();
    if prefix.exists() {
        handover::forget(&prefix.join(LOCAL), &name.account)?;
    }
    Ok(Value::Null)
}

fn client(core: &Core, name: &JobName) -> Result<Value, Failure> {
    let steam = steam_folder(core)?;
    core.follow(&name.job, |job| {
        job.show("preparing");
        let web = Web::new(1);
        let official = Official::find(&web)?;
        job.show("downloading");
        official.download(&web, &steam, &job.progress)?;
        Ok(json!({ "version": official.version }))
    })
}

impl Core {
    pub(crate) fn follow(
        &self,
        name: &str,
        work: impl FnOnce(&Job) -> Result<Value, Failure>,
    ) -> Result<Value, Failure> {
        let job = self.start_job(name);
        let result = work(&job);
        self.end_job(name);
        result
    }
}

#[cfg(test)]
pub(crate) fn is_online(method: &str) -> bool {
    ["steam/sign-in", "steam/games", "steam/install"].contains(&method)
}

#[cfg(test)]
pub(crate) fn understand(method: &str, request: &str) -> Result<(), Failure> {
    match method {
        "steam/sign-in" => read::<Way>(request).map(drop),
        "steam/games" => read::<Account>(request).map(drop),
        _ => read::<Install>(request).map(drop),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::Ordering;

    fn core() -> (tempfile::TempDir, Core) {
        let files = tempfile::tempdir().unwrap();
        let core = Core::new(files.path().to_str().unwrap(), "/none").unwrap();
        (files, core)
    }

    fn ask(core: &Core, method: &str, request: Value) -> Result<Value, &'static str> {
        let result = dispatch(core, method, &request.to_string()).unwrap();
        result.map_err(|failure| failure.code)
    }

    #[test]
    fn a_refusal_of_steam_tells_what_to_do() {
        let code = |end| serde_json::to_value(refused(end)).unwrap()["code"].clone();
        assert_eq!(code(End::SignIn(5)), "sign-in-expired");
        assert_eq!(code(End::SignIn(0)), "offline");
        assert_eq!(code(End::SignIn(84)), "too-many-tries");
        assert_eq!(code(End::Start(5)), "steam-refused");
        assert_eq!(code(End::Start(35)), "signed-in-elsewhere");
        assert_eq!(code(End::Start(18)), "steam-game-missing");
        assert_eq!(code(End::Offline), "steam-offline-first");
    }

    #[test]
    fn a_game_waits_for_the_client_of_valve() {
        let (_files, core) = core();
        let request = json!({
            "job": "1", "session": { "account": "otter", "token": "secret" },
            "game": { "id": 10, "name": "Otter", "is_shared": false, "folder": "Otter",
                "build": 1, "bought": 0, "cover": null, "banner": null, "depots": [] },
            "language": "french", "speed": "automatic",
        });
        assert_eq!(ask(&core, "steam/install", request), Err("steam-missing"));
        assert_eq!(
            ask(&core, "steam/client", json!({ "job": "1" })),
            Err("steam-missing")
        );
    }

    #[test]
    fn an_address_has_a_picture() {
        let picture = picture_of(Some("https://s.team/q/1/1234567890123456789")).unwrap();
        assert!(picture.len() >= 21 && picture.iter().all(|line| line.len() == picture.len()));
        for (line, expected) in picture.iter().zip([
            "1111111", "1000001", "1011101", "1011101", "1011101", "1000001", "1111111",
        ]) {
            assert!(line.starts_with(expected), "{line}");
        }
        assert_eq!(picture_of(None), None);
    }

    #[test]
    fn nothing_is_asked_without_a_sign_in() {
        let (_files, core) = core();
        assert_eq!(
            ask(&core, "steam/sign-in-state", json!({})),
            Err("sign-in-expired")
        );
        let code = json!({ "kind": "email", "code": "ABCDE" });
        assert_eq!(
            ask(&core, "steam/sign-in-code", code),
            Err("sign-in-expired")
        );
        assert_eq!(ask(&core, "steam/sign-in-end", json!({})), Ok(Value::Null));
        assert_eq!(
            ask(&core, "steam/sign-in", json!({ "way": "magic" })),
            Err("bad-request")
        );
        assert!(dispatch(&core, "steam/other", "{}").is_none());
    }

    #[test]
    fn a_removed_game_leaves_the_others() {
        let (_files, core) = core();
        let steamapps = core.steam_folder().join("steamapps");
        for name in ["Otter", "Badger"] {
            fs::create_dir_all(steamapps.join("common").join(name)).unwrap();
        }
        fs::write(steamapps.join("appmanifest_10.acf"), "").unwrap();
        ask(
            &core,
            "steam/remove",
            json!({ "id": 10, "folder": "Otter" }),
        )
        .unwrap();
        assert!(!steamapps.join("appmanifest_10.acf").exists());
        assert!(!steamapps.join("common/Otter").exists());
        assert!(steamapps.join("common/Badger").exists());
        let outside = json!({ "id": 10, "folder": ".." });
        assert_eq!(ask(&core, "steam/remove", outside), Err("store-changed"));
    }

    #[test]
    fn the_client_of_valve_opens_with_the_account() {
        let (_files, core) = core();
        let token = "e30.eyJzdWIiOiI3NjU2MTE5Nzk2MDI2NTcyOSJ9.c2ln";
        let request = json!({
            "session": { "account": "otter", "token": token }, "language": "french",
        });
        let hand_over = || ask(&core, "steam/hand-over", request.clone());
        let forget = || ask(&core, "steam/forget", json!({ "account": "otter" }));
        assert_eq!(hand_over(), Err("steam-missing"));
        assert_eq!(forget(), Ok(Value::Null));

        let steam = core.steam_folder();
        fs::create_dir_all(&steam).unwrap();
        fs::write(steam.join("steam.exe"), "").unwrap();
        let registry = core.steam_prefix().join("user.reg");
        let settings = "[Software\\\\Valve\\\\Steam] 1\n\"Language\"=\"english\"\n\"Restart\"=dword:00000000\n";
        fs::write(&registry, format!("WINE REGISTRY Version 2\n\n{settings}")).unwrap();
        let read = || fs::read_to_string(&registry).unwrap();
        assert_eq!(hand_over(), Ok(Value::Null));
        assert!(read().contains("\"AutoLoginUser\"=\"otter\""));
        assert!(read().contains("\"Language\"=\"french\""));
        assert!(read().contains("\"Restart\"=dword:00000000"));
        let secrets = core.steam_prefix().join(LOCAL).join("local.vdf");
        assert!(!fs::read_to_string(&secrets).unwrap().contains(token));

        fs::write(&registry, read().replace("french", "spanish")).unwrap();
        assert_eq!(hand_over(), Ok(Value::Null));
        assert!(read().contains("\"Language\"=\"spanish\""));

        let before = fs::read_to_string(&secrets).unwrap();
        assert_eq!(forget(), Ok(Value::Null));
        assert!(fs::read_to_string(&secrets).unwrap().len() < before.len());
    }

    #[test]
    fn a_job_is_followed_and_cancelled_by_its_name() {
        let (_files, core) = core();
        let result = core.follow("7", |job| {
            job.show("downloading");
            job.progress.total.store(100, Ordering::Relaxed);
            job.progress.done.store(40, Ordering::Relaxed);
            job.progress.received.store(30, Ordering::Relaxed);
            job.progress.written.store(70, Ordering::Relaxed);
            job.progress.size.store(200, Ordering::Relaxed);
            let seen = core.call("jobs/progress", r#"{"job":"7"}"#);
            assert_eq!(
                seen,
                r#"{"ok":{"bytes":40,"received":30,"size":200,"stage":"downloading","total":100,"written":70}}"#
            );
            core.call("jobs/cancel", r#"{"job":"7"}"#);
            Ok(json!(job.progress.is_cancelled.load(Ordering::Relaxed)))
        });
        assert_eq!(result, Ok(Value::Bool(true)));
        assert_eq!(
            core.call("jobs/progress", r#"{"job":"7"}"#),
            r#"{"ok":null}"#
        );
    }
}

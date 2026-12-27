// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::core::{answer, read, Core, Failure};
use crate::steam::pace;
use directec_epic_network::{Epic, Error, Game, Installed, Place, Session};
use directec_runtime::split_arguments;
use directec_steam::Speed;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const CONNECTIONS: usize = 8;

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::new(error.name(), error)
    }
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
struct Account {
    session: Session,
}

#[derive(Deserialize)]
struct Question {
    session: Session,
    language: String,
}

#[derive(Deserialize)]
struct Weighed {
    session: Session,
    game: Game,
}

#[derive(Deserialize)]
struct Install {
    job: String,
    session: Session,
    game: Game,
    root: PathBuf,
    speed: Speed,
    #[serde(default)]
    is_repair: bool,
}

#[derive(Deserialize)]
struct Roots {
    roots: Vec<PathBuf>,
}

#[derive(Deserialize)]
struct Removed {
    root: PathBuf,
    app: String,
    folder: String,
}

pub(crate) fn dispatch(core: &Core, method: &str, request: &str) -> Option<Result<Value, Failure>> {
    Some(match method {
        "epic/sign-in" => read(request).and_then(|code: Code| {
            let session = Epic::new(1).sign_in(code.code.trim())?;
            Ok(json!({ "session": session }))
        }),
        "epic/renew" => read(request).and_then(|account: Account| {
            let session = Epic::new(1).renew(&account.session)?;
            Ok(json!({ "session": session }))
        }),
        "epic/sign-out" => read(request).and_then(|account: Account| {
            Epic::new(1).sign_out(&account.session)?;
            Ok(Value::Null)
        }),
        "epic/games" => read(request).and_then(|question: Question| {
            answer(Epic::new(CONNECTIONS).games(&question.session, &question.language)?)
        }),
        "epic/size" => read(request).and_then(|one: Weighed| {
            let bytes = Epic::new(1).size(&one.session, &one.game)?;
            Ok(json!({ "bytes": bytes }))
        }),
        "epic/installed" => read(request).and_then(|all: Roots| {
            let games = all.roots.iter().flat_map(|root| Installed::all(root));
            answer(games.collect::<Vec<Installed>>())
        }),
        "epic/install" => read(request).and_then(|request| install(core, &request)),
        "epic/remove" => read(request).and_then(|game: Removed| {
            Place::new(&game.root, &game.app, &game.folder)?.remove()?;
            Ok(Value::Null)
        }),
        _ => return None,
    })
}

fn install(core: &Core, request: &Install) -> Result<Value, Failure> {
    core.follow(&request.job, |job| {
        job.show("preparing");
        let pace = pace(request.speed);
        let epic = Epic::new(CONNECTIONS);
        let build = epic.build(&request.session, &request.game, pace.connections)?;
        job.show("downloading");
        answer(build.install(&request.root, pace, request.is_repair, &job.progress)?)
    })
}

#[derive(Debug, Clone, Deserialize)]
pub struct Player {
    session: Option<Session>,
    game: Game,
    #[serde(default)]
    arguments: String,
    language: String,
    #[serde(default)]
    is_offline: bool,
}

impl Player {
    pub fn words(&self, epic: &Epic, folder: &Path) -> Result<Vec<String>, Error> {
        let mut words = split_arguments(&self.arguments);
        let Some(session) = &self.session else {
            return Ok(words);
        };
        let alone = || session.presentation(&self.game, &self.language);
        if self.is_offline && self.game.is_offline {
            words.extend(alone());
            return Ok(words);
        }
        words.extend(
            match epic.greeting(session, &self.game, folder, &self.language) {
                Err(error) if error.name() == "offline" && self.game.is_offline => alone(),
                greeting => greeting?,
            },
        );
        Ok(words)
    }
}

#[cfg(test)]
pub(crate) fn is_online(method: &str) -> bool {
    [
        "epic/sign-in",
        "epic/sign-out",
        "epic/games",
        "epic/size",
        "epic/install",
    ]
    .contains(&method)
}

#[cfg(test)]
pub(crate) fn understand(method: &str, request: &str) -> Result<(), Failure> {
    match method {
        "epic/sign-in" => read::<Code>(request).map(drop),
        "epic/sign-out" => read::<Account>(request).map(drop),
        "epic/games" => read::<Question>(request).map(drop),
        "epic/size" => read::<Weighed>(request).map(drop),
        _ => read::<Install>(request).map(drop),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use directec_epic_network::Hosts;
    use std::fs;

    fn core() -> (tempfile::TempDir, Core) {
        let files = tempfile::tempdir().unwrap();
        let core = Core::new(files.path().to_str().unwrap(), "/none").unwrap();
        (files, core)
    }

    fn ask(core: &Core, method: &str, request: Value) -> Result<Value, &'static str> {
        let result = dispatch(core, method, &request.to_string()).unwrap();
        result.map_err(|failure| failure.code)
    }

    fn session(ends: u64) -> Value {
        json!({ "account": "Otter", "id": "a1", "access": "x", "refresh": "y",
            "ends": ends, "refresh_ends": ends })
    }

    fn game(is_offline: bool) -> Value {
        json!({ "app": "Fish", "namespace": "n1", "item": "i1", "name": "Fish", "version": "1",
            "folder": "Fish", "cover": null, "banner": null, "is_offline": is_offline,
            "wants_proof": false, "other_launcher": null, "extensions": [] })
    }

    #[test]
    fn a_session_is_only_renewed_when_it_has_to_be() {
        let (_files, core) = core();
        let ask = |ends| ask(&core, "epic/renew", json!({ "session": session(ends) }));
        assert_eq!(ask(1 << 40).unwrap(), json!({ "session": null }));
        assert_eq!(ask(1).unwrap_err(), "sign-in-expired");
    }

    #[test]
    fn installed_games_are_found_then_removed() {
        let (files, core) = core();
        let root = files.path().join("epic");
        let folder = root.join("Fish");
        fs::create_dir_all(folder.join("Bin")).unwrap();
        fs::write(folder.join("Bin/Fish.exe"), "x").unwrap();
        fs::create_dir_all(root.join("directec")).unwrap();
        let record = json!({ "game": game(true), "version": "1", "executable": "Bin/Fish.exe",
            "arguments": "", "folder": folder, "bytes": 1 });
        fs::write(root.join("directec/Fish.json"), record.to_string()).unwrap();

        let roots = json!({ "roots": [files.path().join("absent"), root] });
        let found = ask(&core, "epic/installed", roots.clone()).unwrap();
        assert_eq!(found, json!([record]));
        let removed = json!({ "root": root, "app": "Fish", "folder": "Fish" });
        ask(&core, "epic/remove", removed).unwrap();
        assert_eq!(ask(&core, "epic/installed", roots).unwrap(), json!([]));
        assert!(!folder.exists());
    }

    #[test]
    fn a_game_starts_without_network_if_it_can() {
        let nobody = || "http://127.0.0.1:9".to_owned();
        let hosts = Hosts {
            account: nobody(),
            launcher: nobody(),
            catalog: nobody(),
            commerce: nobody(),
        };
        let epic = Epic::at(hosts, 1);
        let words = |can_be_offline, is_offline| {
            let player = json!({ "session": session(1 << 40), "game": game(can_be_offline),
                "arguments": "-a \"b c\"", "language": "fr", "is_offline": is_offline });
            let player: Player = serde_json::from_value(player).unwrap();
            player.words(&epic, Path::new("/none"))
        };
        for is_known in [true, false] {
            let words = words(true, is_known).unwrap();
            assert_eq!(words[..3], ["-a", "b c", "-epicapp=Fish"]);
            assert!(!words.iter().any(|word| word.starts_with("-AUTH")));
        }
        assert_eq!(words(false, true).unwrap_err().name(), "offline");

        let nobody =
            json!({ "session": null, "game": game(false), "arguments": "-a", "language": "fr" });
        let nobody: Player = serde_json::from_value(nobody).unwrap();
        assert_eq!(nobody.words(&epic, Path::new("/none")).unwrap(), ["-a"]);
    }
}

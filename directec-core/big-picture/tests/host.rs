// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_big_picture::{
    Battery, Game, GameState, Header, Host, Letter, Machine, Network, Pad, Player, Progress,
    Storage, Wish,
};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

const FRIENDS: u32 = 767;

struct Trial {
    host: Host,
    folder: tempfile::TempDir,
}

fn host_in(folder: &Path) -> Host {
    let machine = Machine {
        language: "french".into(),
        ..Default::default()
    };
    Host::new(machine, folder.join("choices.json"))
}

fn trial() -> Trial {
    let folder = tempfile::tempdir().unwrap();
    let host = host_in(folder.path());
    Trial { host, folder }
}

fn player() -> Player {
    Player {
        account: "otter".into(),
        steam_id: 76_561_197_960_265_770,
        country: "FR".into(),
        is_online: true,
        is_offline: false,
    }
}

fn game(id: u32, state: GameState) -> Game {
    Game {
        id,
        name: format!("Otter {id}"),
        bytes: 1000,
        state,
        ..Default::default()
    }
}

impl Trial {
    fn out(&self) -> (Vec<Value>, Vec<Wish>) {
        let out = self.host.next(Duration::ZERO);
        (out.page, out.wishes)
    }

    fn call(&self, path: &str, values: Value) -> (Value, Vec<Wish>) {
        self.out();
        let message = json!({ "i": 9, "p": path, "a": values });
        assert!(self.host.receive(&message.to_string()).is_empty());
        let (page, wishes) = self.out();
        let answer = page.into_iter().find(|message| message["r"] == 9);
        (answer.expect("an answer"), wishes)
    }

    fn listen(&self, path: &str, function: u64) -> Vec<Value> {
        self.out();
        let message = json!({ "p": path, "a": [{ "$f": function }] });
        self.host.receive(&message.to_string());
        self.heard(function)
    }

    fn heard(&self, function: u64) -> Vec<Value> {
        let (page, _) = self.out();
        page.into_iter()
            .filter(|message| message["f"] == function)
            .map(|message| message["a"].clone())
            .collect()
    }
}

fn letter(kind: u32, method: &str) -> Letter {
    Letter {
        kind,
        header: Header {
            method: Some(method.into()),
            ..Default::default()
        },
        body: vec![8, 1],
    }
}

fn text_of(letter: &Letter) -> String {
    data_encoding::BASE64.encode(&letter.write())
}

#[test]
fn a_game_is_only_removed_once_the_player_said_so() {
    let trial = trial();
    let path = "Installs.OpenUninstallWizard";
    trial.listen("Installs.RegisterForShowConfirmUninstall", 4);
    for values in [json!([[70, 80], "0"]), json!([[70, 80], "0", false])] {
        let message = json!({ "p": path, "a": values });
        trial.host.receive(&message.to_string());
        let (page, wishes) = trial.out();
        assert_eq!(page, [json!({ "f": 4, "a": [[70, 80], false] })]);
        assert_eq!(wishes, []);
    }
    let (_, wishes) = trial.call(path, json!([[70, 80], "0", true]));
    let expected = [Wish::Remove { app: 70 }, Wish::Remove { app: 80 }];
    assert_eq!(wishes, expected);
}

#[test]
fn the_player_leaves_closes_or_restarts() {
    let trial = trial();
    let wish = |path| trial.call(path, json!([true])).1;
    assert_eq!(wish("UI.ExitBigPictureMode"), [Wish::Leave]);
    assert_eq!(wish("Window.Minimize"), [Wish::Leave]);
    assert_eq!(wish("User.StartShutdown"), [Wish::Close]);
    assert_eq!(wish("User.StartRestart"), [Wish::Reload]);
    assert_eq!(wish("User.SignOutAndRestart"), [Wish::SignOut]);
    for path in ["Window.Minimize", "UI.ExitBigPictureMode"] {
        trial.host.receive(&json!({ "p": path }).to_string());
    }
    assert_eq!(trial.out().1, [Wish::Leave]);
}

#[test]
fn games_are_played_installed_and_paused() {
    let trial = trial();
    let wish = |path, values| trial.call(path, values).1;
    let id = json!(["70", "", -1, 100]);
    assert_eq!(wish("Apps.RunGame", id), [Wish::Play { app: 70 }]);
    let wizard = wish("Installs.OpenInstallWizard", json!([[70]]));
    assert_eq!(wizard, [Wish::Install { app: 70 }]);
    let paused = wish("Downloads.PauseAppUpdate", json!([70]));
    assert_eq!(paused, [Wish::Pause { app: 70 }]);
    assert_eq!(wish("Apps.RunGame", json!(["99999999999999999", ""])), []);
}

#[test]
fn only_what_moved_is_told_again() {
    let trial = trial();
    let games = vec![
        game(70, GameState::Downloading),
        game(220, GameState::Ready),
    ];
    trial.host.set_games(games, 5);
    let path = "Apps.RegisterForAppOverviewChanges";
    assert_eq!(trial.listen(path, 3).len(), 1);
    let step = |id, state, progress| Progress {
        id,
        state,
        progress,
    };
    let same = [step(1, GameState::Ready, 0), step(220, GameState::Ready, 0)];
    trial.host.advance(&same, 5);
    assert!(trial.heard(3).is_empty());
    let moved = [step(70, GameState::Downloading, 12)];
    trial.host.advance(&moved, 5);
    assert_eq!(trial.heard(3).len(), 1);
    trial.host.advance(&moved, 5);
    assert!(trial.heard(3).is_empty());
}

#[test]
fn addresses_of_steam_lead_to_what_they_name() {
    let trial = trial();
    let follow = |address: &str| {
        trial.out();
        trial.host.follow(address);
        trial.out()
    };
    assert_eq!(follow("steam://run/70//-novid").1, [Wish::Play { app: 70 }]);
    assert_eq!(follow("steam://install/70").1, [Wish::Install { app: 70 }]);
    for (function, name) in [(1, "open"), (2, "open/downloads"), (3, "openurl")] {
        let listen = json!([name, { "$f": function }]);
        let message = json!({ "p": "URL.RegisterForRunSteamURL", "a": listen });
        trial.host.receive(&message.to_string());
    }
    let address = "steam://open/downloads";
    let expected = json!({ "f": 2, "a": [0, address] });
    assert_eq!(follow(address), (vec![expected], vec![]));
    assert_eq!(follow("steam://open/games?x=1").0[0]["f"], 1);
    for address in ["steam://opened", "https://run/70", "steam://run/otter"] {
        assert_eq!(follow(address), (vec![], vec![]));
    }
    trial.listen("Installs.RegisterForShowConfirmUninstall", 4);
    let question = json!({ "f": 4, "a": [[70], false] });
    assert_eq!(follow("steam://uninstall/70").0, [question]);
    let (_, wishes) = trial.call("URL.ExecuteSteamURL", json!(["steam://run/70"]));
    assert_eq!(wishes, [Wish::Play { app: 70 }]);
}

#[test]
fn the_keyboard_starts_in_the_language_of_the_player() {
    let trial = trial();
    let layout = || trial.call("Storage.GetJSON", json!(["keyboard_layout"])).0;
    let first = layout()["v"].clone();
    let first: Value = serde_json::from_str(first.as_str().unwrap()).unwrap();
    assert_eq!(
        first,
        json!({ "currentLayout": 7, "selectedLayouts": [7, 0] })
    );
    trial.call("Storage.SetString", json!(["keyboard_layout", "own"]));
    assert_eq!(layout()["v"], "own");
}

#[test]
fn a_connection_that_rests_is_not_a_failure() {
    let trial = trial();
    trial.host.set_player(Some(player()));
    trial.listen("User.RegisterForCurrentUserChanges", 6);
    trial.host.rest();
    assert_eq!(trial.heard(6)[0][0]["bIsOfflineMode"], false);
    trial.host.lose_steam();
    assert_eq!(trial.heard(6)[0][0]["bIsOfflineMode"], true);
}

#[test]
fn only_real_addresses_leave_the_application() {
    let trial = trial();
    let browse = |address: &str| trial.call("System.OpenInSystemBrowser", json!([address])).1;
    let address = "https://help.steampowered.com/";
    let expected = Wish::Browse {
        address: address.into(),
    };
    assert_eq!(browse(address), [expected]);
    assert_eq!(browse("intent://other"), []);
    assert_eq!(browse("file:///data"), []);
}

#[test]
fn choices_are_kept_for_the_next_time() {
    let trial = trial();
    let name = "CachedBatteryPreferences";
    let read = |host: &Host| {
        host.receive(&json!({ "i": 1, "p": "Storage.GetString", "a": [name] }).to_string());
        host.next(Duration::ZERO).page[0]["v"].clone()
    };
    assert_eq!(read(&trial.host), r#"{"bShowBatteryPercentage":true}"#);
    let choice = r#"{"bShowBatteryPercentage":false}"#;
    trial.call("Storage.SetString", json!([name, choice]));
    assert_eq!(read(&trial.host), choice);
    assert_eq!(read(&host_in(trial.folder.path())), choice);

    trial.call("CloudStorage.WriteKey", json!(["library", "[1]"]));
    let kept = trial.host.file("/cloudstorage/library.json");
    assert_eq!(kept.as_deref(), Some("[1]"));
    assert_eq!(trial.host.file("/etc/passwd"), None);
}

#[test]
fn the_phone_is_shown_and_followed() {
    let trial = trial();
    let path = "System.RegisterForBatteryStateChanges";
    assert_eq!(trial.listen(path, 1).len(), 1);
    let battery = Battery {
        level: Some(42),
        is_plugged: true,
        is_charging: true,
        ..Default::default()
    };
    trial.host.set_battery(battery);
    let heard = trial.heard(1);
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0][0]["bHasBattery"], true);
    let level = heard[0][0]["flLevel"].as_f64().unwrap();
    assert!((level - 0.42).abs() < 0.001, "{level}");
    trial.host.set_battery(battery);
    assert!(trial.heard(1).is_empty());

    let path = "System.Network.RegisterForConnectivityTestChanges";
    assert_eq!(trial.listen(path, 2).len(), 1);
    trial.host.set_network(Network {
        is_online: true,
        ..Default::default()
    });
    assert_eq!(trial.heard(2).len(), 1);

    trial.host.set_storage(Storage {
        all: 1000,
        free: 400,
    });
    let (answer, _) = trial.call("InstallFolder.GetInstallFolders", json!([]));
    assert_eq!(answer["v"][0]["nCapacity"], 1000);
    assert_eq!(answer["v"][0]["nFreeSpace"], 400);
}

#[test]
fn a_controller_moves_and_opens_the_menu() {
    let trial = trial();
    trial.host.set_pads(vec![Pad {
        vendor: 0x045E,
        product: 0x028E,
        ..Default::default()
    }]);
    trial.listen("Input.RegisterForControllerInputMessages", 1);
    trial.listen("System.UI.RegisterForSystemKeyEvents", 2);
    trial.host.hold(0, 1, [0; 6]);
    trial.host.hold(0, 1, [0; 6]);
    assert_eq!(trial.heard(1), [json!([0, 0, true, 0, 0])]);
    trial.host.hold(0, 1 << 5, [0; 6]);
    let (page, _) = trial.out();
    let released = json!({ "f": 1, "a": [0, 0, false, 0, 0] });
    let menu = json!({ "f": 2, "a": [{ "eKey": 0, "nControllerIndex": 0, "nAppID": 0 }] });
    assert!(page.contains(&released) && page.contains(&menu), "{page:?}");
}

#[test]
fn a_held_direction_goes_on() {
    const RIGHT: u32 = 1 << 14;
    let trial = trial();
    trial.listen("Input.RegisterForControllerInputMessages", 1);
    let press = |is_pressed: bool| json!({ "f": 1, "a": [0, 23, is_pressed, 0, 0] });
    trial.host.hold(0, RIGHT, [0; 6]);
    assert_eq!(trial.out().0, [press(true)]);
    let wait = Duration::from_secs(5);
    let start = std::time::Instant::now();
    for _ in 0..2 {
        assert_eq!(trial.host.next(wait).page, [press(false), press(true)]);
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed > Duration::from_millis(400) && elapsed < wait,
        "{elapsed:?}"
    );
    trial.host.hold(0, 0, [0; 6]);
    assert_eq!(trial.out().0, [press(false)]);
    assert!(trial.host.next(Duration::from_millis(600)).page.is_empty());
    trial.host.hold(0, 1, [0; 6]);
    trial.out();
    assert!(trial.host.next(Duration::from_millis(600)).page.is_empty());
}

#[test]
fn the_pages_are_shown_once_they_are_ready() {
    let trial = trial();
    let drawn = || trial.call("UI.NotifyStartupPainted", json!([])).1;
    assert_eq!(drawn(), [Wish::Shown]);
    trial.host.set_player(Some(player()));
    (trial.host).receive(&json!({ "p": "opened", "a": [] }).to_string());
    assert!(drawn().is_empty());
    let (_, wishes) = trial.call("UI.NotifyAppInitialized", json!([]));
    assert_eq!(wishes, [Wish::Shown]);
}

#[test]
fn a_page_that_opens_again_keeps_what_the_application_has_to_do() {
    let trial = trial();
    trial.host.wish(Wish::Cookies);
    trial.host.view_says(1, "set-title", json!(["Otter"]));
    (trial.host).receive(&json!({ "p": "opened", "a": [] }).to_string());
    assert_eq!(trial.out(), (vec![], vec![Wish::Cookies]));
}

#[test]
fn downloads_are_described_in_full() {
    let trial = trial();
    let mut coming = game(70, GameState::Downloading);
    coming.progress = 40;
    trial
        .host
        .set_games(vec![coming, game(80, GameState::Ready)], 50);
    let heard = trial.listen("Downloads.RegisterForDownloadOverview", 1);
    let overview = &heard[0][0];
    assert_eq!(overview["update_appid"], 70);
    assert_eq!(overview["overall_percent_complete"], 40);
    assert_eq!(overview["update_seconds_remaining"], 12);
    let heard = trial.listen("Downloads.RegisterForDownloadItems", 2);
    let items = heard[0][1][0]["item_data"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    for described in [overview, &items[0]] {
        let kinds = described["update_type_info"].as_array().unwrap();
        assert_eq!(kinds.len(), 3);
        assert!(kinds.iter().all(|kind| kind["progress"][6].is_object()));
    }
}

#[test]
fn messages_reach_steam_and_their_answers_the_page() {
    let trial = trial();
    let question = letter(151, "Player.GetProfileItemsEquipped#1");
    let ask = |path: &str, id: u32| {
        let message = json!({ "i": id, "p": path, "a": [1, { "$b": text_of(&question) }] });
        trial.host.receive(&message.to_string())
    };
    let binary = "SharedConnection.SendMsgAndAwaitBinaryResponse";
    assert!(ask(binary, 5).is_empty());
    assert_eq!(trial.out().0[0]["r"], 5);

    trial.host.set_player(Some(player()));
    trial.out();
    let asked = ask(binary, 6);
    assert_eq!(asked.len(), 1);
    assert_eq!((asked[0].ticket, &asked[0].letter), (Some(6), &question));
    assert!(trial.out().0.is_empty());
    let answer = letter(147, "");
    trial.host.steam_says(answer.clone(), Some(6));
    let expected = json!({ "r": 6, "v": { "$b": text_of(&answer) } });
    assert_eq!(trial.out().0, [expected]);

    ask("SharedConnection.SendMsgAndAwaitResponse", 7);
    trial.host.steam_says(answer.clone(), Some(7));
    let expected = json!({ "r": 7, "v": text_of(&answer) });
    assert_eq!(trial.out().0, [expected]);

    ask(binary, 8);
    trial.host.steam_is_silent(8);
    assert!(trial.out().0[0]["e"].is_string());
}

#[test]
fn what_steam_said_first_is_not_lost() {
    let trial = trial();
    let friends = letter(FRIENDS, "");
    trial.host.steam_says(friends.clone(), None);
    trial.listen("SharedConnection.RegisterOnBinaryMessageReceived", 1);
    let subscribe = json!({ "p": "SharedConnection.SubscribeToEMsg", "a": [1, FRIENDS] });
    trial.host.receive(&subscribe.to_string());
    let expected = json!([{ "$b": text_of(&friends) }]);
    assert_eq!(trial.heard(1), std::slice::from_ref(&expected));
    (trial.host).receive(&json!({ "p": "opened", "a": [] }).to_string());
    trial.listen("SharedConnection.RegisterOnBinaryMessageReceived", 2);
    trial.host.receive(&subscribe.to_string());
    assert_eq!(trial.heard(2), [expected]);
}

#[test]
fn what_is_missing_is_answered_and_noted_once() {
    let trial = trial();
    for _ in 0..2 {
        let (answer, wishes) = trial.call("Bluetooth.Otter", json!([]));
        assert_eq!((answer, wishes), (json!({ "r": 9 }), vec![]));
    }
    assert_eq!(trial.host.unknown(), ["Bluetooth.Otter"]);
    for message in ["", "{", "[]", r#"{"a":3}"#, r#"{"s":1,"b":"?"}"#] {
        trial.host.receive(message);
    }
}

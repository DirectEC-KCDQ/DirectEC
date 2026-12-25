// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::addresses;
use crate::games::{Game, Played, Progress, State as Stage};
use crate::phone::{self, Battery, Held, Network, Pad};
use crate::proto as p;
use crate::settings::Settings;
use crate::wire::{self, bytes, read_bytes, Letter};
use prost::Message;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const SERVICE_CALL: u32 = 146;
const SERVICE_ANSWER: u32 = 147;
const REMEMBERED: [u32; 3] = [767, 5553, 5587];
const OK: i32 = 1;
const FAILED: i32 = 2;
const NO_CONNECTION: i32 = 3;
const NOT_FOUND: i32 = 9;
const CONNECTION: u32 = 1;
const CLOUD: &str = "cloudstorage/";
const ACHIEVEMENTS: &str = "appdetails/achievement_progress.json";
const EMPTY: [&str; 23] = [
    "Apps.GetAchievementsInTimeRange",
    "Apps.GetActiveGameActions",
    "Apps.GetBackupsInFolder",
    "Apps.GetDownloadedWorkshopItems",
    "Apps.GetLaunchOptionsForApp",
    "Apps.GetScreenshotsInTimeRange",
    "Apps.GetSubscribedWorkshopItemDetails",
    "Apps.GetSubscribedWorkshopItems",
    "Apps.ListFlatpakApps",
    "Console.GetAutocompleteSuggestions",
    "Customization.GetDownloadedStartupMovies",
    "Customization.GetLocalStartupMovies",
    "FamilySharing.GetAvailableLenders",
    "FriendSettings.GetEnabledFeatures",
    "Input.GetControllerPreviouslySeen",
    "Input.GetTouchMenuIconsForApp",
    "InstallFolder.GetPotentialFolders",
    "Overlay.GetOverlayBrowserInfo",
    "Screenshots.GetAllAppsLocalScreenshotsRange",
    "ServerBrowser.GetMultiplayerGames",
    "System.UI.GetGameWindowsInfo",
    "Updates.GetOSBranchList",
    "WebChat.GetOverlayChatBrowserInfo",
];
const REMOVAL: &str = "Installs.RegisterForShowConfirmUninstall";
const BATTERY_LEVEL: &str = "CachedBatteryPreferences";
const LEVEL_SHOWN: &str = r#"{"bShowBatteryPercentage":true}"#;
const KEYBOARD: &str = "keyboard_layout";
const KEYBOARDS: [(&str, u32); 4] = [
    ("french", 7),
    ("brazilian", 16),
    ("russian", 18),
    ("spanish", 19),
];
const HELD_LONG: Duration = Duration::from_millis(450);
const HELD_AGAIN: Duration = Duration::from_millis(100);
const MOST_WAITING: usize = 4096;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Machine {
    pub language: String,
    pub version: String,
    pub name: String,
    pub system: String,
    pub processor: String,
    pub cores: u32,
    pub megahertz: u32,
    pub memory: u64,
    pub graphics: String,
    pub graphics_driver: String,
    pub graphics_memory: u64,
    pub vulkan: String,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub time_zone: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Player {
    pub account: String,
    pub steam_id: u64,
    pub country: String,
    pub is_online: bool,
    pub is_offline: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum Wish {
    Cookies,
    Leave,
    Close,
    Reload,
    Shown,
    Play {
        app: u32,
    },
    Stop {
        app: u32,
    },
    Install {
        app: u32,
    },
    Pause {
        app: u32,
    },
    Remove {
        app: u32,
    },
    SignIn,
    SignOut,
    NetworkSettings,
    SoundSettings,
    BatterySettings,
    Rumble {
        slot: u32,
        low: u16,
        high: u16,
        milliseconds: u32,
    },
    Browse {
        address: String,
    },
    View {
        id: u32,
        what: String,
        values: Vec<Value>,
    },
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Outbox {
    pub page: Vec<Value>,
    pub wishes: Vec<Wish>,
}

impl Outbox {
    fn is_empty(&self) -> bool {
        self.page.is_empty() && self.wishes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    pub letter: Letter,
    pub ticket: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct Request {
    #[serde(default, rename = "i")]
    id: u64,
    #[serde(default, rename = "p")]
    path: String,
    #[serde(default, rename = "a")]
    values: Vec<Value>,
    #[serde(default, rename = "s")]
    socket: Option<u64>,
    #[serde(default, rename = "b")]
    content: Option<String>,
}

enum Answer {
    Nothing,
    Is(Value),
    Later,
    Refused(&'static str),
}

struct Listener {
    function: u64,
    about: Option<Value>,
}

struct State {
    machine: Machine,
    settings: Settings,
    out: Outbox,
    listeners: HashMap<String, Vec<Listener>>,
    letters: Vec<Outgoing>,
    in_text: HashSet<u64>,
    sockets: HashSet<u64>,
    kinds: HashSet<u32>,
    remembered: BTreeMap<u32, Letter>,
    player: Option<Player>,
    battery: Battery,
    network: Network,
    storage: Storage,
    pads: Vec<Pad>,
    held: HashMap<u32, Held>,
    again: Option<(u32, u32, Instant)>,
    games: BTreeMap<u32, Game>,
    played: BTreeMap<u32, Played>,
    has_games: bool,
    is_drawn: bool,
    is_ready: bool,
    speed: u64,
    files: HashMap<String, String>,
    unknown: VecDeque<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub struct Storage {
    pub all: u64,
    pub free: u64,
}

pub struct Host {
    state: Mutex<State>,
    wake: Condvar,
}

fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default()
}

fn whole(value: Option<&Value>) -> Option<u64> {
    let value = value?;
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

fn app(value: Option<&Value>) -> Option<u32> {
    let value = value?;
    whole(value.get(0).or(Some(value))).and_then(|id| u32::try_from(id).ok())
}

fn parts(step: &Value, has_game: bool) -> Value {
    let nothing = json!({ "bytes_in_progress": 0, "bytes_total": 0 });
    let parts = [(has_game, step), (false, &nothing), (false, &nothing)];
    let described = parts.map(|(has_update, step)| {
        json!({
            "completed": false,
            "has_update": has_update,
            "total_bytes": step["bytes_total"],
            "progress": vec![step; 7],
        })
    });
    json!(described)
}

impl Host {
    pub fn new(machine: Machine, memory: PathBuf) -> Self {
        Self {
            state: Mutex::new(State {
                machine,
                settings: Settings::open(&memory),
                out: Outbox::default(),
                listeners: HashMap::new(),
                letters: Vec::new(),
                in_text: HashSet::new(),
                sockets: HashSet::new(),
                kinds: HashSet::new(),
                remembered: BTreeMap::new(),
                player: None,
                battery: Battery::default(),
                network: Network::default(),
                storage: Storage::default(),
                pads: Vec::new(),
                held: HashMap::new(),
                again: None,
                games: BTreeMap::new(),
                played: BTreeMap::new(),
                has_games: false,
                is_drawn: false,
                is_ready: false,
                speed: 0,
                files: HashMap::new(),
                unknown: VecDeque::new(),
            }),
            wake: Condvar::new(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|broken| broken.into_inner())
    }

    fn change<T>(&self, work: impl FnOnce(&mut State) -> T) -> T {
        let mut state = self.state();
        let result = work(&mut state);
        if !state.out.is_empty() {
            self.wake.notify_all();
        }
        result
    }

    pub fn receive(&self, messages: &str) -> Vec<Outgoing> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Said {
            One(Request),
            Many(Vec<Request>),
        }
        let requests = match serde_json::from_str(messages) {
            Ok(Said::One(request)) => vec![request],
            Ok(Said::Many(requests)) => requests,
            Err(_) => return Vec::new(),
        };
        self.change(|state| {
            for request in requests {
                state.receive(request);
            }
            std::mem::take(&mut state.letters)
        })
    }

    pub fn next(&self, wait: Duration) -> Outbox {
        let end = Instant::now() + wait;
        let mut state = self.state();
        loop {
            let now = Instant::now();
            state.press_again(now);
            if !state.out.is_empty() || now >= end {
                return std::mem::take(&mut state.out);
            }
            let until = state.again.map_or(end, |(_, _, due)| due.min(end));
            (state, _) = (self.wake)
                .wait_timeout(state, until - now)
                .unwrap_or_else(|broken| broken.into_inner());
        }
    }

    pub fn file(&self, path: &str) -> Option<String> {
        let path = path.strip_prefix('/')?;
        let state = self.state();
        if path.starts_with(CLOUD) {
            let name = path.strip_suffix(".json")?;
            return state.settings.text(name).map(str::to_owned);
        }
        state.files.get(path).cloned()
    }

    pub fn unknown(&self) -> Vec<String> {
        self.state().unknown.drain(..).collect()
    }

    pub fn set_battery(&self, battery: Battery) {
        self.change(|state| {
            if state.battery != battery {
                state.battery = battery;
                state.tell("System.RegisterForBatteryStateChanges", None);
            }
        });
    }

    pub fn set_network(&self, network: Network) {
        self.change(|state| {
            if state.network != network {
                state.network = network;
                state.tell("System.Network.RegisterForDeviceChanges", None);
                state.tell("System.Network.RegisterForConnectivityTestChanges", None);
            }
        });
    }

    pub fn set_storage(&self, storage: Storage) {
        self.change(|state| {
            if state.storage != storage {
                state.storage = storage;
                state.tell("InstallFolder.RegisterForInstallFolderChanges", None);
            }
        });
    }

    pub fn set_pads(&self, pads: Vec<Pad>) {
        self.change(|state| {
            let before = std::mem::replace(&mut state.pads, pads);
            for gone in &before {
                if !state.pads.iter().any(|pad| pad.slot == gone.slot) {
                    state.held.remove(&gone.slot);
                    state.again.take_if(|held| held.0 == gone.slot);
                    let gone = p::ControllerGone {
                        index: Some(gone.slot),
                    };
                    state.notify("SteamInputManager.NotifyControllerDisconnected#1", &gone);
                }
            }
            for pad in state.pads.clone() {
                if !before.contains(&pad) {
                    let controller = pad.controller();
                    state.notify(
                        "SteamInputManager.NotifyControllerListChanged#1",
                        &controller,
                    );
                }
            }
        });
    }

    pub fn hold(&self, slot: u32, buttons: u32, axes: [i16; 6]) {
        self.change(|state| {
            let changes = state.held.entry(slot).or_default().change(buttons, &axes);
            for (button, is_pressed) in changes {
                if phone::is_direction(button) {
                    let due = Instant::now() + HELD_LONG;
                    if is_pressed {
                        state.again = Some((slot, button, due));
                    } else if state
                        .again
                        .is_some_and(|held| (held.0, held.1) == (slot, button))
                    {
                        state.again = None;
                    }
                }
                if button == phone::GUIDE {
                    if is_pressed {
                        let key = json!([{ "eKey": 0, "nControllerIndex": slot, "nAppID": 0 }]);
                        state.emit("System.UI.RegisterForSystemKeyEvents", &key);
                    }
                    continue;
                }
                state.press(slot, button, is_pressed);
            }
        });
    }

    pub fn set_games(&self, games: Vec<Game>, speed: u64) {
        self.change(|state| {
            let games: BTreeMap<u32, Game> =
                games.into_iter().map(|game| (game.id, game)).collect();
            let changed: Vec<u32> = (games.iter())
                .filter(|(id, game)| state.games.get(id) != Some(game))
                .map(|(id, _)| *id)
                .collect();
            let gone: Vec<u32> = (state.games.keys())
                .filter(|id| !games.contains_key(id))
                .copied()
                .collect();
            state.games = games;
            state.show_games(&changed, gone, speed);
        });
    }

    pub fn advance(&self, steps: &[Progress], speed: u64) {
        self.change(|state| {
            let mut changed = Vec::new();
            for step in steps {
                let Some(game) = state.games.get_mut(&step.id) else {
                    continue;
                };
                if (game.state, game.progress) != (step.state, step.progress) {
                    (game.state, game.progress) = (step.state, step.progress);
                    changed.push(step.id);
                }
            }
            if state.has_games {
                state.show_games(&changed, Vec::new(), speed);
            }
        });
    }

    pub fn follow(&self, address: &str) {
        self.change(|state| state.follow(address));
    }

    pub fn set_player(&self, player: Option<Player>) {
        self.change(|state| {
            if state.player == player {
                return;
            }
            state.player = player;
            for listener in [
                "User.RegisterForCurrentUserChanges",
                "SharedConnection.RegisterOnLogonInfoChanged",
                "User.RegisterForLoginStateChange",
            ] {
                state.tell(listener, None);
            }
        });
    }

    pub fn lose_steam(&self) {
        self.leave_steam(true);
    }

    pub fn rest(&self) {
        self.leave_steam(false);
    }

    fn leave_steam(&self, is_offline: bool) {
        let player = self.state().player.clone();
        self.set_player(player.map(|player| Player {
            is_online: false,
            is_offline,
            ..player
        }));
    }

    pub fn add_played(&self, played: BTreeMap<u32, Played>) {
        self.change(|state| {
            let changed: Vec<u32> = (played.iter())
                .filter(|(id, played)| state.played.get(id) != Some(played))
                .map(|(id, _)| *id)
                .filter(|id| state.games.contains_key(id))
                .collect();
            state.played.extend(played);
            if state.has_games && !changed.is_empty() {
                let overviews = state.overviews(&changed, Vec::new());
                state.emit("Apps.RegisterForAppOverviewChanges", &json!([overviews]));
            }
        });
    }

    pub fn steam_says(&self, letter: Letter, ticket: Option<u64>) {
        self.change(|state| match ticket {
            Some(id) => {
                let content = bytes(&letter.write());
                let is_text = state.in_text.remove(&id);
                let content = if is_text {
                    content["$b"].clone()
                } else {
                    content
                };
                state.answer(id, Answer::Is(content));
            }
            None => {
                if state.wants(&letter) {
                    let message = json!([bytes(&letter.write())]);
                    state.emit("SharedConnection.RegisterOnBinaryMessageReceived", &message);
                }
                if REMEMBERED.contains(&letter.kind) {
                    state.remembered.insert(letter.kind, letter);
                }
            }
        });
    }

    pub fn steam_is_silent(&self, ticket: u64) {
        self.change(|state| state.answer(ticket, Answer::Refused("no connection to Steam")));
    }

    pub fn view_says(&self, id: u32, name: &str, values: Value) {
        let event = json!({ "w": id, "d": { "name": name, "values": values } });
        self.change(|state| state.out.page.push(event));
    }

    pub fn wish(&self, wish: Wish) {
        self.change(|state| state.out.wishes.push(wish));
    }
}

impl State {
    fn receive(&mut self, request: Request) {
        if let Some(socket) = request.socket {
            self.sockets.insert(socket);
            let content = request.content.map(Value::String);
            let letter = content.and_then(|text| Letter::read(&read_bytes(&text)?));
            if let Some(letter) = letter {
                self.serve(socket, &letter);
            }
            return;
        }
        let Request {
            id, path, values, ..
        } = request;
        if path == "unregister" {
            let gone: HashSet<u64> = values.iter().filter_map(Value::as_u64).collect();
            for listeners in self.listeners.values_mut() {
                listeners.retain(|listener| !gone.contains(&listener.function));
            }
            return;
        }
        if path == "opened" {
            self.listeners.clear();
            self.sockets.clear();
            self.kinds.clear();
            self.out.page.clear();
            (self.is_drawn, self.is_ready) = (false, false);
            return;
        }
        let name = path.rsplit('.').next().unwrap_or_default();
        if name.starts_with("Register") {
            self.listen(path, &values);
            return;
        }
        let answer = self.call(&path, &values, id);
        if id != 0 {
            self.answer(id, answer);
        }
    }

    fn press(&mut self, slot: u32, button: u32, is_pressed: bool) {
        let press = json!([slot, button, is_pressed, 0, 0]);
        self.emit("Input.RegisterForControllerInputMessages", &press);
    }

    fn press_again(&mut self, now: Instant) {
        if let Some((slot, button, _)) = self.again.filter(|(_, _, due)| *due <= now) {
            self.press(slot, button, false);
            self.press(slot, button, true);
            self.again = Some((slot, button, now + HELD_AGAIN));
        }
    }

    fn show_games(&mut self, changed: &[u32], gone: Vec<u32>, speed: u64) {
        let is_first = !std::mem::replace(&mut self.has_games, true);
        let is_quicker = std::mem::replace(&mut self.speed, speed) != speed;
        if is_first {
            self.tell("Apps.RegisterForAppOverviewChanges", None);
        } else if !changed.is_empty() || !gone.is_empty() {
            let overviews = self.overviews(changed, gone);
            self.emit("Apps.RegisterForAppOverviewChanges", &json!([overviews]));
        }
        for id in changed {
            self.tell("Apps.RegisterForAppDetails", Some(*id));
        }
        if !changed.is_empty() || is_quicker {
            self.tell("Downloads.RegisterForDownloadOverview", None);
            self.tell("Downloads.RegisterForDownloadItems", None);
        }
    }

    fn follow(&mut self, address: &str) {
        let Some(rest) = address.strip_prefix("steam://") else {
            return;
        };
        let mut words = rest.split(['/', '?']);
        let what = words.next().unwrap_or_default();
        let game = words.next().and_then(|id| id.parse().ok());
        let wish = game.and_then(|app: u32| match what {
            "run" | "rungameid" | "launch" => Some(Wish::Play { app }),
            "install" => Some(Wish::Install { app }),
            _ => None,
        });
        if let Some(wish) = wish {
            self.out.wishes.push(wish);
            return;
        }
        if let ("uninstall", Some(app)) = (what, game) {
            self.emit(REMOVAL, &json!([[app], false]));
            return;
        }
        let is_for = |name: &str| {
            (rest.strip_prefix(name))
                .is_some_and(|end| end.is_empty() || end.starts_with(['/', '?']))
        };
        let listeners = self.listeners.get("URL.RegisterForRunSteamURL");
        let best = (listeners.into_iter().flatten())
            .filter_map(|listener| Some((listener.about.as_ref()?.as_str()?, listener.function)))
            .filter(|(name, _)| is_for(name))
            .max_by_key(|(name, _)| name.len());
        if let Some((_, function)) = best {
            let message = json!({ "f": function, "a": [0, address] });
            self.out.page.push(message);
        }
    }

    fn first_choice(&self, name: &str) -> Option<String> {
        if name == BATTERY_LEVEL {
            return Some(LEVEL_SHOWN.into());
        }
        let own = KEYBOARDS
            .iter()
            .find(|(language, _)| *language == self.machine.language);
        let (_, own) = own.filter(|_| name == KEYBOARD)?;
        Some(json!({ "currentLayout": own, "selectedLayouts": [own, 0] }).to_string())
    }

    fn answer(&mut self, id: u64, answer: Answer) {
        let message = match answer {
            Answer::Nothing => json!({ "r": id }),
            Answer::Is(value) => json!({ "r": id, "v": value }),
            Answer::Refused(why) => json!({ "r": id, "e": why }),
            Answer::Later => return,
        };
        self.out.page.push(message);
    }

    fn emit(&mut self, path: &str, values: &Value) {
        for listener in self.listeners.get(path).into_iter().flatten() {
            let message = json!({ "f": listener.function, "a": values });
            self.out.page.push(message);
        }
    }

    fn tell(&mut self, path: &str, about: Option<u32>) {
        let about = about.map(Value::from);
        let listeners: Vec<(u64, Option<Value>)> = (self.listeners.get(path).into_iter().flatten())
            .filter(|listener| about.is_none() || listener.about == about)
            .map(|listener| (listener.function, listener.about.clone()))
            .collect();
        for (function, about) in listeners {
            if let Some(values) = self.now(path, about.as_ref()) {
                self.out.page.push(json!({ "f": function, "a": values }));
            }
        }
    }

    fn listen(&mut self, path: String, values: &[Value]) {
        let function = |value: &Value| value.get("$f").and_then(Value::as_u64);
        let Some(at) = values.iter().position(|value| function(value).is_some()) else {
            return;
        };
        let listener = Listener {
            function: function(&values[at]).unwrap_or_default(),
            about: values[..at].last().cloned(),
        };
        let id = listener.function;
        let now = self.now(&path, listener.about.as_ref());
        self.listeners
            .entry(path.clone())
            .or_default()
            .push(listener);
        if let Some(values) = now {
            self.out.page.push(json!({ "f": id, "a": values }));
        }
        if path == "SharedConnection.RegisterOnBinaryMessageReceived" {
            let wanted = (self.remembered.values()).filter(|letter| self.wants(letter));
            let messages: Vec<Value> = wanted
                .map(|letter| json!({ "f": id, "a": [bytes(&letter.write())] }))
                .collect();
            self.out.page.extend(messages);
        }
    }

    fn wants(&self, letter: &Letter) -> bool {
        self.kinds.contains(&letter.kind) || letter.kind == SERVICE_CALL
    }

    fn now(&self, path: &str, about: Option<&Value>) -> Option<Value> {
        let game = || self.games.get(&app(about)?);
        Some(match path {
            "System.RegisterForBatteryStateChanges" => json!([self.battery.state()]),
            "System.Network.RegisterForDeviceChanges" => {
                json!([bytes(&self.network.devices().encode_to_vec())])
            }
            "System.Network.RegisterForConnectivityTestChanges" => json!([self.network.test()]),
            "Settings.RegisterForSettingsArrayChanges" => {
                json!([bytes(&self.settings.message())])
            }
            "Settings.RegisterForSettingsChanges" => json!([{
                "bCompatEnabled": false,
                "bEnableSoftProcessKill": false,
                "bIsSteamSideload": false,
                "bIsValveEmail": false,
                "nSelectedBetaID": 0,
                "vecAvailableClientBetas": [],
                "vecNightModeScheduledHours": [],
                "vecValidAutoUpdateRestrictHours": [],
                "vecValidDownloadRegions": [{ "nRegionID": 0, "strRegionName": "Auto" }],
            }]),
            "Settings.RegisterForTimeZoneChange" => json!([self.machine.time_zone]),
            "UI.RegisterForUIModeChanged" => json!([MODE]),
            "UI.RegisterDesiredSteamUIWindowsChanged" | "UI.RegisterForStartupFinished" => {
                json!([])
            }
            "Parental.RegisterForParentalSettingsChanges" => json!([{
                "ever_enabled": false,
                "locked": false,
                "strPlaintextPassword": "",
                "settings": bytes(&[]),
            }]),
            "User.RegisterForLoginStateChange" => self.sign_in(),
            "User.RegisterForCurrentUserChanges" => json!([self.user()?]),
            "SharedConnection.RegisterOnLogonInfoChanged" => json!([self.logon()]),
            "Apps.RegisterForAppOverviewChanges" if self.has_games => {
                let all: Vec<u32> = self.games.keys().copied().collect();
                json!([self.overviews(&all, Vec::new())])
            }
            "Apps.RegisterForAppDetails" => {
                let game = game()?;
                json!([game.details(self.played(game.id), &self.machine.language)])
            }
            "Downloads.RegisterForDownloadOverview" => json!([self.download()]),
            "Downloads.RegisterForDownloadItems" => json!([true, [{
                "remote_client_id": "0",
                "item_data": self.downloads(),
            }]]),
            "InstallFolder.RegisterForInstallFolderChanges" => json!([0]),
            "Updates.RegisterForUpdateStateChanges" => {
                const UP_TO_DATE: u64 = 2;
                json!([bytes(&wire::field(1, UP_TO_DATE))])
            }
            _ => return None,
        })
    }

    fn played(&self, id: u32) -> Played {
        self.played.get(&id).copied().unwrap_or_default()
    }

    fn account_id(&self) -> u32 {
        self.player
            .as_ref()
            .map_or(0, |player| player.steam_id as u32)
    }

    fn overviews(&self, ids: &[u32], gone: Vec<u32>) -> Value {
        let owner = self.account_id();
        let games = ids.iter().filter_map(|id| self.games.get(id));
        let message = p::Overviews {
            games: games
                .map(|game| game.overview(self.played(game.id), owner))
                .collect(),
            is_everything: Some(gone.is_empty() && ids.len() == self.games.len()),
            gone,
            is_over: Some(true),
        };
        bytes(&message.encode_to_vec())
    }

    fn sign_in(&self) -> Value {
        const WAITS: u8 = 2;
        const SIGNED_IN: u8 = 5;
        match &self.player {
            Some(player) => json!([player.account, SIGNED_IN, OK, 0, 100, "", true]),
            None => json!(["", WAITS, OK, 0, 0, "", false]),
        }
    }

    fn user(&self) -> Option<Value> {
        let player = self.player.as_ref()?;
        Some(json!({
            "strAccountName": player.account,
            "strSteamID": player.steam_id.to_string(),
            "strAccountBalance": "",
            "strAccountBalancePending": "",
            "strClientInstanceID": "1",
            "strFamilyGroupID": "0",
            "strFamilyGroupName": "",
            "eFamilyGroupRole": 0,
            "rgFamilyGroupMembers": [],
            "bIsLimited": false,
            "bIsOfflineMode": player.is_offline,
            "bAppInfoPending": false,
            "bHWSurveyPending": false,
            "bPromptToChangePassword": false,
            "bSupportAckOnlyMessages": false,
            "bSupportAlertActive": false,
            "bSupportPopupMessage": false,
        }))
    }

    fn logon(&self) -> Value {
        let player = self.player.clone().unwrap_or_default();
        let is_known = player.steam_id != 0;
        json!({
            "bLoggedOn": is_known && player.is_online,
            "hasLoggedOn": is_known,
            "eUniverse": 1,
            "strSteamid": if is_known { player.steam_id.to_string() } else { String::new() },
            "strAccountName": player.account,
            "strPersonaName": "",
            "strUserCountry": player.country,
            "strCommunityImagesURL": "https://community.steamstatic.com/public/",
        })
    }

    fn download(&self) -> Value {
        let current = self
            .games
            .values()
            .find(|game| matches!(game.state, Stage::Downloading | Stage::Checking));
        let paused = current.is_none() && self.games.values().any(|game| game.state.is_coming());
        let (id, done, total) = current.map_or((0, 0, 0), |game| {
            let done = game.bytes / 100 * u64::from(game.progress.min(100));
            (game.id, done, game.bytes)
        });
        let left = total
            .saturating_sub(done)
            .checked_div(self.speed)
            .unwrap_or(0);
        let state = match current.map(|game| game.state) {
            Some(Stage::Checking) => "Verifying",
            Some(_) => "Downloading",
            None => "None",
        };
        let step = json!({
            "bytes_in_progress": done,
            "bytes_total": total,
            "estimated_time_remaining_sec": left,
            "completed_updates": 0,
        });
        let kinds = parts(&step, id != 0);
        json!({
            "remote_client_id": "0",
            "paused": paused,
            "throttling_suspended": false,
            "download_throttle_rate": 0,
            "restrict_auto_updates": false,
            "restrict_auto_updates_start": 0,
            "restrict_auto_updates_end": 0,
            "lan_peer_hostname": "",
            "update_appid": id,
            "update_state": state,
            "update_state_flags": 0,
            "update_is_install": true,
            "update_is_workshop": false,
            "update_is_shader": false,
            "update_is_upload": false,
            "update_is_prefetch_estimate": false,
            "update_start_time": 0,
            "update_seconds_remaining": left,
            "update_bytes_downloaded": done,
            "update_bytes_to_download": total,
            "update_bytes_processed": done,
            "update_bytes_to_process": total,
            "update_bytes_staged": done,
            "update_bytes_to_stage": total,
            "update_network_bytes_per_second": self.speed,
            "update_disc_bytes_per_second": self.speed,
            "update_peak_network_bytes_per_second": self.speed,
            "overall_percent_complete": current.map_or(0, |game| game.progress),
            "progress": vec![&step; 7],
            "update_type_info": kinds,
            "history": [],
        })
    }

    fn downloads(&self) -> Value {
        let coming = self.games.values().filter(|game| game.state.is_coming());
        let described = coming.enumerate().map(|(at, game)| {
            let is_active = matches!(game.state, Stage::Downloading | Stage::Checking);
            let done = game.bytes / 100 * u64::from(game.progress.min(100));
            let step = json!({ "bytes_in_progress": done, "bytes_total": game.bytes });
            let kinds = parts(&step, true);
            json!({
                "remote_client_id": "0",
                "appid": game.id,
                "active": is_active,
                "completed": false,
                "completed_time": 0,
                "paused": game.state == Stage::Paused,
                "queue_index": at,
                "buildid": 0,
                "target_buildid": 1,
                "auto_update_time": 0,
                "deferred_time": 0,
                "started": true,
                "launch_on_completion": false,
                "downloaded_bytes": done,
                "total_bytes": game.bytes,
                "update_result": 0,
                "update_error": "",
                "update_type_info": kinds,
            })
        });
        described.collect()
    }

    fn about_a_game(path: &str, app: u32) -> Option<Wish> {
        Some(match path {
            "Apps.RunGame" => Wish::Play { app },
            "Apps.TerminateApp" => Wish::Stop { app },
            "Installs.OpenInstallWizard"
            | "Downloads.ResumeAppUpdate"
            | "Downloads.QueueAppUpdate" => Wish::Install { app },
            "Downloads.PauseAppUpdate" | "Downloads.RemoveFromDownloadList" => Wish::Pause { app },
            _ => return None,
        })
    }

    fn call(&mut self, path: &str, values: &[Value], id: u64) -> Answer {
        let first = values.first();
        if let Some(wish) = app(first).and_then(|app| Self::about_a_game(path, app)) {
            self.out.wishes.push(wish);
            return Answer::Nothing;
        }
        if let Some(what) = path.strip_prefix("BrowserView.") {
            let own = whole(first).and_then(|id| u32::try_from(id).ok());
            self.out.wishes.push(Wish::View {
                id: own.unwrap_or(0),
                what: what.into(),
                values: values.iter().skip(1).cloned().collect(),
            });
            return Answer::Nothing;
        }
        let is = |value: Value| Answer::Is(value);
        match path {
            "SharedConnection.AllocateSharedConnection" => is(CONNECTION.into()),
            "SharedConnection.SubscribeToEMsg" => {
                let kind = whole(values.get(1)).and_then(|kind| u32::try_from(kind).ok());
                let is_new = kind.is_some_and(|kind| self.kinds.insert(kind));
                let known = kind
                    .and_then(|kind| self.remembered.get(&kind))
                    .filter(|_| is_new);
                if let Some(message) = known.map(|letter| json!([bytes(&letter.write())])) {
                    self.emit("SharedConnection.RegisterOnBinaryMessageReceived", &message);
                }
                Answer::Nothing
            }
            "SharedConnection.SubscribeToClientServiceMethod" | "SharedConnection.Close" => {
                Answer::Nothing
            }
            "SharedConnection.SendMsg" => self.post(values.get(1), None),
            "SharedConnection.SendMsgAndAwaitBinaryResponse" => self.post(values.get(1), Some(id)),
            "SharedConnection.SendMsgAndAwaitResponse" => {
                self.in_text.insert(id);
                self.post(values.get(1), Some(id))
            }
            "WebUITransport.GetTransportInfo" => is(json!({
                "nMaximumMsgSizeBytes": 64 << 20,
                "portSteamUI": 1,
                "authKeySteamUI": "",
                "portClientdll": 2,
                "authKeyClientdll": "",
            })),
            "UI.GetUIMode" => is(MODE.into()),
            "UI.GetDesiredSteamUIWindows" => is(json!([{
                "windowType": 0,
                "instanceID": 1,
                "unAppID": 0,
                "posX": 0,
                "posY": 0,
                "strUserAgentIdentifier": "Valve Steam Gamepad",
            }])),
            "UI.NotifyAppInitialized" | "UI.NotifyStartupPainted" => {
                if path == "UI.NotifyStartupPainted" {
                    self.is_drawn = true;
                } else {
                    self.is_ready = true;
                }
                if self.is_drawn && (self.is_ready || self.player.is_none()) {
                    self.out.wishes.push(Wish::Shown);
                }
                Answer::Nothing
            }
            "UI.ExitBigPictureMode" | "Window.Minimize" | "UI.SetUIMode" => {
                if self.out.wishes.last() != Some(&Wish::Leave) {
                    self.out.wishes.push(Wish::Leave);
                }
                Answer::Nothing
            }
            "User.StartShutdown" => {
                self.out.wishes.push(Wish::Close);
                Answer::Nothing
            }
            "User.StartRestart" => {
                self.out.wishes.push(Wish::Reload);
                Answer::Nothing
            }
            "System.GetOSType" => is(json!(20)),
            "System.GetSystemInfo" => is(self.system()),
            "System.IsDeckFactoryImage" | "System.IsSteamInTournamentMode" => is(false.into()),
            "System.DisplayManager.GetState" => is(self.display()),
            "System.Audio.GetDevices" => is(json!({
                "activeOutputDeviceId": 0,
                "activeInputDeviceId": 0,
                "overrideOutputDeviceId": 0,
                "overrideInputDeviceId": 0,
                "vecDevices": [],
            })),
            "System.Audio.GetApps" => is(json!({ "rgApps": [], "apps": [] })),
            "System.Network.GetProxyInfo" => is(json!({
                "proxy_mode": 1, "address": "", "port": 0, "exclude_local": false,
            })),
            "System.OpenInSystemBrowser" => {
                let address = text(first);
                if address.starts_with("https://") {
                    let address = address.to_owned();
                    self.out.wishes.push(Wish::Browse { address });
                }
                Answer::Nothing
            }
            "URL.ExecuteSteamURL" => {
                self.follow(text(first));
                Answer::Nothing
            }
            "Settings.SetSetting" => {
                let change = first.and_then(read_bytes);
                let is_kept =
                    change.is_some_and(|change| self.settings.change(&change).unwrap_or(false));
                if is_kept {
                    self.tell("Settings.RegisterForSettingsArrayChanges", None);
                }
                Answer::Nothing
            }
            "Settings.GetCurrentLanguage" => is(self.machine.language.as_str().into()),
            "Settings.GetAvailableLanguages" => is(json!([
                { "language": 0, "strShortName": self.machine.language },
            ])),
            "Settings.GetTimeZone" => is(self.machine.time_zone.as_str().into()),
            "Settings.GetAvailableTimeZones" => is(json!([{
                "timezoneID": self.machine.time_zone,
                "timezoneLocalizationToken": "",
                "regionsLocalizationToken": "",
                "utcOffset": 0,
            }])),
            "Settings.GetWindowed" => is(false.into()),
            "MachineStorage.GetString"
            | "RoamingStorage.GetString"
            | "Storage.GetString"
            | "MachineStorage.GetJSON"
            | "RoamingStorage.GetJSON"
            | "Storage.GetJSON" => {
                let name = text(first);
                let kept = self.settings.text(name).map(str::to_owned);
                match kept.or_else(|| self.first_choice(name)) {
                    Some(kept) => is(kept.into()),
                    None if path.ends_with("JSON") => Answer::Refused("not found"),
                    None => Answer::Nothing,
                }
            }
            "MachineStorage.SetString"
            | "MachineStorage.SetObject"
            | "RoamingStorage.SetString"
            | "RoamingStorage.SetObject"
            | "Storage.SetString"
            | "Storage.SetObject" => {
                let value = values.get(1).map(|value| match value {
                    Value::String(text) => text.clone(),
                    value => value.to_string(),
                });
                let _ = self.settings.set_text(text(first), value.as_deref());
                Answer::Nothing
            }
            "MachineStorage.DeleteKey" | "RoamingStorage.DeleteKey" | "Storage.DeleteKey" => {
                let _ = self.settings.set_text(text(first), None);
                Answer::Nothing
            }
            "CloudStorage.WriteKey" => {
                let name = format!("{CLOUD}{}", text(first));
                let _ = self
                    .settings
                    .set_text(&name, values.get(1).and_then(Value::as_str));
                Answer::Nothing
            }
            "Installs.OpenUninstallWizard" => {
                let games = first.cloned().unwrap_or_else(|| json!([]));
                if values.get(2) == Some(&Value::Bool(true)) {
                    let games = games.as_array().cloned().unwrap_or_else(|| vec![games]);
                    let games = games.iter().filter_map(|game| app(Some(game)));
                    let wishes = games.map(|app| Wish::Remove { app });
                    self.out.wishes.extend(wishes);
                } else {
                    let question = json!([games, false]);
                    self.emit(REMOVAL, &question);
                }
                Answer::Nothing
            }
            "Input.GetConfigForAppAndController" => is(json!({ "URL": "", "strTitle": "" })),
            "Input.PreviewConfigForAppAndController" => Answer::Refused("no Steam Input"),
            "Auth.IsSecureComputer" | "WebChat.GetSignIntoFriendsOnStart" => is(true.into()),
            "Auth.GetLocalHostname" => is(self.machine.name.as_str().into()),
            "User.GetLoginUsers" => is(self.users()),
            "User.SignOutAndRestart" | "User.ChangeUser" | "User.RemoveUser" => {
                self.out.wishes.push(Wish::SignOut);
                Answer::Nothing
            }
            "InstallFolder.GetInstallFolders" => is(self.folders()),
            "Customization.IsStartupMovieOverridePresent" => is(false.into()),
            "Updates.GetCurrentOSBranch" => is(json!({ "eBranch": 0, "sRawName": "" })),
            "URL.GetSteamURLList" => is(addresses::list(first)),
            "Apps.SaveAchievementProgressCache" => {
                self.files
                    .insert(ACHIEVEMENTS.into(), text(first).to_owned());
                Answer::Nothing
            }
            "Apps.GetPlaytime" => {
                let played = self.played(app(first).unwrap_or(0));
                is(json!({
                    "nPlaytimeForever": played.minutes,
                    "nPlaytimeLastTwoWeeks": played.minutes_lately,
                    "rtLastTimePlayed": played.last,
                }))
            }
            "Apps.GetDurationControlInfo" => is(json!({ "bApplicable": false })),
            "Friends.GetCoplayData" => is(json!({ "currentUsers": [], "recentUsers": [] })),
            "Apps.GetMyAchievementsForApp" => is(json!({ "result": FAILED, "message": "" })),
            "GameNotes.GetNotes" => is(json!({ "result": NOT_FOUND, "notes": "" })),
            "GameNotes.GetQuota" => is(json!({
                "result": OK, "bytes": 0, "bytesAvailable": 0, "files": 0, "filesAvailable": 0,
            })),
            "Input.GetXboxDriverInstallState" => is(json!({ "strState": "" })),
            "Screenshots.GetAllAppsLocalScreenshotsCount"
            | "Screenshots.GetTotalDiskSpaceUsage" => is(json!(0)),
            "Settings.GetAppUsesP2PVoice" | "RemotePlay.HasRemoteDevicePIN" => is(false.into()),
            "Settings.GetMonitorInfo" => is(bytes(&[])),
            "Settings.GetRegisteredSteamDeck" => is(json!({
                "bRegistered": false, "bIsActivationDateValid": false, "strSteamID": "", "strSerialNumber": "",
            })),
            "RemotePlay.GetClientID" => is("0".into()),
            "UI.GetOSEndOfLifeInfo" => is(json!({
                "daysUntilOSEndOfLife": -1, "bOSIsUnsupported": false, "strFAQLink": "",
            })),
            "WebChat.GetPushToTalkEnabled" => is(json!({
                "bEnabled": false, "bPushToMute": false, "vkHotKey": 0,
            })),
            "WebChat.GetLocalAvatarBase64" => is(Value::Null),
            _ if EMPTY.contains(&path) => is(json!([])),
            "Apps.GetPrePurchasedApps" => is(json!({ "lastChangeNumber": 0, "apps": [] })),
            "Input.TriggerHapticPulse" | "Input.TriggerSimpleHapticEvent" => {
                self.tremble(app(first).unwrap_or(0));
                Answer::Nothing
            }
            "Browser.GetBrowserID" => is(json!(1)),
            _ => {
                if self.unknown.len() < MOST_WAITING
                    && !self.unknown.iter().any(|name| name == path)
                {
                    self.unknown.push_back(path.to_owned());
                }
                Answer::Nothing
            }
        }
    }

    fn tremble(&mut self, slot: u32) {
        self.out.wishes.push(Wish::Rumble {
            slot,
            low: 0,
            high: 24_000,
            milliseconds: 40,
        });
    }

    fn post(&mut self, message: Option<&Value>, ticket: Option<u64>) -> Answer {
        let letter = message.and_then(|message| Letter::read(&read_bytes(message)?));
        let Some(letter) = letter else {
            return Answer::Refused("unreadable message");
        };
        if !self.player.as_ref().is_some_and(|player| player.is_online) {
            let silence = Letter {
                kind: SERVICE_ANSWER,
                header: p::Header {
                    result: Some(NO_CONNECTION),
                    ..Default::default()
                },
                body: Vec::new(),
            };
            return Answer::Is(bytes(&silence.write()));
        }
        self.letters.push(Outgoing { letter, ticket });
        match ticket {
            Some(_) => Answer::Later,
            None => Answer::Nothing,
        }
    }

    fn notify(&mut self, method: &str, body: &impl Message) {
        let letter = Letter {
            kind: SERVICE_CALL,
            header: p::Header {
                method: Some(method.into()),
                ..Default::default()
            },
            body: body.encode_to_vec(),
        };
        let content = bytes(&letter.write());
        for socket in &self.sockets {
            self.out
                .page
                .push(json!({ "s": socket, "b": content["$b"] }));
        }
    }

    fn serve(&mut self, socket: u64, question: &Letter) {
        let Some(job) = question.header.job else {
            return;
        };
        let method = question.header.method.as_deref().unwrap_or_default();
        let body = match method {
            "TransportAuth.Authenticate#1" => Some(Vec::new()),
            "SteamInputManager.GetControllerList#1" => Some(
                p::Controllers {
                    controllers: self.pads.iter().map(Pad::controller).collect(),
                }
                .encode_to_vec(),
            ),
            "SteamInputManager.GetControllerName#1" => {
                let asked = p::Named::decode(&*question.body).unwrap_or_default().text;
                let pad = self
                    .pads
                    .iter()
                    .find(|pad| pad.controller().serial == asked);
                let name = pad.map(|pad| pad.name.clone());
                Some(p::Named { text: name }.encode_to_vec())
            }
            _ => None,
        };
        if body.is_none() && self.unknown.len() < MOST_WAITING {
            self.unknown.push_back(format!("service {method}"));
        }
        let letter = Letter {
            kind: SERVICE_ANSWER,
            header: p::Header {
                answered_job: Some(job),
                result: Some(if body.is_some() { OK } else { FAILED }),
                ..Default::default()
            },
            body: body.unwrap_or_default(),
        };
        let content = bytes(&letter.write());
        self.out
            .page
            .push(json!({ "s": socket, "b": content["$b"] }));
    }

    fn system(&self) -> Value {
        let machine = &self.machine;
        json!({
            "sOSName": machine.system,
            "sKernelVersion": "",
            "sBIOSVersion": "",
            "sHostname": machine.name,
            "sSteamVersion": crate::STEAM_VERSION.to_string(),
            "sSteamAPI": format!("Direct'EC {}", machine.version),
            "sSteamBuildDate": crate::STEAM_DATE,
            "nSteamVersion": crate::STEAM_VERSION,
            "sOSCodename": "",
            "sOSVersionId": "",
            "sOSVariantId": "",
            "sOSBuildId": "",
            "sCPUVendor": "ARM64",
            "sCPUName": machine.processor,
            "nCPUHz": u64::from(machine.megahertz) * 1_000_000,
            "nCPUPhysicalCores": machine.cores,
            "nCPULogicalCores": machine.cores,
            "nCPUAvailableLogicalCores": machine.cores,
            "nSystemRAMSizeMB": machine.memory,
            "sVideoCardName": machine.graphics,
            "sVideoDriverInfo": machine.graphics_driver,
            "sVideoDriverVersion": machine.graphics_driver,
            "sVulkanDriverInfo": machine.vulkan,
            "nVideoRAMSizeMB": machine.graphics_memory,
            "bIsUnsupportedPrototypeHardware": false,
            "eGamingDeviceType": 0,
        })
    }

    fn display(&self) -> Value {
        let state = p::Displays {
            displays: vec![p::Display {
                id: Some(1),
                name: Some(self.machine.name.clone()),
                is_primary: Some(true),
                is_enabled: Some(true),
                is_internal: Some(true),
            }],
        };
        bytes(&state.encode_to_vec())
    }

    fn users(&self) -> Value {
        let users = self.player.iter().map(|player| {
            json!({
                "accountName": player.account,
                "personaName": player.account,
                "avatarUrl": "",
                "rememberPassword": true,
                "allowAutoLogin": true,
            })
        });
        users.collect()
    }

    fn folders(&self) -> Value {
        let installed = self.games.values().filter(|game| game.state.is_installed());
        let games: Vec<Value> = installed
            .clone()
            .map(|game| {
                json!({
                    "nAppID": game.id,
                    "strAppName": game.name,
                    "strSortAs": game.name,
                    "nUsedSize": game.bytes,
                    "strUsedSize": "",
                    "nDLCSize": 0,
                    "nWorkshopSize": 0,
                    "nStagedSize": 0,
                    "rtLastPlayed": self.played(game.id).last,
                })
            })
            .collect();
        json!([{
            "nFolderIndex": 0,
            "strFolderPath": "DirectEC",
            "strUserLabel": self.machine.name,
            "strDriveName": "",
            "nCapacity": self.storage.all,
            "nFreeSpace": self.storage.free,
            "nUsedSize": installed.map(|game| game.bytes).sum::<u64>(),
            "bIsDefaultFolder": true,
            "bIsMounted": true,
            "bIsFixed": true,
            "vecApps": games,
        }])
    }
}

const MODE: u32 = 4;

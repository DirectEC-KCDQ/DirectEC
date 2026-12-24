// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod client;
mod system;

use alloc::ffi::CString;
use alloc::format;
use client::{Client, Start};
use directec_steam_agent::end::End;
use directec_steam_agent::request::{argument, Request};
use directec_steam_agent::saves::{may_be_sent, Calm, Keep, ANSWER, QUESTION, STOP};
use system::{Place, Value};

const FOLDER: &str = r"C:\Program Files (x86)\Steam";
const PLAYER: &str = r"Software\Valve\Steam";
const ACTIVE: &str = r"Software\Valve\Steam\ActiveProcess";
const COMPUTER: &str = r"Software\Valve\Steam";
const PUBLIC: u32 = 1;

const TICK: u32 = 50;
const CALM_TICK: u32 = 250;
const SIGN_IN: u64 = 90_000;
const LICENCES: u64 = 30_000;
const DETAILS: u64 = 20_000;
const START: u64 = 180_000;
const APPEAR: u64 = 60_000;
const GONE: u64 = 4_000;
const SAVES: u64 = 60_000;
const LAST_SAVES: u64 = 35_000;

const SIGNED_IN: i32 = 101;
const NOT_SIGNED_IN: i32 = 102;
const SIGNED_OUT: i32 = 103;
const FOR_NOW: [i32; 2] = [20, 9];
const UNKNOWN_OFFLINE: [i32; 3] = [5, 6, 9];

#[no_mangle]
extern "system" fn begin() -> ! {
    system::exit(run().code() as u32)
}

fn run() -> End {
    let line = system::command_line();
    let path = argument(&line);
    let beside = |name| format!("{path}{name}");
    let (stop, question, answer) = (beside(STOP), beside(QUESTION), beside(ANSWER));
    let Some(mut bytes) = system::take(path) else {
        system::say("no request");
        return End::Broken;
    };
    let request = Request::read(&bytes);
    system::forget(&mut bytes);
    let Some(request) = request else {
        system::say("bad request");
        return End::Broken;
    };

    let client = match Client::open(&format!(r"{FOLDER}\steamclient64.dll")) {
        Ok(client) => client,
        Err(error) => {
            system::say(&format!("client {error}"));
            return End::Client;
        }
    };
    present(request.id as u32, system::process());

    let mut host = Host {
        client: &client,
        stop: &stop,
        question: &question,
        answer: &answer,
        app: request.app,
        is_up_to_date: false,
    };
    let end = match host.play(request) {
        Ok(()) => End::Good,
        Err(end) => end,
    };
    client.close();
    present(0, 0);
    system::say("closed");
    end
}

fn present(user: u32, process: u32) {
    let library = format!(r"{FOLDER}\steamclient.dll");
    let library64 = format!(r"{FOLDER}\steamclient64.dll");
    let is_told = system::register(
        Place::PlayerForNow,
        ACTIVE,
        &[
            ("pid", Value::Number(process)),
            ("ActiveUser", Value::Number(user)),
            ("SteamClientDll", Value::Text(&library)),
            ("SteamClientDll64", Value::Text(&library64)),
            ("Universe", Value::Text("Public")),
        ],
    ) && system::register(
        Place::Player,
        PLAYER,
        &[("SteamPID", Value::Number(process))],
    ) && system::register(
        Place::Computer,
        COMPUTER,
        &[
            ("InstallPath", Value::Text(FOLDER)),
            ("SteamPID", Value::Number(process)),
            ("Universe", Value::Number(PUBLIC)),
        ],
    );
    if !is_told {
        system::say("registry not written");
    }
}

struct Host<'a> {
    client: &'a Client,
    stop: &'a str,
    question: &'a str,
    answer: &'a str,
    app: u32,
    is_up_to_date: bool,
}

impl Host<'_> {
    fn play(&mut self, request: Request) -> Result<(), End> {
        self.sign_in(&request)?;
        if !self.wait(LICENCES, |client, app| client.owns(app)) {
            system::say("not in the licences yet");
        }
        self.client.ask_details(self.app);
        if !self.wait(DETAILS, |client, app| client.is_installed(app)) {
            system::say("not seen as installed yet");
        }
        if !request.is_offline {
            self.bring_saves()?;
        }
        let choices = self.client.stay_out(self.app);
        let played = self.start(&request).map(|()| self.follow());
        self.client.give_back(&choices);
        played
    }

    fn bring_saves(&mut self) -> Result<(), End> {
        let client = self.client;
        if !client.uses_cloud(self.app) {
            system::say("saves only here");
            return Ok(());
        }
        let is_asked = client.bring_saves(self.app);
        self.wait_for_saves();
        if let Some(differing) = client.differing_saves(self.app) {
            system::say("saves differ");
            let is_kept = client.keep(self.app, self.ask(&differing.write())?);
            self.wait_for_saves();
            if !is_kept {
                system::say("saves not kept");
            }
        }
        let state = client.saves_state(self.app);
        system::say(&format!("saves {state} asked {is_asked}"));
        self.is_up_to_date = may_be_sent(state);
        self.is_leaving().map_or(Ok(()), Err)
    }

    fn wait_for_saves(&self) {
        let mut calm = Calm::default();
        self.wait(SAVES, |client, app| {
            calm.is_over(
                system::now(),
                client.is_syncing(app),
                client.saves_state(app),
            )
        });
    }

    fn ask(&self, question: &str) -> Result<Keep, End> {
        if !system::write(self.question, question.as_bytes()) {
            return Err(End::Broken);
        }
        loop {
            self.listen();
            if let Some(keep) = system::take(self.answer).and_then(|bytes| Keep::read(&bytes)) {
                return Ok(keep);
            }
            if let Some(end) = self.is_leaving() {
                return Err(end);
            }
            system::sleep(TICK);
        }
    }

    fn is_leaving(&self) -> Option<End> {
        system::exists(self.stop).then_some(End::Start(0))
    }

    fn wait(&self, limit: u64, mut is_done: impl FnMut(&Client, u32) -> bool) -> bool {
        let start = system::now();
        loop {
            self.listen();
            if is_done(self.client, self.app) {
                return true;
            }
            if system::now() - start > limit || system::exists(self.stop) {
                return false;
            }
            system::sleep(TICK);
        }
    }

    fn listen(&self) -> Option<i32> {
        let mut refusal = None;
        for news in self.client.news() {
            match news.kind {
                SIGNED_IN => system::say("connected"),
                SIGNED_OUT => system::say(&format!("disconnected {}", news.number())),
                NOT_SIGNED_IN => {
                    system::say(&format!("not connected {}", news.number()));
                    if news.content.get(4) == Some(&0) {
                        refusal = Some(news.number());
                    }
                }
                _ => {}
            }
        }
        refusal
    }

    fn sign_in(&self, request: &Request) -> Result<(), End> {
        system::say("signing in");
        let text = |text: &str| CString::new(text).map_err(|_| End::Broken);
        let account = text(&request.account)?;
        let result = if request.is_offline {
            self.client.sign_in_offline(&account)
        } else {
            let token = text(&request.token)?;
            let result = self.client.sign_in(request.id, &account, &token);
            system::forget(&mut token.into_bytes());
            result
        };
        if ![1, 22].contains(&result) {
            system::say(&format!("refused {result}"));
            return Err(if request.is_offline {
                End::Offline
            } else {
                End::SignIn(result)
            });
        }
        if request.is_offline {
            system::say("signed in, offline");
            return Ok(());
        }
        let start = system::now();
        loop {
            if let Some(reason) = self.listen() {
                system::say(&format!("refused {reason}"));
                return Err(End::SignIn(reason));
            }
            if self.client.is_connected() && self.client.is_signed_in() {
                system::say("signed in");
                return Ok(());
            }
            if system::now() - start > SIGN_IN || system::exists(self.stop) {
                system::say("refused 0");
                return Err(End::SignIn(0));
            }
            system::sleep(TICK);
        }
    }

    fn start(&self, request: &Request) -> Result<(), End> {
        let arguments = CString::new(&*request.arguments).map_err(|_| End::Broken)?;
        let start = system::now();
        loop {
            system::say("starting");
            let call = self.client.launch(self.app, request.option, &arguments);
            let mut result = Start::Going;
            while matches!(result, Start::Going) {
                self.listen();
                result = self.client.started(call);
                if system::now() - start > START || system::exists(self.stop) {
                    system::say("failed 0");
                    return Err(End::Start(0));
                }
                system::sleep(TICK);
            }
            match result {
                Start::Refused(error)
                    if FOR_NOW.contains(&error)
                        && !(request.is_offline && UNKNOWN_OFFLINE.contains(&error)) =>
                {
                    system::say(&format!("again {error}"));
                    self.client.ask_details(self.app);
                    let soon = system::now() + 2_000;
                    self.wait(3_000, |_, _| system::now() > soon);
                }
                Start::Refused(error) => {
                    system::say(&format!("failed {error}"));
                    return Err(if request.is_offline && UNKNOWN_OFFLINE.contains(&error) {
                        End::Offline
                    } else {
                        End::Start(error)
                    });
                }
                _ => {
                    system::say("started");
                    return Ok(());
                }
            }
        }
    }

    fn follow(&self) {
        if self.wait(APPEAR, |client, app| client.is_running(app)) {
            system::say("running");
        }
        let mut seen = system::now();
        while system::now() - seen < GONE {
            self.listen();
            if system::exists(self.stop) {
                self.client.shut_down(self.app);
                self.wait_without_stop(GONE, |client, app| !client.is_running(app));
                break;
            }
            if self.client.is_running(self.app) {
                seen = system::now();
            }
            system::sleep(CALM_TICK);
        }
        system::say("ended");
        let state = self.client.saves_state(self.app);
        if !self.is_up_to_date || !may_be_sent(state) {
            system::say(&format!("saves {state} not sent"));
            return;
        }
        let is_asked = self.client.send_saves(self.app);
        let is_hurried = system::exists(self.stop);
        let limit = if is_hurried { LAST_SAVES } else { SAVES };
        let mut calm = Calm::default();
        self.wait_without_stop(limit, |client, app| {
            calm.is_over(
                system::now(),
                client.is_syncing(app),
                client.saves_state(app),
            )
        });
        let state = self.client.saves_state(self.app);
        system::say(&format!("saves {state} asked {is_asked}"));
    }

    fn wait_without_stop(&self, limit: u64, mut is_done: impl FnMut(&Client, u32) -> bool) {
        let start = system::now();
        while system::now() - start < limit && !is_done(self.client, self.app) {
            self.listen();
            system::sleep(TICK);
        }
    }
}

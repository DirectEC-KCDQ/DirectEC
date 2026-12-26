// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::launch::{Host, Launch, LaunchError, Phase, STEAM_GAMES, TICK};
use crate::process::Exit;
use directec_runtime::{steam_request, steam_words, Target};
use directec_steam_agent::end::End;
use directec_steam_agent::request::Request;
use directec_steam_agent::saves::{Differing, Keep, ANSWER, QUESTION, STOP};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const PROGRAM: &str = "libdirectec_steam.so";
const CALM_TICK: Duration = Duration::from_millis(300);

#[derive(Clone)]
pub struct Player {
    pub id: u64,
    pub account: String,
    pub token: String,
}

struct Files {
    request: PathBuf,
    stop: PathBuf,
    question: PathBuf,
    answer: PathBuf,
    draft: PathBuf,
}

impl Files {
    fn write(prefix: &Path, request: &[u8]) -> io::Result<Self> {
        let path = steam_request(prefix);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let beside = |name: &str| {
            let mut path = path.clone().into_os_string();
            path.push(name);
            PathBuf::from(path)
        };
        let files = Self {
            stop: beside(STOP),
            question: beside(QUESTION),
            answer: beside(ANSWER),
            draft: beside(".draft"),
            request: path,
        };
        files.clear();
        let mut options = OpenOptions::new();
        let mut file = (options.write(true).create_new(true).mode(0o600)).open(&files.request)?;
        file.write_all(request)?;
        Ok(files)
    }

    fn clear(&self) {
        for path in [
            &self.request,
            &self.stop,
            &self.question,
            &self.answer,
            &self.draft,
        ] {
            let _ = fs::remove_file(path);
        }
    }

    fn question(&self) -> Option<Differing> {
        let differing = Differing::read(&fs::read(&self.question).ok()?)?;
        fs::remove_file(&self.question).ok()?;
        Some(differing)
    }

    fn answer(&self, keep: Keep) -> io::Result<()> {
        fs::write(&self.draft, keep.write())?;
        fs::rename(&self.draft, &self.answer)
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        self.clear();
    }
}

pub(crate) enum Played {
    Done(Option<Exit>, Option<Duration>),
    NotThisWay,
}

impl Launch {
    pub(crate) fn play_without_windows(&self, host: &impl Host) -> Result<Played, LaunchError> {
        let Target::Steam {
            big_picture: false,
            app_id: Some(app),
            safe_mode,
            ..
        } = &self.target
        else {
            return Ok(Played::NotThisWay);
        };
        let Some(player) = &self.player else {
            return Ok(Played::NotThisWay);
        };
        let files = match self.prepare(*app, player, safe_mode.as_deref()) {
            Ok(files) => files,
            Err(error) => {
                host.note(&format!("Steam needs its windows: {error}"));
                return Ok(Played::NotThisWay);
            }
        };
        let connecting = if self.settings.steam_offline {
            Phase::Offline
        } else {
            Phase::Connecting
        };
        host.enter(connecting);
        let program = (host.start(&self.plan(&Target::SteamAgent))).map_err(LaunchError::Start)?;
        let mut has_played = false;
        let mut began = Instant::now();
        let mut lived = None;
        let mut is_saving = false;
        let mut is_choosing = false;
        let mut asked = None::<Instant>;
        let exit = loop {
            let tick = if has_played { CALM_TICK } else { TICK };
            if let Some(exit) = program.wait(tick) {
                break Some(exit);
            }
            if host.is_cancelled() {
                let start = *asked.get_or_insert_with(|| {
                    if let Err(error) = fs::write(&files.stop, "") {
                        host.note(&format!("Steam not told to end: {error}"));
                    }
                    host.enter(Phase::Closing);
                    Instant::now()
                });
                if start.elapsed() > host.farewell() {
                    break None;
                }
                continue;
            }
            if is_choosing {
                if let Some(keep) = host.kept_saves() {
                    files.answer(keep)?;
                    is_choosing = false;
                    host.enter(connecting);
                }
                continue;
            }
            if let Some(differing) = files.question().filter(|_| !has_played) {
                is_choosing = true;
                host.enter(Phase::Saves(differing));
                continue;
            }
            let is_playing = host.is_running(STEAM_GAMES);
            if is_playing && !has_played {
                has_played = true;
                began = Instant::now();
                host.enter(Phase::Running);
            } else if has_played && is_playing == is_saving {
                is_saving = !is_playing;
                lived = is_saving.then(|| began.elapsed());
                let phase = if is_saving {
                    Phase::Closing
                } else {
                    Phase::Running
                };
                host.enter(phase);
            }
        };
        drop(files);
        if asked.is_some() {
            return Ok(Played::Done(exit, None));
        }
        while has_played && !host.is_cancelled() && host.is_running(STEAM_GAMES) {
            std::thread::sleep(CALM_TICK);
        }
        let end = match exit {
            Some(Exit::Code(code)) => End::read(code),
            _ => End::Broken,
        };
        match end {
            _ if has_played => Ok(Played::Done(exit, lived)),
            End::Good => Ok(Played::Done(exit, None)),
            End::SignIn(_) | End::Offline => Err(LaunchError::Steam(end)),
            End::Start(error) if IS_FINAL.contains(&error) => Err(LaunchError::Steam(end)),
            _ => {
                host.note(&format!("Steam needs its windows: {end:?}"));
                host.stop_all();
                Ok(Played::NotThisWay)
            }
        }
    }

    fn prepare(&self, app: u32, player: &Player, safe_mode: Option<&str>) -> io::Result<Files> {
        let steam = self.steam_folder();
        if !steam.join("steamclient64.dll").exists() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no client"));
        }
        let folder = steam.join("directec");
        fs::create_dir_all(&folder)?;
        fs::copy(
            self.layout.native_libs.join(PROGRAM),
            folder.join("steam.exe"),
        )?;
        let request = Request {
            app,
            id: player.id,
            account: player.account.clone(),
            token: player.token.clone(),
            option: 0,
            arguments: steam_words(safe_mode, &self.settings).join(" "),
            is_offline: self.settings.steam_offline,
        };
        let request = (request.write())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "text of several lines"))?;
        Files::write(&self.prefix, &request)
    }
}

const IS_FINAL: [i32; 4] = [5, 6, 18, 35];

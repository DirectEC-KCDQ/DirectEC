// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! The life of a session, from the preparation of Windows to the last window.

use crate::process::{Exit, Program};
use directec_auto_profiler::Settings;
use directec_runtime::{
    plan, take_back, LaunchPlan, Layout, Prefix, PrefixError, Replacement, Stack, Target,
};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The first start of Windows takes some ten seconds on a recent phone.
const BOOT_LIMIT: Duration = Duration::from_secs(300);
/// How often the state of the session is examined.
const TICK: Duration = Duration::from_millis(100);
/// Parts of the command lines of the clients of the stores, and of the games of Steam.
const STEAM: &str = "\\steam.exe";
const STEAM_GAMES: &str = "\\steamapps\\common\\";
const EPIC: &str = "\\epicgameslauncher.exe";
/// Left to the Epic Games launcher to send the saves: nothing tells when it is done.
const EPIC_FAREWELL: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Files and settings of the Windows environment.
    Preparing,
    /// First start of Windows, or first one with another version of Wine.
    Booting,
    /// Shaders are compiled, so that the game does not have to stop for them.
    Shaders,
    Running,
    /// Steam sends the saves to its servers before it ends.
    Closing,
}

#[derive(Debug)]
pub enum LaunchError {
    Prefix(PrefixError),
    /// The program could not be started.
    Start(io::Error),
    /// Windows did not start: how its process ended, `None` if it hangs.
    Boot(Option<Exit>),
}

impl std::fmt::Display for LaunchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Prefix(error) => error.fmt(f),
            Self::Start(error) => write!(f, "program not started: {error}"),
            Self::Boot(Some(exit)) => write!(f, "Windows did not start: {exit:?}"),
            Self::Boot(None) => f.write_str("Windows did not start in time"),
        }
    }
}

impl std::error::Error for LaunchError {}

impl From<PrefixError> for LaunchError {
    fn from(error: PrefixError) -> Self {
        Self::Prefix(error)
    }
}

impl From<io::Error> for LaunchError {
    fn from(error: io::Error) -> Self {
        Self::Prefix(error.into())
    }
}

/// What to run, everything being chosen.
pub struct Launch {
    pub layout: Layout,
    pub stack: Stack,
    pub settings: Settings,
    pub prefix: PathBuf,
    /// Names the caches of the game.
    pub fingerprint: String,
    pub target: Target,
    /// Fingerprint of the system, which the driver of the phone comes with.
    pub build: String,
    /// Size of the screen, for games that draw in a smaller one.
    pub panel: (i32, i32),
    /// Answers for DLSS. `settings` already know of it.
    pub dlss: Option<Replacement>,
}

/// What a session needs from its surroundings.
pub trait Host {
    fn start(&self, plan: &LaunchPlan) -> io::Result<Program>;
    /// Ends every process of the session.
    fn stop_all(&self);
    fn has_windows(&self) -> bool;
    /// Whether a program with `part` in its command line is running.
    fn is_running(&self, part: &str) -> bool;
    fn is_cancelled(&self) -> bool;
    fn enter(&self, phase: Phase);
    /// How many shaders of the game are compiled.
    fn compiled(&self, _done: usize, _total: usize) {}
    /// Whether the player prefers to play at once.
    fn is_impatient(&self) -> bool {
        false
    }
    /// Something for the log.
    fn note(&self, _text: &str) {}
    /// The Windows environment is new and ready, and nothing runs in it yet.
    fn created(&self) {}
    /// How long a session without program nor window is kept. Launchers start
    /// the game, then end before it shows anything.
    fn patience(&self) -> Duration {
        Duration::from_secs(8)
    }
    /// How long Steam may take to end.
    fn farewell(&self) -> Duration {
        Duration::from_secs(45)
    }
}

impl Launch {
    /// How any program is started in the environment of the session.
    pub fn plan(&self, target: &Target) -> LaunchPlan {
        let mut plan = plan(
            &self.layout,
            &self.stack,
            &self.settings,
            &self.prefix,
            &self.fingerprint,
            target,
        );
        let (width, height) = self.panel;
        (plan.environment).insert("DIRECTEC_PANEL".into(), format!("{width}x{height}"));
        plan
    }

    /// Folder shown to the program as drive `G:`.
    fn folder(&self) -> Option<&Path> {
        match &self.target {
            Target::Program { folder, .. } => Some(folder),
            Target::Installer { path } => path.parent(),
            Target::Steam { .. }
            | Target::SteamExit
            | Target::Epic { .. }
            | Target::TaskManager
            | Target::Boot => None,
        }
    }

    /// Runs the session to its end. `None` if it was cancelled before the program
    /// was started.
    pub fn run(&self, host: &impl Host) -> Result<Option<Exit>, LaunchError> {
        let result = self.run_programs(host);
        // Including the services Windows leaves behind.
        host.stop_all();
        // Nothing uses the files any more.
        if let Err(error) = take_back(&self.prefix) {
            host.note(&format!("files left in the folder of the game: {error}"));
        }
        result
    }

    fn run_programs(&self, host: &impl Host) -> Result<Option<Exit>, LaunchError> {
        host.enter(Phase::Preparing);
        // A session killed by the system leaves processes, whose registry would
        // overwrite the one prepared here.
        host.stop_all();
        // Nor did it give its folder back to the game. Before anything replaces the
        // environment, which is the only one to know of it.
        if let Err(error) = take_back(&self.prefix) {
            host.note(&format!("files left in the folder of the game: {error}"));
        }
        self.layout.prepare()?;
        let prefix = Prefix::new(&self.prefix);
        let model = self.layout.model(&self.stack.wine.id);
        let was_missing = prefix.create(&self.stack.wine, &model)?;
        prefix.map_drives(self.folder())?;
        let plan = self.plan(&self.target);
        let update = prefix.update(&self.stack, &self.settings, &plan)?;
        for directory in ["cpu", "gpu"] {
            let cache = self.layout.cache(&self.fingerprint).join(directory);
            std::fs::create_dir_all(cache)?;
        }
        if update.needs_boot {
            host.enter(Phase::Booting);
            prefix.before_boot(&self.stack.wine)?;
            let boot = host
                .start(&self.plan(&Target::Boot))
                .map_err(LaunchError::Start)?;
            match wait(&boot, host, BOOT_LIMIT) {
                Some(Exit::Code(0)) => {
                    // The server only writes the registry when it ends.
                    host.stop_all();
                    let model = update.is_new.then_some(model.as_path());
                    prefix.after_boot(&self.stack, model)?;
                    prefix.update(&self.stack, &self.settings, &plan)?;
                }
                _ if host.is_cancelled() => return Ok(None),
                exit => return Err(LaunchError::Boot(exit)),
            }
        }
        prefix.register_modules(&self.stack)?;
        for module in self.stack.missing_modules(&self.settings) {
            host.note(&format!("module chosen but not installed: {module}"));
        }
        if was_missing || update.is_new {
            host.created();
        }
        if host.is_cancelled() {
            return Ok(None);
        }
        let _shaders = crate::shaders::prepare(self, &plan, host);
        if host.is_cancelled() {
            return Ok(None);
        }
        if let Some(Err(error)) = self.dlss.as_ref().map(|dlss| dlss.place(&self.prefix)) {
            host.note(&format!("DLSS not replaced: {error}"));
        }
        host.enter(Phase::Running);
        let program = host.start(&plan).map_err(LaunchError::Start)?;
        if let Target::Steam { app_id, .. } = self.target {
            let games = app_id.map(|_| STEAM_GAMES);
            let exit = follow_client(&program, host, STEAM, games);
            self.close_steam(host);
            return Ok(exit);
        }
        if let Target::Epic { game } = &self.target {
            let folder = game.as_ref().map(|game| marker(&game.folder));
            let exit = follow_client(&program, host, EPIC, folder.as_deref());
            close_epic(host);
            return Ok(exit);
        }
        let exit = wait(&program, host, Duration::MAX);
        let mut quiet_since = Instant::now();
        while !host.is_cancelled() && quiet_since.elapsed() < host.patience() {
            std::thread::sleep(TICK);
            if host.has_windows() {
                quiet_since = Instant::now();
            }
        }
        Ok(exit)
    }

    /// Killed at once, Steam would lose the saves it did not send yet.
    fn close_steam(&self, host: &impl Host) {
        if !host.is_running(STEAM) {
            return;
        }
        host.enter(Phase::Closing);
        if host.start(&self.plan(&Target::SteamExit)).is_err() {
            return;
        }
        let start = Instant::now();
        while host.is_running(STEAM) && start.elapsed() < host.farewell() {
            std::thread::sleep(TICK);
        }
    }
}

/// What the command line of a program of this folder holds, whatever its drive.
fn marker(folder: &str) -> String {
    let path = folder.split_once(':').map_or(folder, |(_, path)| path);
    let parts = path.split(['\\', '/']).filter(|part| !part.is_empty());
    let parts: Vec<&str> = parts.collect();
    format!("\\{}\\", parts.join("\\"))
}

/// The launcher sends the saves once the game has ended. If the player closed the session,
/// the game still runs, and there is nothing to wait for.
fn close_epic(host: &impl Host) {
    if host.is_cancelled() || !host.is_running(EPIC) {
        return;
    }
    host.enter(Phase::Closing);
    let start = Instant::now();
    let limit = EPIC_FAREWELL.min(host.farewell());
    while !host.is_cancelled() && host.is_running(EPIC) && start.elapsed() < limit {
        std::thread::sleep(TICK);
    }
}

/// Waits for the end of the game, or of the client if no game was asked for. The
/// client starts itself again after its updates: its first process means nothing.
fn follow_client(
    program: &Program,
    host: &impl Host,
    client: &str,
    games: Option<&str>,
) -> Option<Exit> {
    let mut has_played = false;
    let mut last_seen = Instant::now();
    while !host.is_cancelled() && last_seen.elapsed() < host.patience() {
        std::thread::sleep(TICK);
        let is_playing = games.is_some_and(|games| host.is_running(games));
        has_played |= is_playing;
        if is_playing || (!has_played && (host.is_running(client) || host.has_windows())) {
            last_seen = Instant::now();
        }
    }
    program.wait(Duration::ZERO)
}

/// `None` if the session is cancelled or `limit` is reached before the end.
fn wait(program: &Program, host: &impl Host, limit: Duration) -> Option<Exit> {
    let start = Instant::now();
    while !host.is_cancelled() && start.elapsed() < limit {
        if let Some(exit) = program.wait(TICK) {
            return Some(exit);
        }
    }
    None
}

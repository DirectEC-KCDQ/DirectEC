// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::big_picture::BigPicture;
use crate::process::{Exit, Program};
use crate::steam::{Played, Player};
use directec_auto_profiler::{anti_cheats_in, Settings};
use directec_runtime::{
    base_of, plan, take_back, trim_shaders, CodeCache, LaunchPlan, Layout, Lesson, Prefix,
    PrefixError, Replacement, Stack, Target,
};
use directec_steam::choices;
use directec_steam_agent::end::End;
use directec_steam_agent::saves::{Differing, Keep};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const BOOT_LIMIT: Duration = Duration::from_secs(300);
pub(crate) const TICK: Duration = Duration::from_millis(100);
const STEAM: &str = "\\steam.exe";
pub(crate) const STEAM_GAMES: &str = "\\steamapps\\common\\";
const STARTED: Duration = Duration::from_secs(60);
const AT_ONCE: Duration = Duration::from_secs(10);
const TRANSLATION_LIMIT: Duration = Duration::from_secs(1800);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Preparing,
    Booting,
    Translating,
    Shaders,
    Connecting,
    Greeting,
    Offline,
    Saves(Differing),
    Running,
    Closing,
}

#[derive(Debug)]
pub enum LaunchError {
    Prefix(PrefixError),
    Start(io::Error),
    Boot(Option<Exit>),
    Steam(End),
    Store(&'static str, String),
}

impl std::fmt::Display for LaunchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Prefix(error) => error.fmt(f),
            Self::Start(error) => write!(f, "program not started: {error}"),
            Self::Boot(Some(exit)) => write!(f, "Windows did not start: {exit:?}"),
            Self::Boot(None) => f.write_str("Windows did not start in time"),
            Self::Steam(end) => write!(f, "refused by Steam: {end:?}"),
            Self::Store(_, reason) => write!(f, "refused by the store: {reason}"),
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

pub struct Launch {
    pub layout: Layout,
    pub stack: Stack,
    pub settings: Settings,
    pub prefix: PathBuf,
    pub fingerprint: String,
    pub target: Target,
    pub build: String,
    pub panel: (i32, i32),
    pub dlss: Option<Replacement>,
    pub player: Option<Player>,
    pub games: BTreeMap<String, String>,
}

pub trait Host {
    fn start(&self, plan: &LaunchPlan) -> io::Result<Program>;
    fn stop_all(&self);
    fn has_windows(&self) -> bool;
    fn is_running(&self, part: &str) -> bool;
    fn is_cancelled(&self) -> bool;
    fn enter(&self, phase: Phase);
    fn compiled(&self, _done: usize, _total: usize) {}
    fn is_impatient(&self) -> bool {
        false
    }
    fn shaders_patience(&self) -> Duration {
        Duration::from_secs(10)
    }
    fn last_words(&self) -> Result<Vec<String>, LaunchError> {
        Ok(Vec::new())
    }
    fn kept_saves(&self) -> Option<Keep> {
        None
    }
    fn falls(&self) -> u32 {
        0
    }
    fn note(&self, _text: &str) {}
    fn created(&self) {}
    fn patience(&self) -> Duration {
        Duration::from_secs(8)
    }
    fn farewell(&self) -> Duration {
        Duration::from_secs(45)
    }
}

fn clean_view(
    folder: &Path,
    executable: &str,
    prefix: &Path,
) -> io::Result<Option<tempfile::TempDir>> {
    if !executable.eq_ignore_ascii_case("Schedule I.exe") || !folder.is_absolute() {
        return Ok(None);
    }
    let marker = folder.join("Schedule I_Data/app.info");
    if !marker.metadata().is_ok_and(|m| m.len() <= 256)
        || !std::fs::read_to_string(marker).is_ok_and(|text| {
            text.trim_start_matches('\u{feff}')
                .lines()
                .map(str::trim)
                .eq(["TVGS", "Schedule I"])
        })
    {
        return Ok(None);
    }
    let files = std::fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
    let winmm = |entry: &std::fs::DirEntry| entry.file_name().eq_ignore_ascii_case("winmm.dll");
    if !files.iter().any(winmm) {
        return Ok(None);
    }
    let view = tempfile::Builder::new()
        .prefix("schedule-")
        .tempdir_in(prefix)?;
    for item in files {
        if winmm(&item) {
            continue;
        }
        let dest = view.path().join(item.file_name());
        if item.file_name().eq_ignore_ascii_case(executable) {
            std::fs::copy(item.path(), dest)?;
        } else {
            std::os::unix::fs::symlink(item.path(), dest)?;
        }
    }
    Ok(Some(view))
}

impl Launch {
    pub fn plan(&self, target: &Target) -> LaunchPlan {
        self.plan_in(&self.prefix, target)
    }

    fn plan_in(&self, prefix: &Path, target: &Target) -> LaunchPlan {
        let mut plan = plan(
            &self.layout,
            &self.stack,
            &self.settings,
            prefix,
            &self.fingerprint,
            target,
        );
        let (width, height) = self.panel;
        (plan.environment).insert("DIRECTEC_PANEL".into(), format!("{width}x{height}"));
        if matches!(target, Target::Steam { .. }) && !self.games.is_empty() {
            let line = |(folder, name): (&String, &String)| {
                format!("{folder}\t{}", self.layout.cache(name).display())
            };
            let lines: Vec<_> = self.games.iter().map(line).collect();
            (plan.environment).insert("DIRECTEC_GAMES".into(), lines.join("\n"));
        }
        plan
    }

    fn folder(&self) -> Option<&Path> {
        match &self.target {
            Target::Program { folder, .. } => Some(folder),
            Target::Installer { path } => path.parent(),
            Target::Steam { .. }
            | Target::SteamAgent
            | Target::SteamExit
            | Target::CodeCompiler
            | Target::TaskManager
            | Target::Boot => None,
        }
    }

    pub fn run(&self, host: &impl Host) -> Result<Option<Exit>, LaunchError> {
        let result = self.run_programs(host);
        host.stop_all();
        if let Err(error) = take_back(&self.prefix) {
            host.note(&format!("files left in the folder of the game: {error}"));
        }
        result
    }

    fn run_programs(&self, host: &impl Host) -> Result<Option<Exit>, LaunchError> {
        host.enter(Phase::Preparing);
        host.stop_all();
        if let Err(error) = take_back(&self.prefix) {
            host.note(&format!("files left in the folder of the game: {error}"));
        }
        self.layout.prepare()?;
        let prefix = Prefix::new(&self.prefix);
        let mut is_new = false;
        if !prefix.follows(&self.stack) {
            if !self.make_base(host)? {
                return Ok(None);
            }
            is_new = prefix.follow(&self.stack, &self.layout)?;
            if let Err(error) = Prefix::forget_bases(&self.stack, &self.layout) {
                host.note(&format!("a former Windows stays: {error}"));
            }
        }
        let view = match &self.target {
            Target::Program { folder, executable } => {
                if let Some(view) = crate::dungeons::view(folder, executable, &self.prefix)? {
                    host.note("dungeons-ii isolated-view winmm=system onlinefix64=excluded");
                    Some(view)
                } else if self
                    .settings
                    .dll_overrides
                    .get("winmm")
                    .is_some_and(|s| s == "b")
                    || self.settings.modules.get("local-winmm-x64") == Some(&true)
                {
                    clean_view(folder, executable, &self.prefix)?
                } else {
                    None
                }
            }
            _ => None,
        };
        let folder = view.as_ref().map(|dir| dir.path());
        prefix.map_drives(folder.or_else(|| self.folder()))?;
        let mut plan = self.plan(&self.target);
        if let (Some(dir), Some(original)) = (folder, self.folder()) {
            let relative = plan
                .working_directory
                .strip_prefix(original)
                .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
            plan.working_directory = dir.join(relative);
        }
        prefix.update(&self.stack, &self.settings, &plan)?;
        for directory in ["cpu", "gpu"] {
            let cache = self.layout.cache(&self.fingerprint).join(directory);
            std::fs::create_dir_all(cache)?;
        }
        let shaders = self.layout.cache(&self.fingerprint).join("gpu");
        if let Err(error) = trim_shaders(&shaders, self.settings.shader_cache_mb) {
            host.note(&format!("shader cache not trimmed: {error}"));
        }
        prefix.register_modules(&self.stack)?;
        prefix.register(&self.stack, &base_of(&self.stack, &self.layout))?;
        prefix.calm()?;
        let answered = match &self.dlss {
            Some(dlss) => dlss.place(&self.prefix),
            None => Replacement::withdraw(&self.prefix),
        };
        if let Err(error) = answered {
            host.note(&format!("DLSS not replaced: {error}"));
        }
        for module in self.stack.missing_modules(&self.settings) {
            host.note(&format!("module chosen but not installed: {module}"));
        }
        if is_new {
            host.created();
        }
        if host.is_cancelled() {
            return Ok(None);
        }
        self.arrange_code(&plan, host, true);
        let _shaders = crate::shaders::prepare(self, &plan, host, Some(host.shaders_patience()));
        if host.is_cancelled() {
            return Ok(None);
        }
        if let Target::Steam { app_id, .. } = self.target {
            self.tell_steam(app_id, host);
        }
        self.play_as_it_wants(&plan, host)
    }

    fn make_base(&self, host: &impl Host) -> Result<bool, LaunchError> {
        let base = base_of(&self.stack, &self.layout);
        if Prefix::new(&base).exists() || Prefix::promote(&self.stack, &self.layout)? {
            return Ok(true);
        }
        host.enter(Phase::Booting);
        let workshop = Prefix::new(self.layout.workshop());
        workshop.remove()?;
        workshop.create(&self.stack.wine, &base)?;
        workshop.map_drives(None)?;
        let plan = self.plan_in(workshop.path(), &Target::Boot);
        workshop.update(&self.stack, &self.settings, &plan)?;
        workshop.before_boot(&self.stack.wine)?;
        let boot = host.start(&plan).map_err(LaunchError::Start)?;
        let exit = wait(&boot, host, BOOT_LIMIT);
        host.stop_all();
        let result = match exit {
            Some(Exit::Code(0)) => workshop.after_boot(&self.stack, &base).map(|is_whole| {
                if !is_whole {
                    host.note("Windows was not written whole: no base");
                }
                true
            }),
            _ if host.is_cancelled() => Ok(false),
            exit => return Err(LaunchError::Boot(exit)),
        };
        workshop.remove()?;
        Ok(result?)
    }

    fn play_as_it_wants(
        &self,
        plan: &LaunchPlan,
        host: &impl Host,
    ) -> Result<Option<Exit>, LaunchError> {
        let cache = self.layout.cache(&self.fingerprint);
        let mut lesson = Lesson::load(&cache);
        let initial_directory = plan.working_directory.clone();
        let mut usual = plan.clone();
        loop {
            let mut plan = usual.clone();
            if let Some(identity) = lesson.identity.filter(|_| self.stack.identity.is_none()) {
                identity.tell(&mut plan.environment);
            }
            let falls = host.falls();
            let start = Instant::now();
            let (exit, own_life) = self.play(plan, host)?;
            let lived = start.elapsed().saturating_sub(host.patience());
            let is_failure = matches!(exit, Some(Exit::Code(1..) | Exit::Signal(_)));
            let is_told = host.falls() > falls;
            let is_stillborn = match own_life {
                Some(life) => is_told && life < AT_ONCE,
                None => is_failure && lived < AT_ONCE,
            };
            if is_stillborn && !host.is_cancelled() && self.forget_code(&usual, host) {
                host.stop_all();
                usual = self.plan(&self.target);
                usual.working_directory = initial_directory.clone();
                self.arrange_code(&usual, host, true);
                continue;
            }
            let has_fallen = is_failure && is_told && lived < STARTED;
            let is_silent = matches!(exit, Some(Exit::Unknown) | None);
            let is_known = self.stack.identity.is_some() || lesson.is_settled();
            if host.is_cancelled() || is_silent || is_known || !self.may_be_another_card() {
                return Ok(exit);
            }
            let is_again = lesson.learn(!has_fallen, self.stack.gpu);
            if let Err(error) = lesson.save(&cache) {
                host.note(&format!("the card of this game is not kept: {error}"));
            }
            if !is_again {
                return Ok(exit);
            }
            host.note(&format!("the game fell: again as {:?}", lesson.identity));
            host.stop_all();
        }
    }

    fn forget_code(&self, plan: &LaunchPlan, host: &impl Host) -> bool {
        let Some(cache) = plan.code_cache.as_ref().filter(|cache| cache.is_filled()) else {
            return false;
        };
        match cache.give_up() {
            Ok(()) => host.note("the game fell with the code prepared for it: again without it"),
            Err(error) => host.note(&format!("code cache still used: {error}")),
        }
        !cache.is_filled()
    }

    fn may_be_another_card(&self) -> bool {
        match &self.target {
            Target::Program { folder, .. } => {
                anti_cheats_in(folder).is_some_and(|found| found.is_empty())
            }
            _ => false,
        }
    }

    fn play(
        &self,
        mut plan: LaunchPlan,
        host: &impl Host,
    ) -> Result<(Option<Exit>, Option<Duration>), LaunchError> {
        if matches!(self.target, Target::Steam { .. }) {
            if let Played::Done(exit, lived) = self.play_without_windows(host)? {
                return Ok((exit, lived));
            }
            if host.is_cancelled() {
                return Ok((None, None));
            }
        }
        let mut dungeons = false;
        let started = std::time::SystemTime::now();
        if let Target::Program { folder, executable } = &self.target {
            if let Some(report) =
                crate::dungeons::apply(folder, executable, &self.prefix, &mut plan.environment)
            {
                host.note(&report);
                dungeons = true;
                if let Some((_, error)) = crate::dungeons::crash(&self.prefix) {
                    host.note(&format!("dungeons-ii previous-ue-error {error}"));
                }
            }
            plan.arguments.extend(host.last_words()?);
            if host.is_cancelled() {
                return Ok((None, None));
            }
        }
        host.enter(Phase::Running);
        let mut console = matches!(
            self.target,
            Target::Steam {
                big_picture: true,
                ..
            }
        )
        .then(|| BigPicture::new(&self.steam_folder()));
        let program = host.start(&plan).map_err(LaunchError::Start)?;
        if let Target::Steam { app_id, .. } = self.target {
            let games = app_id.map(|_| STEAM_GAMES);
            let is_left = || {
                let is_left = console.as_mut().is_some_and(BigPicture::is_left);
                is_left && !host.is_running(STEAM_GAMES)
            };
            let exit = follow_client(&program, host, STEAM, games, is_left);
            self.close_steam(host);
            return Ok((exit, None));
        }
        let exit = wait(&program, host, Duration::MAX);
        if self.target.is_mk10() {
            host.note(&format!(
                "mk10 exit={exit:?} elapsed_ms={} cancelled={}",
                started.elapsed().unwrap_or_default().as_millis(),
                host.is_cancelled()
            ));
        }
        if dungeons {
            if let Some((_, error)) =
                crate::dungeons::crash(&self.prefix).filter(|(time, _)| *time >= started)
            {
                host.note(&format!("dungeons-ii ue-error {error}"));
            }
        }
        let mut quiet_since = Instant::now();
        while !host.is_cancelled() && quiet_since.elapsed() < host.patience() {
            std::thread::sleep(TICK);
            if host.has_windows() {
                quiet_since = Instant::now();
            }
        }
        Ok((exit, None))
    }

    pub(crate) fn steam_folder(&self) -> PathBuf {
        self.prefix.join("drive_c/Program Files (x86)/Steam")
    }

    fn tell_steam(&self, app: Option<u32>, host: &impl Host) {
        let root = self.steam_folder();
        let mut result = choices::set_offline(&root, self.settings.steam_offline);
        if let Some(app) = app {
            result = result.and(choices::set_cloud(&root, app, self.settings.steam_cloud));
        }
        if let Err(error) = result {
            host.note(&format!("choices not given to Steam: {error}"));
        }
    }

    pub fn prepare_ahead(&self, host: &impl Host) {
        let plan = self.plan(&self.target);
        if Prefix::new(&self.prefix).exists() {
            self.translate(&plan, host);
        }
        if !host.is_cancelled() {
            crate::shaders::prepare(self, &plan, host, None);
        }
    }

    fn arrange_code(&self, plan: &LaunchPlan, host: &impl Host, tell: bool) -> bool {
        if let Some(cache) = &plan.translation_cache {
            let result = if tell {
                cache.prepare_with(|line| host.note(line))
            } else {
                cache.prepare()
            };
            if let Err(error) = result {
                host.note(&format!("translated code not sorted: {error}"));
            }
        }
        match plan.code_cache.as_ref().map(CodeCache::prepare) {
            Some(Ok(())) => true,
            Some(Err(error)) => {
                host.note(&format!("code cache not ready: {error}"));
                false
            }
            None => false,
        }
    }

    fn translate(&self, plan: &LaunchPlan, host: &impl Host) {
        if !self.arrange_code(plan, host, false) {
            return;
        }
        let Some(cache) = plan.code_cache.as_ref().filter(|cache| cache.has_news()) else {
            return;
        };
        host.enter(Phase::Translating);
        let compiler = match host.start(&self.plan(&Target::CodeCompiler)) {
            Ok(compiler) => compiler,
            Err(error) => {
                host.note(&format!("code not translated: {error}"));
                return;
            }
        };
        let start = Instant::now();
        while !host.is_cancelled() && start.elapsed() < TRANSLATION_LIMIT {
            if let Some(exit) = compiler.wait(TICK) {
                host.note(&format!(
                    "code translated in {} s: {exit:?}",
                    start.elapsed().as_secs()
                ));
                if exit != Exit::Code(0) {
                    if let Err(error) = cache.give_up() {
                        host.note(&format!("code cache still used: {error}"));
                    }
                }
                host.stop_all();
                return;
            }
        }
        host.note("code translated in part");
        host.stop_all();
    }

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

fn follow_client(
    program: &Program,
    host: &impl Host,
    client: &str,
    games: Option<&str>,
    mut is_left: impl FnMut() -> bool,
) -> Option<Exit> {
    let mut has_played = false;
    let mut last_seen = Instant::now();
    while !host.is_cancelled() && last_seen.elapsed() < host.patience() && !is_left() {
        std::thread::sleep(TICK);
        let is_playing = games.is_some_and(|games| host.is_running(games));
        has_played |= is_playing;
        if is_playing || (!has_played && (host.is_running(client) || host.has_windows())) {
            last_seen = Instant::now();
        }
    }
    program.wait(Duration::ZERO)
}

fn wait(program: &Program, host: &impl Host, limit: Duration) -> Option<Exit> {
    let start = Instant::now();
    while !host.is_cancelled() && start.elapsed() < limit {
        if let Some(exit) = program.wait(TICK) {
            return Some(exit);
        }
    }
    None
}

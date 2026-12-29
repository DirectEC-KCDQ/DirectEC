// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::{big_picture, doctor, epic, shaders, steam};
use directec_auto_profiler::{
    find_background, find_cover, find_executables, find_installed, icon, inspect, product_name,
    GameReport, Hardware, PeError, ProfileDb, ProfileError, Settings, TranslationPreset,
};
use directec_components::{
    Component, Error as ComponentError, InstallRequest, Kind, Progress, Store,
};
use directec_runtime::{
    plan, steam_request, take_back, LaunchPlan, Layout, Missing, Prefix, Refusal, Replacement,
    Stack, Target, Tuning,
};
use directec_saves::{Error as SaveError, Place, Reason, Vault};
#[cfg(target_os = "android")]
use directec_session::tasks;
use directec_shader_delivery::Error as ShaderError;
use directec_steam::{app_of, Speed, Steam};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failure {
    pub code: &'static str,
    pub detail: String,
}

impl Failure {
    pub fn new(code: &'static str, detail: impl ToString) -> Self {
        Self {
            code,
            detail: detail.to_string(),
        }
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        let code = match error.kind() {
            io::ErrorKind::NotFound => "not-found",
            io::ErrorKind::PermissionDenied => "permission-denied",
            io::ErrorKind::StorageFull => "storage-full",
            _ => "io",
        };
        Self::new(code, error)
    }
}

impl From<ComponentError> for Failure {
    fn from(error: ComponentError) -> Self {
        let code = match error {
            ComponentError::Io(error) => return error.into(),
            ComponentError::UnknownFormat => "unknown-format",
            ComponentError::UnsafePath(_) => "unsafe-archive",
            ComponentError::TooLarge(_) => "archive-too-large",
            ComponentError::HashMismatch { .. } => "hash-mismatch",
            ComponentError::NoWayland => "wine-without-wayland",
            ComponentError::BadMetadata(_) | ComponentError::MissingFile(_) => "bad-package",
            ComponentError::UnsupportedKind(_) => "unsupported-component",
            ComponentError::NotInstalled(_) => "not-installed",
            ComponentError::Cancelled => "cancelled",
        };
        Self::new(code, error)
    }
}

impl From<SaveError> for Failure {
    fn from(error: SaveError) -> Self {
        let code = match error {
            SaveError::Io(error) => return error.into(),
            SaveError::Unknown(_) => "not-found",
            SaveError::Damaged(_) => "damaged-save",
            SaveError::BadArchive(_) => "bad-save-archive",
        };
        Self::new(code, error)
    }
}

impl From<ShaderError> for Failure {
    fn from(error: ShaderError) -> Self {
        let code = match error {
            ShaderError::Io(error) => return error.into(),
            ShaderError::NothingToShare => "nothing-to-share",
            ShaderError::BadSignature => "bad-signature",
            ShaderError::Busy => "shaders-in-use",
            _ => "bad-shaders",
        };
        Self::new(code, error)
    }
}

impl From<ProfileError> for Failure {
    fn from(error: ProfileError) -> Self {
        Self::new("bad-profile", error)
    }
}

impl From<PeError> for Failure {
    fn from(error: PeError) -> Self {
        match error {
            PeError::Io(error) => error.into(),
            error => Self::new("not-a-program", error),
        }
    }
}

impl From<Missing> for Failure {
    fn from(missing: Missing) -> Self {
        Self::new("missing-component", missing)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct SessionRequest {
    pub target: Target,
    pub settings: Settings,
    pub prefix: String,
    pub fingerprint: String,
    pub gpu: String,
    #[serde(default)]
    pub build: String,
    #[serde(default)]
    pub player: Option<directec_steam_network::Session>,
    #[serde(default)]
    pub epic: Option<epic::Player>,
    #[serde(default)]
    pub games: BTreeMap<String, String>,
    #[serde(default)]
    pub program: Option<Program>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Program {
    pub folder: PathBuf,
    pub executable: String,
}

#[derive(Debug, Deserialize)]
pub struct Phone {
    pub keyboard: String,
    pub language: String,
    pub dns: Vec<String>,
    #[serde(default)]
    pub is_developer: bool,
}

impl Phone {
    pub fn complete(&self, settings: &mut Settings) {
        if settings.language.is_empty() {
            settings.language.clone_from(&self.language);
        }
        if !self.dns.is_empty() {
            let servers = settings.env.entry("DIRECTEC_DNS".into());
            servers.or_insert_with(|| self.dns.join(","));
        }
    }
}

#[cfg(any(target_os = "android", test))]
pub fn check_page_file(settings: &mut Settings) {
    if settings.pagefile_folder.is_empty() {
        return;
    }
    let Ok(files) = std::fs::read_dir(&settings.pagefile_folder) else {
        settings.pagefile_folder.clear();
        return;
    };
    for file in files.flatten() {
        let name = file.file_name();
        let is_ours = (name.to_str()).is_some_and(|name| {
            let number = name.strip_prefix("pagefile-");
            let number = number.and_then(|name| name.strip_suffix(".sys"));
            number.is_some_and(|number| number.parse::<u32>().is_ok())
        });
        if is_ours {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

#[derive(Default)]
pub(crate) struct Job {
    stage: Mutex<&'static str>,
    pub(crate) progress: directec_content::Progress,
}

impl Job {
    pub(crate) fn show(&self, stage: &'static str) {
        *lock(&self.stage) = stage;
    }
}

pub struct Core {
    layout: Layout,
    store: Store,
    profiles: ProfileDb,
    jobs: Mutex<HashMap<String, Arc<Job>>>,
    pub(crate) sign_in: steam::Waiting,
    pub(crate) big_picture: big_picture::Shown,
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn read<T: DeserializeOwned>(request: &str) -> Result<T, Failure> {
    serde_json::from_str(request).map_err(|error| Failure::new("bad-request", error))
}

pub(crate) fn answer(value: impl Serialize) -> Result<Value, Failure> {
    serde_json::to_value(value).map_err(|error| Failure::new("internal", error))
}

pub(crate) fn check_name(name: &str) -> Result<&str, Failure> {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || name.len() > 64 || !name.chars().all(is_plain) {
        return Err(Failure::new(
            "bad-request",
            format!("invalid name: {name:?}"),
        ));
    }
    Ok(name)
}

const REQUEST_READ: Duration = Duration::from_secs(300);

pub(crate) fn forget_requests(layout: &Layout, age: Duration) {
    let prefixes = std::fs::read_dir(layout.prefixes());
    for prefix in prefixes.into_iter().flatten().flatten() {
        let request = steam_request(&prefix.path());
        let written = std::fs::metadata(&request).and_then(|about| about.modified());
        let Ok(written) = written else { continue };
        if written.elapsed().map_or(true, |elapsed| elapsed >= age) {
            let _ = std::fs::remove_file(request);
        }
    }
}

fn remove_folder(path: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn folder_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => folder_size(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |metadata| metadata.len()),
            _ => 0,
        })
        .sum()
}

fn local_windows_modules(
    root: &Path,
    settings: &Settings,
    stack: &mut Stack,
) -> Result<(), Failure> {
    use directec_components::{FileMapping, PackageInfo, Target as FileTarget};
    let packages: [(&str, &[&str]); 2] = [
        ("local-winmm-x64", &["winmm.dll", "winmmbase.dll"]),
        ("local-dxgi-x64", &["dxgi.dll"]),
    ];
    for (id, libraries) in packages {
        if settings.modules.get(id) != Some(&true) {
            continue;
        }
        let path = root.join(".local-x64").join(id);
        if !libraries.iter().all(|name| path.join(name).is_file()) {
            continue;
        }
        let mut files = Vec::new();
        let mut hashes = Vec::new();
        let mut size = 0;
        for &name in libraries {
            let file = path.join(name);
            size += file.metadata()?.len();
            hashes.push(directec_components::sha256_file(&file)?);
            files.push(FileMapping {
                source: name.into(),
                target: FileTarget::System32,
                name: name.into(),
            });
        }
        stack.modules.push(Component {
            id: id.into(),
            path,
            sha256: hashes.join("-"),
            imported: true,
            traits: None,
            unpacked_bytes: size,
            info: PackageInfo {
                kind: Kind::WindowsModules,
                version: id.into(),
                description: String::new(),
                wine: None,
                library: None,
                min_api: None,
                files,
            },
        });
    }
    Ok(())
}

impl Core {
    pub fn new(files: &str, native_libs: &str) -> Result<Self, Failure> {
        let layout = Layout::new(files, native_libs);
        forget_requests(&layout, REQUEST_READ);
        Ok(Self {
            store: Store::open(layout.components())?,
            profiles: ProfileDb::builtin()?,
            jobs: Mutex::default(),
            sign_in: Mutex::default(),
            big_picture: Mutex::default(),
            layout,
        })
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn components(&self) -> Result<Vec<Component>, Failure> {
        Ok(self.store.list()?)
    }

    pub fn call(&self, method: &str, request: &str) -> String {
        match self.dispatch(method, request) {
            Ok(value) => json!({ "ok": value }),
            Err(failure) => json!({ "error": failure }),
        }
        .to_string()
    }

    fn dispatch(&self, method: &str, request: &str) -> Result<Value, Failure> {
        #[derive(Deserialize)]
        struct ComponentId {
            kind: Kind,
            id: String,
        }
        #[derive(Deserialize)]
        struct Renaming {
            kind: Kind,
            id: String,
            label: String,
            sha256: String,
        }
        #[derive(Deserialize)]
        struct JobName {
            job: String,
        }
        #[derive(Deserialize)]
        struct Location {
            path: PathBuf,
        }
        #[derive(Deserialize)]
        struct Question {
            game: GameReport,
            hardware: Hardware,
            #[serde(default)]
            player: Map<String, Value>,
        }
        #[derive(Deserialize)]
        struct InPrefix {
            prefix: String,
        }

        #[derive(Deserialize)]
        struct Data {
            prefix: String,
            fingerprint: String,
        }

        #[derive(Deserialize)]
        struct SteamSpeed {
            speed: Speed,
        }

        #[derive(Deserialize)]
        struct Artwork {
            folder: PathBuf,
            executable: String,
            icon: PathBuf,
        }

        match method {
            "components/list" => answer(self.store.list()?),
            "components/install" => self.install(read(request)?),
            "translation/presets" => answer(
                TranslationPreset::NAMED
                    .map(|preset| json!({ "preset": preset, "tuning": Tuning::of(preset) })),
            ),
            "modules/list" => answer(directec_components::modules()),
            "components/rename" => {
                let Renaming {
                    kind,
                    id,
                    label,
                    sha256,
                } = read(request)?;
                answer(self.store.rename(kind, &id, &label, &sha256)?)
            }
            "components/remove" => {
                let ComponentId { kind, id } = read(request)?;
                answer(self.store.remove(kind, &id)?)
            }
            "jobs/progress" => {
                let JobName { job } = read(request)?;
                let job = lock(&self.jobs).get(&job).cloned();
                Ok(job.map_or(Value::Null, |job| {
                    let progress = &job.progress;
                    let is_checking = progress.is_checking.load(Ordering::Relaxed);
                    json!({
                        "stage": if is_checking { "verifying" } else { *lock(&job.stage) },
                        "bytes": progress.done.load(Ordering::Relaxed),
                        "total": progress.total.load(Ordering::Relaxed),
                        "received": progress.received.load(Ordering::Relaxed),
                        "written": progress.written.load(Ordering::Relaxed),
                        "size": progress.size.load(Ordering::Relaxed),
                    })
                }))
            }
            "jobs/cancel" => {
                let JobName { job } = read(request)?;
                if let Some(job) = lock(&self.jobs).get(&job) {
                    job.progress.cancel();
                }
                Ok(Value::Null)
            }
            "games/find" => {
                let Location { path } = read(request)?;
                answer(find_executables(&path)?)
            }
            "games/installed" => {
                let place: InPrefix = read(request)?;
                let prefix = self.layout.prefixes().join(check_name(&place.prefix)?);
                let drive = prefix.join("drive_c");
                let executables = match find_installed(&drive) {
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
                    found => found?,
                };
                Ok(json!({ "folder": drive, "executables": executables }))
            }
            "games/inspect" => {
                let Location { path } = read(request)?;
                let report = inspect(&path)?;
                let blocked: Vec<_> = report
                    .anti_cheats
                    .iter()
                    .filter(|anti_cheat| anti_cheat.needs_kernel_driver())
                    .collect();
                Ok(json!({
                    "is_32bit": report.is_32bit(),
                    "main_api": report.main_api(),
                    "impossible_anti_cheats": blocked,
                    "game": report,
                }))
            }
            "games/resolve" => {
                let question: Question = read(request)?;
                answer(self.profiles.resolve(
                    &question.game,
                    &question.hardware,
                    &question.player,
                )?)
            }
            "games/artwork" => {
                let game: Artwork = read(request)?;
                self.artwork(&game.folder, &game.executable, &game.icon)
            }
            "steam/status" => Ok(self.steam_status()),
            "steam/speed" => {
                let choice: SteamSpeed = read(request)?;
                if let Some(steam) = Steam::open(self.steam_folder()) {
                    steam.set_download_speed(choice.speed)?;
                }
                Ok(Value::Null)
            }
            "steam/achievements" => {
                let question: SteamGame = read(request)?;
                Ok(self.steam_achievements(&question))
            }
            #[cfg(target_os = "android")]
            "tasks/list" => answer(tasks::list()),
            #[cfg(target_os = "android")]
            "tasks/threads" => answer(tasks::threads(read::<TaskChoice>(request)?.id)?),
            #[cfg(target_os = "android")]
            "tasks/stack" => {
                let TaskThread { id, thread } = read(request)?;
                answer(tasks::stack(id, thread)?)
            }
            #[cfg(target_os = "android")]
            "tasks/end" => answer(tasks::end(read::<TaskChoice>(request)?.id)?),
            #[cfg(target_os = "android")]
            "tasks/priority" => {
                let TaskPriority { id, priority } = read(request)?;
                answer(tasks::set_priority(id, priority)?)
            }
            "saves/list" => answer(self.vault(&read::<Saves>(request)?.prefix)?.list()),
            "saves/keep" => {
                let saves: Saves = read(request)?;
                let vault = self.vault(&saves.prefix)?;
                answer(vault.keep(&self.place(&saves)?, Reason::Session)?)
            }
            "saves/restore" => {
                let saves: Saves = read(request)?;
                let vault = self.vault(&saves.prefix)?;
                answer(vault.restore(&self.place(&saves)?, saves.id)?)
            }
            "saves/export" => {
                let saves: Saves = read(request)?;
                let file = std::fs::File::create(&saves.archive)?;
                answer(self.vault(&saves.prefix)?.export(saves.id, file)?)
            }
            "saves/import" => {
                let saves: Saves = read(request)?;
                let file = std::fs::File::open(&saves.archive)?;
                answer(self.vault(&saves.prefix)?.import(file)?)
            }
            "saves/forget" => {
                let saves: Saves = read(request)?;
                answer(remove_folder(&self.saves(&saves.prefix)?)?)
            }
            "games/usage" => {
                let data: Data = read(request)?;
                let prefix = self.layout.prefixes().join(check_name(&data.prefix)?);
                let cache = self.layout.cache(check_name(&data.fingerprint)?);
                Ok(json!({
                    "prefix": folder_size(&prefix),
                    "cache": folder_size(&cache),
                }))
            }
            "games/clear-cache" => {
                let data: Data = read(request)?;
                let cache = self.layout.cache(check_name(&data.fingerprint)?);
                answer(remove_folder(&cache)?)
            }
            "games/forget" => {
                let data: Data = read(request)?;
                let prefix = self.layout.prefixes().join(check_name(&data.prefix)?);
                let cache = self.layout.cache(check_name(&data.fingerprint)?);
                doctor::doctor(self).forget(&data.fingerprint)?;
                take_back(&prefix)?;
                remove_folder(&prefix)?;
                answer(remove_folder(&cache)?)
            }
            "storage/usage" => {
                let environments =
                    folder_size(&self.layout.prefixes()) + folder_size(&self.layout.bases());
                Ok(json!({
                    "components": folder_size(&self.layout.components()),
                    "environments": environments,
                    "saves": folder_size(&self.all_saves()),
                    "caches": folder_size(&self.layout.caches()) + doctor::doctor(self).size(),
                }))
            }
            "storage/clear-caches" => {
                doctor::doctor(self).clear()?;
                answer(remove_folder(&self.layout.caches())?)
            }
            "doctor/consult" => doctor::consult(self, &read(request)?),
            "doctor/treat" => doctor::treat(self, &read(request)?),
            "doctor/restore" => doctor::restore(self, &read(request)?),
            "doctor/conclude" => doctor::conclude(self, &read(request)?),
            "shaders/status" => shaders::status(self, &read(request)?),
            "shaders/keys" => shaders::keys(self, &read(request)?),
            "shaders/offer" => shaders::offer(self, &read(request)?),
            "shaders/receive" => shaders::receive(self, &read(request)?),
            "shaders/export" => shaders::export(self, &read(request)?),
            "shaders/delete" => shaders::delete(self, &read(request)?),
            "session/preview" => answer(self.preview(&read(request)?)?),
            "session/components" => {
                let request: SessionRequest = read(request)?;
                let mut stack = self.stack(&request)?;
                let _ = self.replace_dlss(&request, &mut stack)?;
                answer(stack.used(&request.settings))
            }
            #[cfg(target_os = "android")]
            "hardware/probe" => answer(crate::hardware::probe()),
            _ => steam::dispatch(self, method, request)
                .or_else(|| epic::dispatch(self, method, request))
                .or_else(|| big_picture::dispatch(self, method, request))
                .unwrap_or_else(|| Err(Failure::new("unknown-method", method))),
        }
    }

    pub(crate) fn start_job(&self, name: &str) -> Arc<Job> {
        let job = Arc::new(Job::default());
        lock(&self.jobs).insert(name.to_owned(), job.clone());
        job
    }

    pub(crate) fn end_job(&self, name: &str) {
        lock(&self.jobs).remove(name);
    }

    fn install(&self, request: Install) -> Result<Value, Failure> {
        let job = self.start_job(&request.job);
        let result = self.store.install(
            &InstallRequest {
                archive: &request.archive,
                expected_sha256: request.sha256.as_deref(),
                name: Some(&request.job),
                label: request.label.as_deref(),
                kind_hint: request.kind,
            },
            &mut |progress| {
                job.show(match progress {
                    Progress::Verifying => "verifying",
                    Progress::Unpacking { bytes } => {
                        job.progress.done.store(bytes, Ordering::Relaxed);
                        "unpacking"
                    }
                    Progress::Finishing => "finishing",
                });
                !job.progress.is_cancelled.load(Ordering::Relaxed)
            },
        );
        self.end_job(&request.job);
        answer(result?)
    }

    fn artwork(&self, folder: &Path, executable: &str, to: &Path) -> Result<Value, Failure> {
        let program = folder.join(executable);
        let app = app_of(folder);
        let steam = Steam::open(self.steam_folder());
        let picture = find_cover(folder, executable)
            .or_else(|| steam.as_ref()?.cover(app?, STEAM_LANGUAGE))
            .or_else(|| find_background(folder, executable));
        let has_icon = match icon(&program) {
            Some(png) => std::fs::write(to, png).map(|()| true)?,
            None => false,
        };
        Ok(json!({
            "name": product_name(&program),
            "steam_app": app,
            "picture": picture,
            "has_icon": has_icon,
        }))
    }

    pub(crate) fn steam_prefix(&self) -> PathBuf {
        self.layout.prefixes().join(STEAM_PREFIX)
    }

    pub(crate) fn steam_folder(&self) -> PathBuf {
        self.steam_prefix()
            .join("drive_c/Program Files (x86)/Steam")
    }

    fn steam_status(&self) -> Value {
        let Some(steam) = Steam::open(self.steam_folder()) else {
            return json!({ "is_installed": false, "apps": [] });
        };
        let prefix = Prefix::new(self.steam_prefix());
        let apps = steam.apps(&|path| prefix.locate(path));
        let apps: Vec<Value> = apps
            .iter()
            .map(|app| json!({ "app": app, "picture": steam.cover(app.id, STEAM_LANGUAGE) }))
            .collect();
        json!({
            "is_installed": true,
            "is_complete": steam.is_complete() || directec_steam_network::Official::is_prepared(&self.steam_folder()),
            "program": steam.program(),
            "apps": apps,
        })
    }

    fn steam_achievements(&self, question: &SteamGame) -> Value {
        let Some(steam) = Steam::open(self.steam_folder()) else {
            return Value::Null;
        };
        let changed = steam.last_achievement_change(question.app).unwrap_or(0);
        if question.after.is_some_and(|after| changed <= after) {
            return Value::Null;
        }
        let languages: Vec<&str> = question.languages.iter().map(String::as_str).collect();
        let achievements = steam.achievements(question.app, &languages);
        json!({ "changed": changed, "achievements": achievements })
    }

    fn saves(&self, prefix: &str) -> Result<PathBuf, Failure> {
        Ok(self.all_saves().join(check_name(prefix)?))
    }

    fn all_saves(&self) -> PathBuf {
        self.layout.files.join("saves")
    }

    pub fn vault(&self, prefix: &str) -> Result<Vault, Failure> {
        Ok(Vault::new(self.saves(prefix)?))
    }

    fn place(&self, saves: &Saves) -> Result<Place, Failure> {
        Ok(Place {
            prefix: self.layout.prefixes().join(check_name(&saves.prefix)?),
            game: saves.folder.clone(),
        })
    }

    pub fn stack(&self, request: &SessionRequest) -> Result<Stack, Failure> {
        let hardware = Hardware {
            gpu: request.gpu.clone(),
            ..Hardware::default()
        };
        let installed = self.store.list()?;
        let mut stack = Stack::select(&installed, &request.settings, hardware.gpu_family())?;
        local_windows_modules(self.store.root(), &request.settings, &mut stack)?;
        #[cfg(target_os = "android")]
        let stack = Stack {
            compilers: directec_cores::compilers(),
            ..stack
        };
        Ok(stack)
    }

    pub fn replace_dlss(
        &self,
        request: &SessionRequest,
        stack: &mut Stack,
    ) -> Result<Result<Option<Replacement>, Refusal>, Failure> {
        let installed = self.store.list()?;
        let libraries = &self.layout.native_libs;
        let target = match (&request.target, &request.program) {
            (
                Target::Steam {
                    app_id: Some(_), ..
                },
                Some(program),
            ) => &Target::Program {
                folder: program.folder.clone(),
                executable: program.executable.clone(),
            },
            (target, _) => target,
        };
        Ok(stack.replace_dlss(&installed, &request.settings, target, libraries))
    }

    pub fn prefix(&self, request: &SessionRequest) -> Result<PathBuf, Failure> {
        check_name(&request.fingerprint)?;
        Ok(self.layout.prefixes().join(check_name(&request.prefix)?))
    }

    fn preview(&self, request: &SessionRequest) -> Result<LaunchPlan, Failure> {
        Ok(plan(
            &self.layout,
            &self.stack(request)?,
            &request.settings,
            &self.prefix(request)?,
            &request.fingerprint,
            &request.target,
        ))
    }
}

pub fn monitor_size(settings: &Settings, panel: (i32, i32)) -> (i32, i32) {
    let length = |chosen: u32, panel: i32| {
        let full = match i64::from(chosen) {
            0 => i64::from(panel),
            chosen => chosen,
        };
        i32::try_from((full & !1).clamp(320, 7680)).unwrap_or(1920)
    };
    let width = match (settings.width, settings.height) {
        (0, lines) if lines > 0 && panel.1 > 0 => {
            let width = i64::from(panel.0) * i64::from(lines) / i64::from(panel.1);
            u32::try_from(width).unwrap_or(0)
        }
        (width, _) => width,
    };
    (length(width, panel.0), length(settings.height, panel.1))
}

#[derive(Deserialize)]
struct SteamGame {
    app: u32,
    languages: Vec<String>,
    #[serde(default)]
    after: Option<u64>,
}

#[cfg(any(target_os = "android", test))]
#[derive(Deserialize)]
struct TaskChoice {
    id: i32,
}

#[cfg(any(target_os = "android", test))]
#[derive(Deserialize)]
struct TaskThread {
    id: i32,
    thread: i32,
}

#[cfg(target_os = "android")]
#[derive(Deserialize)]
struct TaskPriority {
    id: i32,
    priority: tasks::Priority,
}

const STEAM_PREFIX: &str = "steam";
const STEAM_LANGUAGE: &str = "french";

#[derive(Deserialize)]
struct Saves {
    prefix: String,
    folder: Option<PathBuf>,
    #[serde(default)]
    id: u64,
    #[serde(default)]
    archive: PathBuf,
}

#[derive(Deserialize)]
struct Install {
    job: String,
    archive: PathBuf,
    sha256: Option<String>,
    label: Option<String>,
    kind: Option<Kind>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    struct Fixture {
        core: Core,
        directory: tempfile::TempDir,
    }

    impl Fixture {
        fn new() -> Self {
            let directory = tempfile::tempdir().unwrap();
            let files = directory.path().join("files");
            let core = Core::new(files.to_str().unwrap(), "/lib").unwrap();
            Self { core, directory }
        }

        fn call(&self, method: &str, request: Value) -> Result<Value, String> {
            let text = self.core.call(method, &request.to_string());
            let mut answer: Value = serde_json::from_str(&text).unwrap();
            match answer.get_mut("ok") {
                Some(value) => Ok(value.take()),
                None => Err(answer["error"]["code"].as_str().unwrap().to_owned()),
            }
        }

        fn archive(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
            let path = self.directory.path().join(name);
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            for (name, content) in files {
                let options = zip::write::SimpleFileOptions::default();
                zip.start_file(*name, options).unwrap();
                zip.write_all(content.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
            path
        }
    }

    #[test]
    fn a_request_nobody_read_does_not_stay() {
        let fixture = Fixture::new();
        let layout = fixture.core.layout();
        let request = steam_request(&layout.prefixes().join("steam"));
        std::fs::create_dir_all(request.parent().unwrap()).unwrap();
        std::fs::write(&request, "token").unwrap();
        forget_requests(layout, REQUEST_READ);
        assert!(request.exists());
        forget_requests(layout, Duration::ZERO);
        assert!(!request.exists());
    }

    #[test]
    fn the_doctor_works_from_the_last_session() {
        use directec_direct_doctor::{End, Journal, Playing};
        let fixture = Fixture::new();
        let logs = fixture.core.layout().logs();
        std::fs::create_dir_all(&logs).unwrap();
        let line = "err:   DxvkSubmissionQueue: Command submission failed: VK_ERROR_DEVICE_LOST";
        std::fs::write(logs.join("session.log"), line).unwrap();
        let mut journal = Journal {
            game: "0123".into(),
            started: 1,
            end: Some(End::default()),
            ..Journal::default()
        };
        journal.write(&logs).unwrap();
        let visit = json!({
            "session": {
                "target": { "type": "program", "folder": "/games/a", "executable": "a.exe" },
                "settings": { "gpu_turbo": true },
                "prefix": "a",
                "fingerprint": "0123",
                "gpu": "Adreno (TM) 840",
                "build": "android-16",
            },
            "folder": "/games/a",
            "executable": "a.exe",
            "is_32bit": false,
            "offered": { "gpu-driver": ["turnip-26.0.0-r8"] },
        });
        let found = fixture.call("doctor/consult", visit.clone()).unwrap();
        assert_eq!(found["causes"][0]["id"], "device-lost");
        assert_eq!(found["causes"][0]["origin"], "driver");
        let keys = |found: &Value| -> Vec<String> {
            let treatments = found["causes"][0]["treatments"].as_array().unwrap();
            let key = |it: &Value| it["key"].as_str().unwrap().to_owned();
            treatments.iter().map(key).collect()
        };
        assert_eq!(
            keys(&found),
            ["gpu_turbo=false", "gpu-driver=turnip-26.0.0-r8"]
        );

        let mut order = visit.clone();
        order["cause"] = "device-lost".into();
        order["treatment"] = "gpu_turbo=false".into();
        order["player"] = json!({ "gpu_turbo": true });
        order["now"] = 2.into();
        let changes = fixture.call("doctor/treat", order.clone()).unwrap();
        assert_eq!(changes, json!({ "gpu_turbo": false }));
        let undo = json!({ "id": 2, "player": changes });
        let changes = fixture.call("doctor/restore", undo.clone()).unwrap();
        assert_eq!(changes, json!({ "gpu_turbo": true }));
        assert_eq!(
            fixture.call("doctor/restore", undo),
            Err("not-found".into())
        );

        fixture.call("doctor/treat", order).unwrap();
        let verdict = json!({
            "id": 2, "has_worked": false, "gpu": "Adreno (TM) 840", "system": "android-16",
        });
        fixture.call("doctor/conclude", verdict).unwrap();
        let found = fixture.call("doctor/consult", visit.clone()).unwrap();
        assert_eq!(keys(&found), ["gpu-driver=turnip-26.0.0-r8"]);

        let caches = |fixture: &Fixture| {
            let usage = fixture.call("storage/usage", Value::Null).unwrap();
            usage["caches"].as_u64().unwrap()
        };
        assert!(caches(&fixture) > 0);
        fixture.call("storage/clear-caches", Value::Null).unwrap();
        assert_eq!(caches(&fixture), 0);

        let playing = Playing::start(&logs).unwrap();
        journal.end = None;
        let refused = fixture.call("doctor/consult", visit);
        assert_eq!(refused, Err("game-running".into()));
        drop(playing);
    }

    #[test]
    fn windows_follows_the_phone_unless_the_player_decided() {
        let phone: Phone = serde_json::from_str(
            r#"{"keyboard":"fr","language":"fr-FR","dns":["192.168.1.1","2001:db8::1"]}"#,
        )
        .unwrap();
        let mut settings = Settings::default();
        phone.complete(&mut settings);
        assert_eq!(settings.language, "fr-FR");
        assert_eq!(settings.env["DIRECTEC_DNS"], "192.168.1.1,2001:db8::1");

        settings.language = "ja-JP".into();
        settings.env.insert("DIRECTEC_DNS".into(), "9.9.9.9".into());
        phone.complete(&mut settings);
        assert_eq!(settings.language, "ja-JP");
        assert_eq!(settings.env["DIRECTEC_DNS"], "9.9.9.9");
    }

    const DXVK: &str = r#"{"type":"DXVK","versionName":"3.2.1","files":[
        {"source":"system32/d3d9.dll","target":"${system32}/d3d9.dll"}]}"#;
    const WINE: &str = r#"{"type":"Proton","versionName":"11","files":[],
        "wine":{"binPath":"bin","libPath":"lib"}}"#;

    fn session(executable: &str) -> Value {
        json!({
            "target": { "type": "program", "folder": "/games/dmc4", "executable": executable },
            "settings": { "fps_cap": 60 },
            "prefix": "dmc4",
            "fingerprint": "0123abcd",
            "gpu": "Adreno (TM) 840",
        })
    }

    #[test]
    fn the_page_file_follows_the_disks_that_are_there() {
        let disk = tempfile::tempdir().unwrap();
        for name in ["pagefile-71.sys", "pagefile-mine.sys", "photo.jpg"] {
            std::fs::write(disk.path().join(name), "x").unwrap();
        }
        let folder = disk.path().to_str().unwrap().to_owned();
        let mut settings = Settings {
            pagefile_folder: folder.clone(),
            ..Settings::default()
        };
        check_page_file(&mut settings);
        assert_eq!(settings.pagefile_folder, folder);
        assert!(!disk.path().join("pagefile-71.sys").exists());
        assert!(disk.path().join("pagefile-mine.sys").exists());
        assert!(disk.path().join("photo.jpg").exists());
        drop(disk);
        check_page_file(&mut settings);
        assert_eq!(settings.pagefile_folder, "");
    }

    #[test]
    fn the_presets_of_the_translation_are_told() {
        let presets = Fixture::new()
            .call("translation/presets", json!({}))
            .unwrap();
        let names: Vec<_> = presets
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["preset"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["extreme", "performance", "stable", "compatible"]);
        assert_eq!(presets[0]["tuning"]["fex"]["FEX_TSOENABLED"], "0");
        assert_eq!(
            presets[3]["tuning"]["box64"]["BOX64_DYNAREC_STRONGMEM"],
            "3"
        );
    }

    #[test]
    fn every_module_comes_from_the_catalogue() {
        let modules = Fixture::new().call("modules/list", json!({})).unwrap();
        let catalog = include_str!("../../../third_party/manifests/catalog.json");
        let catalog: Value = serde_json::from_str(catalog).unwrap();
        let entries = catalog["components"].as_array().unwrap();
        let modules = modules.as_array().unwrap();
        assert!(!modules.is_empty());
        for package in modules
            .iter()
            .flat_map(|m| m["packages"].as_array().unwrap())
        {
            let entry = entries.iter().find(|entry| &entry["id"] == package);
            let entry = entry.unwrap_or_else(|| panic!("{package} is not in the catalogue"));
            assert_eq!(entry["kind"], "windows-modules");
        }
    }

    #[test]
    fn components_come_and_go() {
        let f = Fixture::new();
        assert_eq!(f.call("components/list", json!({})).unwrap(), json!([]));
        let archive = f.archive(
            "dxvk.wcp",
            &[("profile.json", DXVK), ("system32/d3d9.dll", "MZ")],
        );
        let mut request = json!({ "job": "1", "archive": archive, "sha256": "00" });
        assert_eq!(
            f.call("components/install", request.clone()).unwrap_err(),
            "hash-mismatch"
        );
        request["sha256"] = Value::Null;
        let installed = f.call("components/install", request).unwrap();
        assert_eq!(installed["kind"], "dxvk");
        assert_eq!(installed["imported"], true);
        let progress = f.call("jobs/progress", json!({ "job": "1" }));
        assert_eq!(progress.unwrap(), Value::Null);

        let renaming = json!({
            "kind": "dxvk",
            "id": installed["id"],
            "label": "DXVK 3.2.1 Direct'EC-v2",
            "sha256": "0".repeat(64),
        });
        let installed = f.call("components/rename", renaming).unwrap();
        assert_eq!(installed["version"], "DXVK 3.2.1 Direct'EC-v2");

        let id = json!({ "kind": "dxvk", "id": installed["id"] });
        f.call("components/remove", id.clone()).unwrap();
        assert_eq!(
            f.call("components/remove", id).unwrap_err(),
            "not-installed"
        );
    }

    #[test]
    fn a_launch_can_be_previewed() {
        let f = Fixture::new();
        assert_eq!(
            f.call("session/preview", session("a.exe")).unwrap_err(),
            "missing-component"
        );
        let archive = f.archive(
            "wine.wcp",
            &[
                ("profile.json", WINE),
                ("bin/wineserver", ""),
                ("lib/wine/aarch64-unix/winewayland.so", ""),
            ],
        );
        f.call(
            "components/install",
            json!({ "job": "1", "archive": archive }),
        )
        .unwrap();
        let plan = f.call("session/preview", session("a.exe")).unwrap();
        assert_eq!(plan["arguments"][1], "G:\\a.exe");
        assert_eq!(plan["working_directory"], "/games/dmc4");
        let used = f.call("session/components", session("a.exe")).unwrap();
        assert_eq!(used.as_array().unwrap().len(), 1);
        assert_eq!(used[0]["kind"], "wine");
    }

    #[test]
    fn the_requests_of_the_application_are_understood() {
        let requests: Map<String, Value> = serde_json::from_str(include_str!(
            "../../../android-app/app/src/test/resources/requests.json"
        ))
        .unwrap();
        let f = Fixture::new();
        for (method, request) in requests {
            let text = request.to_string();
            let result = match method.as_str() {
                "session/start" => read::<SessionRequest>(&request["request"].to_string())
                    .and_then(|_| read::<Phone>(&request["phone"].to_string()).map(drop)),
                "tasks/threads" | "tasks/end" => {
                    read::<TaskChoice>(&text).map(|task| assert_eq!(task.id, 1))
                }
                "tasks/stack" => {
                    read::<TaskThread>(&text).map(|task| assert_eq!((task.id, task.thread), (1, 2)))
                }
                "tasks/priority" => {
                    assert!(["low", "normal", "high"]
                        .map(Value::from)
                        .contains(&request["priority"]));
                    read::<TaskChoice>(&text).map(drop)
                }
                "tasks/list" | "hardware/probe" => Ok(()),
                _ if steam::is_online(&method) => steam::understand(&method, &text),
                _ if big_picture::is_online(&method) => big_picture::understand(&method, &text),
                _ if epic::is_online(&method) => epic::understand(&method, &text),
                _ => f.core.dispatch(&method, &text).map(drop),
            };
            if let Err(failure) = result {
                let is_understood = !["bad-request", "unknown-method"].contains(&failure.code);
                assert!(is_understood, "{method}: {failure:?}");
            }
        }
    }

    #[test]
    fn names_cannot_leave_the_folder_of_directec() {
        let f = Fixture::new();
        let outside = f.directory.path().join("photos");
        std::fs::create_dir(&outside).unwrap();
        for name in ["../../photos", "", ".", "..", "a/b", "a\\b", "é"] {
            let request = json!({ "prefix": name, "fingerprint": "ok" });
            assert_eq!(
                f.call("games/forget", request).unwrap_err(),
                "bad-request",
                "{name:?}"
            );
        }
        assert!(outside.exists());
    }

    #[test]
    fn caches_are_cleared_without_touching_the_rest() {
        let f = Fixture::new();
        let files = f.directory.path().join("files");
        let usage = || f.call("storage/usage", json!({})).unwrap();
        let empty = json!({ "components": 0, "environments": 0, "saves": 0, "caches": 0 });
        assert_eq!(usage(), empty);
        for (file, size) in [
            ("components/dxvk/a/d3d11.dll", 1),
            ("prefixes/dmc4/drive_c/save.dat", 10),
            ("windows/proton-11/system.reg", 100),
            ("saves/dmc4/1/a.sav", 1_000),
            ("cache/0123/gpu/a.bin", 10_000),
            ("cache/4567/dxvk/b.bin", 10_000),
        ] {
            let path = files.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![0; size]).unwrap();
        }
        let mut expected =
            json!({ "components": 1, "environments": 110, "saves": 1_000, "caches": 20_000 });
        assert_eq!(usage(), expected);
        f.call("storage/clear-caches", json!({})).unwrap();
        expected["caches"] = json!(0);
        assert_eq!(usage(), expected);
        f.call("storage/clear-caches", json!({})).unwrap();
    }

    #[test]
    fn a_forgotten_game_leaves_nothing() {
        let f = Fixture::new();
        let files = f.directory.path().join("files");
        for file in ["prefixes/dmc4/drive_c/save.dat", "cache/0123/gpu/a.bin"] {
            let path = files.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, [0; 100]).unwrap();
        }
        let game = json!({ "prefix": "dmc4", "fingerprint": "0123" });
        let usage = f.call("games/usage", game.clone()).unwrap();
        assert_eq!(usage, json!({ "prefix": 100, "cache": 100 }));
        f.call("games/clear-cache", game.clone()).unwrap();
        let usage = f.call("games/usage", game.clone()).unwrap();
        assert_eq!(usage, json!({ "prefix": 100, "cache": 0 }));
        f.call("games/forget", game.clone()).unwrap();
        f.call("games/forget", game).unwrap();
        assert!(!files.join("prefixes/dmc4").exists());
    }

    #[test]
    fn a_forgotten_game_gets_its_folder_back() {
        let f = Fixture::new();
        let (theirs, ours) = (
            f.directory.path().join("game/a.exe"),
            f.directory.path().join("game/dxgi.dll"),
        );
        write(theirs.clone(), "game");
        write(ours.clone(), "added by DirectEC 2.7.2");
        let record = f
            .directory
            .path()
            .join("files/prefixes/dmc4/directec-upscaler.json");
        write(record, &json!([ours]).to_string());
        let game = json!({ "prefix": "dmc4", "fingerprint": "0123" });
        f.call("games/forget", game).unwrap();
        assert!(theirs.exists() && !ours.exists());
    }

    fn write(path: PathBuf, content: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn saves_survive_the_removal_of_their_game() {
        let f = Fixture::new();
        let folder = f.directory.path().join("game");
        let profile = f
            .directory
            .path()
            .join("files/prefixes/dmc4/drive_c/users/steamuser/Saved Games/a.sav");
        write(profile.clone(), "mission 9");
        write(folder.join("save/1.sav"), "slot");
        let game = json!({ "prefix": "dmc4", "fingerprint": "0123", "folder": folder });
        let kept = f.call("saves/keep", game.clone()).unwrap();
        assert_eq!(kept["files"], 2);
        assert_eq!(f.call("saves/keep", game.clone()).unwrap(), Value::Null);
        f.call("games/forget", game.clone()).unwrap();
        assert!(!profile.exists());

        let mut request = game.clone();
        request["id"] = f.call("saves/list", game.clone()).unwrap()[0]["id"].take();
        let archive = f.directory.path().join("saves.zip");
        request["archive"] = json!(archive);
        f.call("saves/export", request.clone()).unwrap();
        std::fs::create_dir_all(f.directory.path().join("files/prefixes/dmc4")).unwrap();
        f.call("saves/restore", request.clone()).unwrap();
        assert_eq!(std::fs::read_to_string(&profile).unwrap(), "mission 9");

        f.call("saves/forget", game.clone()).unwrap();
        assert_eq!(f.call("saves/list", game).unwrap(), json!([]));
        assert_eq!(
            f.call("saves/restore", request.clone()).unwrap_err(),
            "not-found"
        );
        assert_eq!(f.call("saves/import", request.clone()).unwrap()["files"], 2);
        write(archive, "hello");
        assert_eq!(
            f.call("saves/import", request).unwrap_err(),
            "bad-save-archive"
        );
    }

    #[test]
    fn a_game_of_steam_is_found_with_its_picture() {
        let f = Fixture::new();
        let status = f.call("steam/status", json!({})).unwrap();
        assert_eq!(status, json!({ "is_installed": false, "apps": [] }));
        let drive = f.directory.path().join("files/prefixes/steam/drive_c");
        let steam = drive.join("Program Files (x86)/Steam");
        write(steam.join("steam.exe"), "");
        let manifest = r#""AppState" { "appid" "329050" "name" "Devil May Cry 4 Special Edition"
            "StateFlags" "4" "installdir" "DMC4SE" "LastOwner" "76561198000000001" }"#;
        write(steam.join("steamapps/appmanifest_329050.acf"), manifest);
        let picture = steam.join("appcache/librarycache/329050/library_600x900.jpg");
        write(picture.clone(), "picture");
        let status = f.call("steam/status", json!({})).unwrap();
        assert_eq!(status["is_installed"], true);
        assert!(status["program"].as_str().unwrap().ends_with("steam.exe"));
        assert_eq!(status["apps"][0]["app"]["id"], 329_050);
        assert_eq!(status["apps"][0]["app"]["cloud"], "unknown");
        let path = |value: &Value| PathBuf::from(value.as_str().unwrap());
        assert_eq!(path(&status["apps"][0]["picture"]), picture);
        assert!(!status.to_string().contains("76561198"));

        let config = r#""InstallConfigStore" { "Software" { "Valve" { "Steam" { } } } }"#;
        write(steam.join("config/config.vdf"), config);
        f.call("steam/speed", json!({ "speed": "slow" })).unwrap();
        let config = std::fs::read_to_string(steam.join("config/config.vdf")).unwrap();
        assert!(config.contains("DownloadThrottleKbps"));
        let question = json!({ "app": 329_050, "languages": ["french"] });
        let answer = f.call("steam/achievements", question).unwrap();
        assert_eq!(answer, json!({ "changed": 0, "achievements": [] }));
        let again = json!({ "app": 329_050, "languages": [], "after": 0 });
        assert_eq!(f.call("steam/achievements", again).unwrap(), Value::Null);

        let folder = steam.join("steamapps/common/DMC4SE");
        write(folder.join("game.exe"), "not really");
        let game = json!({ "folder": folder, "executable": "game.exe", "icon": "unused" });
        let artwork = f.call("games/artwork", game.clone()).unwrap();
        assert_eq!(path(&artwork["picture"]), picture);
        assert_eq!(artwork["steam_app"], 329_050);
        assert_eq!(artwork["name"], Value::Null);
        assert_eq!(artwork["has_icon"], false);
        write(folder.join("cover.png"), "mine");
        let artwork = f.call("games/artwork", game).unwrap();
        assert_eq!(path(&artwork["picture"]), folder.join("cover.png"));
    }

    #[test]
    fn the_monitor_follows_the_panel_unless_told_otherwise() {
        let panel = (2688, 1216);
        let mut settings = Settings::default();
        assert_eq!(monitor_size(&settings, panel), (1280, 720));
        (settings.width, settings.height) = (0, 0);
        assert_eq!(monitor_size(&settings, panel), panel);
        (settings.width, settings.height) = (1280, 720);
        assert_eq!(monitor_size(&settings, panel), (1280, 720));
        settings.width = 0;
        assert_eq!(monitor_size(&settings, (2688, 1216)), (1590, 720));
        settings.height = 0;
        assert_eq!(monitor_size(&settings, (0, 0)), (320, 320));
    }

    #[test]
    fn mistakes_have_a_code() {
        let f = Fixture::new();
        let empty = json!({});
        assert_eq!(
            f.call("nonsense", empty.clone()).unwrap_err(),
            "unknown-method"
        );
        assert_eq!(f.call("games/find", empty).unwrap_err(), "bad-request");
        let absent = json!({ "path": f.directory.path().join("absent") });
        assert_eq!(
            f.call("games/find", absent.clone()).unwrap_err(),
            "not-found"
        );
        assert_eq!(f.call("games/inspect", absent).unwrap_err(), "not-found");
        let text = f.directory.path().join("text.exe");
        std::fs::write(&text, "hello").unwrap();
        let text = json!({ "path": text });
        assert_eq!(f.call("games/inspect", text).unwrap_err(), "not-a-program");
    }
}

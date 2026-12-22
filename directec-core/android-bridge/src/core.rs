// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Requests of the application, except those of a running session.

use directec_auto_profiler::{
    find_executables, inspect, GameReport, Hardware, PeError, ProfileDb, ProfileError, Settings,
};
use directec_components::{Error as ComponentError, InstallRequest, Kind, Progress, Store};
use directec_runtime::{plan, LaunchPlan, Layout, Missing, Stack, Target};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// `code` is translated by the application, `detail` is for the log.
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
            ComponentError::BadMetadata(_) | ComponentError::MissingFile(_) => "bad-package",
            ComponentError::UnsupportedKind(_) => "unsupported-component",
            ComponentError::NotInstalled(_) => "not-installed",
            ComponentError::Cancelled => "cancelled",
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

/// A launch, as asked by the application.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionRequest {
    pub target: Target,
    pub settings: Settings,
    /// Name of the Windows environment: one per game, or shared.
    pub prefix: String,
    /// Name of the caches.
    pub fingerprint: String,
    /// Name of the graphics processor.
    pub gpu: String,
}

/// An installation followed from another thread.
#[derive(Default)]
struct Job {
    stage: Mutex<&'static str>,
    bytes: AtomicU64,
    is_cancelled: AtomicBool,
}

pub struct Core {
    layout: Layout,
    store: Store,
    profiles: ProfileDb,
    jobs: Mutex<HashMap<String, Arc<Job>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read<T: DeserializeOwned>(request: &str) -> Result<T, Failure> {
    serde_json::from_str(request).map_err(|error| Failure::new("bad-request", error))
}

fn answer(value: impl Serialize) -> Result<Value, Failure> {
    serde_json::to_value(value).map_err(|error| Failure::new("internal", error))
}

/// Names become folders: nothing may lead outside of the one of DirectEC.
fn check_name(name: &str) -> Result<&str, Failure> {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || name.len() > 64 || !name.chars().all(is_plain) {
        return Err(Failure::new(
            "bad-request",
            format!("invalid name: {name:?}"),
        ));
    }
    Ok(name)
}

fn remove_folder(path: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Size of the files of a folder. Links are not followed.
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

impl Core {
    /// `files` is `Context.getFilesDir()`, `native_libs` is
    /// `ApplicationInfo.nativeLibraryDir`.
    pub fn new(files: &str, native_libs: &str) -> Result<Self, Failure> {
        let layout = Layout::new(files, native_libs);
        Ok(Self {
            store: Store::open(layout.components())?,
            profiles: ProfileDb::builtin()?,
            jobs: Mutex::default(),
            layout,
        })
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Answers `{"ok": …}` or `{"error": {"code": …, "detail": …}}`. May last as
    /// long as an installation.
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
        struct Data {
            prefix: String,
            fingerprint: String,
        }

        match method {
            "components/list" => answer(self.store.list()?),
            "components/install" => self.install(read(request)?),
            "components/remove" => {
                let ComponentId { kind, id } = read(request)?;
                answer(self.store.remove(kind, &id)?)
            }
            "jobs/progress" => {
                let JobName { job } = read(request)?;
                let job = lock(&self.jobs).get(&job).cloned();
                Ok(job.map_or(Value::Null, |job| {
                    json!({
                        "stage": *lock(&job.stage),
                        "bytes": job.bytes.load(Ordering::Relaxed),
                    })
                }))
            }
            "jobs/cancel" => {
                let JobName { job } = read(request)?;
                if let Some(job) = lock(&self.jobs).get(&job) {
                    job.is_cancelled.store(true, Ordering::Relaxed);
                }
                Ok(Value::Null)
            }
            "games/find" => {
                let Location { path } = read(request)?;
                answer(find_executables(&path)?)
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
                remove_folder(&prefix)?;
                answer(remove_folder(&cache)?)
            }
            "session/preview" => answer(self.preview(&read(request)?)?),
            #[cfg(target_os = "android")]
            "hardware/probe" => answer(crate::hardware::probe()),
            _ => Err(Failure::new("unknown-method", method)),
        }
    }

    fn install(&self, request: Install) -> Result<Value, Failure> {
        let job = Arc::new(Job::default());
        lock(&self.jobs).insert(request.job.clone(), job.clone());
        let result = self.store.install(
            &InstallRequest {
                archive: &request.archive,
                expected_sha256: request.sha256.as_deref(),
                label: request.label.as_deref(),
                kind_hint: request.kind,
            },
            &mut |progress| {
                *lock(&job.stage) = match progress {
                    Progress::Verifying => "verifying",
                    Progress::Unpacking { bytes } => {
                        job.bytes.store(bytes, Ordering::Relaxed);
                        "unpacking"
                    }
                    Progress::Finishing => "finishing",
                };
                !job.is_cancelled.load(Ordering::Relaxed)
            },
        );
        lock(&self.jobs).remove(&request.job);
        answer(result?)
    }

    pub fn stack(&self, request: &SessionRequest) -> Result<Stack, Failure> {
        let hardware = Hardware {
            gpu: request.gpu.clone(),
            ..Hardware::default()
        };
        let installed = self.store.list()?;
        Ok(Stack::select(
            &installed,
            &request.settings,
            hardware.gpu_family(),
        )?)
    }

    /// Folder of the Windows environment of a request.
    pub fn prefix(&self, request: &SessionRequest) -> Result<PathBuf, Failure> {
        check_name(&request.fingerprint)?;
        Ok(self.layout.prefixes().join(check_name(&request.prefix)?))
    }

    /// What would be run, for the curious.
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

/// Size of the monitor shown to Windows. It is stretched to the panel by the
/// display hardware, at no cost.
pub fn monitor_size(settings: &Settings, panel: (i32, i32)) -> (i32, i32) {
    let scale = i64::from(settings.render_scale.clamp(33, 200));
    let length = |chosen: u32, panel: i32| {
        let full = match i64::from(chosen) {
            0 => i64::from(panel),
            chosen => chosen,
        };
        // Video modes have even sizes.
        let scaled = (full * scale / 100) & !1;
        i32::try_from(scaled.clamp(320, 7680)).unwrap_or(1920)
    };
    (
        length(settings.width, panel.0),
        length(settings.height, panel.1),
    )
}

#[derive(Deserialize)]
struct Install {
    /// Chosen by the application to follow the progress.
    job: String,
    archive: PathBuf,
    /// Mandatory for downloads.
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
        // The job is over.
        let progress = f.call("jobs/progress", json!({ "job": "1" }));
        assert_eq!(progress.unwrap(), Value::Null);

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
                ("lib/wine/x", ""),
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
        // Twice does no harm.
        f.call("games/forget", game).unwrap();
        assert!(!files.join("prefixes/dmc4").exists());
    }

    #[test]
    fn the_monitor_follows_the_panel_unless_told_otherwise() {
        let panel = (2688, 1216);
        let mut settings = Settings::default();
        assert_eq!(monitor_size(&settings, panel), panel);
        settings.render_scale = 67;
        assert_eq!(monitor_size(&settings, panel), (1800, 814));
        settings.render_scale = 100;
        (settings.width, settings.height) = (1280, 720);
        assert_eq!(monitor_size(&settings, panel), (1280, 720));
        assert_eq!(monitor_size(&Settings::default(), (0, 0)), (320, 320));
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

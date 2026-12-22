// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Compiled shaders, kept from one session to the next.
//!
//! On a computer, the driver does it by itself. Those of phones leave it to the
//! applications, while the libraries translating Direct3D count on the driver:
//! every shader would be compiled again at each start.

use ash::vk;
use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Shaders are compiled in bursts: they are saved once a burst is over.
pub const QUIET: Duration = Duration::from_secs(5);
/// A burst is not waited for longer: games are often closed without notice.
const LONGEST: Duration = Duration::from_secs(60);

/// Length of the header Vulkan specifies for the content of a cache.
const HEADER: usize = 32;

/// A file holding the content of a `VkPipelineCache`.
pub struct Store {
    path: PathBuf,
    /// Locked as long as the file is ours, even if the game crashes.
    _lock: File,
    /// Header of the content written by this very driver.
    header: [u8; HEADER],
    /// Size of the content of the file, 0 without any.
    length: usize,
}

impl Store {
    /// Programs, drivers and simultaneous devices, of this process or not, all
    /// have their own file: nobody overwrites the work of another one.
    pub fn new(
        directory: &Path,
        program: &str,
        properties: &vk::PhysicalDeviceProperties,
    ) -> io::Result<Self> {
        fs::create_dir_all(directory)?;
        let program: String = program
            .trim()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let driver: String = properties
            .pipeline_cache_uuid
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let mut device = 1;
        let (path, lock) = loop {
            let path = directory.join(format!("{program}-{driver}-{device}.bin"));
            let lock = File::create(path.with_extension("lock"))?;
            match lock.try_lock() {
                Ok(()) => break (path, lock),
                Err(TryLockError::WouldBlock) => device += 1,
                Err(TryLockError::Error(error)) => return Err(error),
            }
        };

        let mut header = [0; HEADER];
        let fields = [
            HEADER as u32,
            vk::PipelineCacheHeaderVersion::ONE.as_raw() as u32,
            properties.vendor_id,
            properties.device_id,
        ];
        for (bytes, field) in header.as_chunks_mut().0.iter_mut().zip(fields) {
            *bytes = field.to_le_bytes();
        }
        header[16..].copy_from_slice(&properties.pipeline_cache_uuid);
        Ok(Self {
            path,
            _lock: lock,
            header,
            length: 0,
        })
    }

    /// Exists while the driver reads the content of the file.
    fn attempt(&self) -> PathBuf {
        self.path.with_extension("reading")
    }

    /// What the previous session left, empty if there is nothing usable. To be
    /// followed by [`Store::accepted`] once the driver survived it.
    pub fn read(&mut self) -> Vec<u8> {
        if self.attempt().exists() {
            // The driver crashed on this file: it would do so at every start.
            let _ = fs::remove_file(&self.path);
            let _ = fs::remove_file(self.attempt());
        }
        match fs::read(&self.path) {
            Ok(data) if data.get(4..HEADER) == Some(&self.header[4..]) => {
                let _ = File::create(self.attempt());
                self.length = data.len();
                data
            }
            _ => Vec::new(),
        }
    }

    pub fn accepted(&self) {
        let _ = fs::remove_file(self.attempt());
    }

    /// The file always is the old one or the new one, even if the phone stops.
    pub fn write(&mut self, data: &[u8]) -> io::Result<()> {
        if data.len() == self.length {
            // A cache only grows: nothing had to be compiled.
            return Ok(());
        }
        let temporary = self.path.with_extension("new");
        let mut file = File::create(&temporary)?;
        file.write_all(data)?;
        file.sync_data()?;
        fs::rename(temporary, &self.path)?;
        self.length = data.len();
        Ok(())
    }
}

#[derive(Default)]
struct Progress {
    /// Calls that may have compiled something.
    calls: u64,
    is_over: bool,
}

struct Common {
    progress: Mutex<Progress>,
    changed: Condvar,
}

impl Common {
    fn progress(&self) -> MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Saves the compiled shaders from a thread of its own.
pub struct Keeper {
    common: Arc<Common>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Keeper {
    /// `prepare` is called first in the thread, `content` whenever the shaders
    /// are to be saved.
    pub fn new(
        store: Store,
        quiet: Duration,
        prepare: impl FnOnce() + Send + 'static,
        content: impl Fn() -> Option<Vec<u8>> + Send + 'static,
    ) -> io::Result<Self> {
        let common = Arc::new(Common {
            progress: Mutex::default(),
            changed: Condvar::new(),
        });
        let thread = std::thread::Builder::new()
            .name("directec-shader".into())
            .spawn({
                let common = common.clone();
                move || {
                    prepare();
                    keep(&common, store, quiet, &content);
                }
            })?;
        Ok(Self {
            common,
            thread: Mutex::new(Some(thread)),
        })
    }

    /// To be called after each compilation.
    pub fn notice(&self) {
        self.common.progress().calls += 1;
        self.common.changed.notify_one();
    }

    /// Saves what remains. The content is not read afterwards.
    pub fn finish(&self) {
        self.common.progress().is_over = true;
        self.common.changed.notify_one();
        let mut thread = self.thread.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(thread) = thread.take() {
            let _ = thread.join();
        }
    }
}

/// Body of the thread, until the end of the device.
fn keep(common: &Common, mut store: Store, quiet: Duration, content: &dyn Fn() -> Option<Vec<u8>>) {
    let mut seen = 0;
    loop {
        let mut progress = common
            .changed
            .wait_while(common.progress(), |now| now.calls == seen && !now.is_over)
            .unwrap_or_else(PoisonError::into_inner);
        let start = Instant::now();
        while !progress.is_over && start.elapsed() < LONGEST {
            let before = progress.calls;
            progress = common
                .changed
                .wait_timeout_while(progress, quiet, |now| !now.is_over)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            if progress.calls == before {
                break;
            }
        }
        let is_over = progress.is_over;
        let is_new = progress.calls != seen;
        seen = progress.calls;
        drop(progress);
        if let Some(data) = is_new.then(content).flatten() {
            if let Err(error) = store.write(&data) {
                eprintln!("directec-vulkan: shaders not saved: {error}");
            }
        }
        if is_over {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn properties(uuid: u8) -> vk::PhysicalDeviceProperties {
        vk::PhysicalDeviceProperties {
            vendor_id: 0x5143,
            device_id: 0x4405_1401,
            pipeline_cache_uuid: [uuid; 16],
            ..Default::default()
        }
    }

    /// What a driver would write.
    fn cache(uuid: u8, shaders: &str) -> Vec<u8> {
        let mut data = Vec::new();
        for field in [32, 1, 0x5143, 0x4405_1401_u32] {
            data.extend(field.to_le_bytes());
        }
        data.extend([uuid; 16]);
        data.extend(shaders.bytes());
        data
    }

    /// Names of the files, without the empty ones that are only locked.
    fn files(directory: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| !name.ends_with(".lock"))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn shaders_come_back_at_the_next_session() {
        let directory = tempfile::tempdir().unwrap();
        let open = || Store::new(directory.path(), "DevilMayCry4.exe\n", &properties(7)).unwrap();
        let mut store = open();
        assert_eq!(store.read(), []);
        store.write(&cache(7, "water")).unwrap();
        drop(store);
        let mut store = open();
        assert_eq!(store.read(), cache(7, "water"));
        store.accepted();
        let uuid = "07".repeat(16);
        assert_eq!(
            files(directory.path()),
            [format!("DevilMayCry4_exe-{uuid}-1.bin")]
        );
    }

    #[test]
    fn the_shaders_of_another_driver_are_not_given() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::new(directory.path(), "game", &properties(7)).unwrap();
        for data in [cache(8, "water"), b"short".to_vec(), Vec::new()] {
            store.write(&data).unwrap();
            assert_eq!(store.read(), []);
        }
        // Nothing was given to the driver, which cannot have crashed on it.
        assert!(!store.attempt().exists());
    }

    #[test]
    fn a_file_that_crashed_the_driver_is_only_tried_once() {
        let directory = tempfile::tempdir().unwrap();
        let open = || Store::new(directory.path(), "game", &properties(7)).unwrap();
        let mut store = open();
        store.write(&cache(7, "poison")).unwrap();
        assert_ne!(store.read(), []);
        // The process ends here, without `accepted`.
        drop(store);
        let mut store = open();
        assert_eq!(store.read(), []);
        store.write(&cache(7, "good")).unwrap();
        assert_eq!(store.read(), cache(7, "good"));
    }

    #[test]
    fn a_session_without_new_shaders_does_not_wear_the_storage() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::new(directory.path(), "game", &properties(7)).unwrap();
        store.write(&cache(7, "sky")).unwrap();
        // Another content of the same length shows that nothing is written.
        store.write(&cache(7, "sea")).unwrap();
        assert_eq!(fs::read(&store.path).unwrap(), cache(7, "sky"));
        store.write(&cache(7, "sky, sea")).unwrap();
        assert_eq!(fs::read(&store.path).unwrap(), cache(7, "sky, sea"));
    }

    #[test]
    fn devices_alive_together_do_not_share_a_file() {
        let directory = tempfile::tempdir().unwrap();
        let open = || Store::new(directory.path(), "game", &properties(7)).unwrap();
        let (first, second) = (open(), open());
        assert_ne!(first.path, second.path);
        let path = first.path.clone();
        drop(first);
        // A device often replaces another one, and takes its shaders over.
        assert_eq!(open().path, path);
    }

    /// A driver whose cache holds `shaders`.
    fn keeper(directory: &Path, shaders: &Arc<Mutex<String>>, quiet: Duration) -> Keeper {
        let store = Store::new(directory, "game", &properties(7)).unwrap();
        let shaders = shaders.clone();
        Keeper::new(
            store,
            quiet,
            || {},
            move || Some(cache(7, &shaders.lock().unwrap())),
        )
        .unwrap()
    }

    fn saved(directory: &Path) -> Option<Vec<u8>> {
        let path = directory.join(format!("game-{}-1.bin", "07".repeat(16)));
        fs::read(path).ok()
    }

    #[test]
    fn shaders_are_saved_while_the_game_runs() {
        let directory = tempfile::tempdir().unwrap();
        let shaders = Arc::new(Mutex::new("sky".to_owned()));
        let keeper = keeper(directory.path(), &shaders, Duration::from_millis(5));
        keeper.notice();
        let start = Instant::now();
        while saved(directory.path()).is_none() {
            assert!(start.elapsed() < Duration::from_secs(20), "nothing saved");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(saved(directory.path()).unwrap(), cache(7, "sky"));
    }

    #[test]
    fn the_last_shaders_are_saved_at_the_end() {
        let directory = tempfile::tempdir().unwrap();
        let shaders = Arc::new(Mutex::new("sky".to_owned()));
        // Long enough to never save before the end.
        let keeper = keeper(directory.path(), &shaders, Duration::from_secs(3600));
        keeper.notice();
        shaders.lock().unwrap().push_str(" and sea");
        keeper.finish();
        assert_eq!(saved(directory.path()).unwrap(), cache(7, "sky and sea"));
    }

    #[test]
    fn nothing_is_written_without_new_shaders() {
        let directory = tempfile::tempdir().unwrap();
        let shaders = Arc::default();
        keeper(directory.path(), &shaders, QUIET).finish();
        assert_eq!(files(directory.path()), Vec::<String>::new());
    }
}

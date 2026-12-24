// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use super::*;
use sha1::{Digest, Sha1};
use std::collections::BTreeMap;

const PIECE: usize = 1000;

#[derive(Default)]
struct Store {
    pieces: Vec<Vec<u8>>,
    asked: Mutex<Vec<(usize, u32)>>,
    failures: u32,
    cut_after: Option<usize>,
}

impl Source<usize> for Store {
    fn fetch(&self, key: &usize, attempt: u32, _: &AtomicU64) -> Result<Vec<u8>> {
        let mut asked = self.asked.lock().unwrap();
        if self.cut_after.is_some_and(|count| asked.len() >= count) {
            return Err(Error::Refused("cut".into()));
        }
        asked.push((*key, attempt));
        if attempt < self.failures {
            return Err(Error::Network("again".into()));
        }
        Ok(self.pieces[*key].clone())
    }
}

fn sha1(bytes: &[u8]) -> [u8; 20] {
    Sha1::digest(bytes).into()
}

fn game(version: &str, files: &[(&str, Vec<u8>)]) -> (Plan<usize>, Store) {
    let mut pieces: Vec<Piece<usize>> = Vec::new();
    let mut contents: Vec<Vec<u8>> = Vec::new();
    for (file, (_, bytes)) in files.iter().enumerate() {
        let mut at = 0;
        while at < bytes.len() {
            if contents.last().is_none_or(|last| last.len() == PIECE) {
                contents.push(Vec::new());
                pieces.push(Piece {
                    key: pieces.len(),
                    bytes: 10,
                    parts: Vec::new(),
                });
            }
            let content = contents.last_mut().unwrap();
            let length = (PIECE - content.len()).min(bytes.len() - at);
            let part = &bytes[at..at + length];
            pieces.last_mut().unwrap().parts.push(Part {
                file,
                at: at as u64,
                from: content.len(),
                length,
                sum: Some(sha1(part)),
            });
            content.extend_from_slice(part);
            at += length;
        }
    }
    let plan = Plan {
        version: version.into(),
        files: files
            .iter()
            .map(|(name, bytes)| GameFile {
                name: (*name).into(),
                size: bytes.len() as u64,
                sha1: Some(sha1(bytes)),
            })
            .collect(),
        folders: vec!["Saves\\Empty".into()],
        pieces,
    };
    let store = Store {
        pieces: contents,
        ..Default::default()
    };
    (plan, store)
}

fn noise(seed: u8, length: usize) -> Vec<u8> {
    let mut value = u32::from(seed) + 1;
    let mut next = || {
        value = value.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (value >> 16) as u8
    };
    (0..length).map(|_| next()).collect()
}

struct Disk {
    root: tempfile::TempDir,
    progress: Progress,
}

impl Disk {
    fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
            progress: Progress::default(),
        }
    }

    fn folder(&self) -> PathBuf {
        self.root.path().join("game")
    }

    fn run(&self, plan: &Plan<usize>, store: &Store, is_repair: bool) -> Result<()> {
        let record = self.root.path().join("state/game.txt");
        let download = Download {
            folder: &self.folder(),
            record: &record,
            pace: Pace {
                connections: 4,
                limit: None,
            },
            is_repair,
        };
        download.run(plan, store, &self.progress)
    }

    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        fn look(root: &Path, folder: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
            for entry in fs::read_dir(folder).unwrap().flatten() {
                if entry.path().is_dir() {
                    look(root, &entry.path(), files);
                    continue;
                }
                let name = entry.path().strip_prefix(root).unwrap().to_owned();
                let name = name.to_string_lossy().replace('\\', "/");
                files.insert(name, fs::read(entry.path()).unwrap());
            }
        }
        let mut files = BTreeMap::new();
        look(&self.folder(), &self.folder(), &mut files);
        files
    }
}

fn first_version() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("game.exe", noise(1, 2300)),
        ("Data\\a.pak", noise(2, 5100)),
        ("data/b.pak", noise(3, 900)),
        ("empty.txt", Vec::new()),
    ]
}

#[test]
fn a_game_is_put_together() {
    let disk = Disk::new();
    let (plan, mut store) = game("1", &first_version());
    store.failures = 1;
    disk.run(&plan, &store, false).unwrap();
    let files = disk.files();
    let names: Vec<_> = files.keys().map(String::as_str).collect();
    assert_eq!(names, ["Data/a.pak", "Data/b.pak", "empty.txt", "game.exe"]);
    assert_eq!(files["Data/b.pak"], noise(3, 900));
    assert_eq!(files["Data/a.pak"], noise(2, 5100));
    assert!(disk.folder().join("Saves/Empty").is_dir());
    let total = plan.download_size();
    let written = || disk.progress.written.load(Ordering::Relaxed);
    assert_eq!(disk.progress.done.load(Ordering::Relaxed), total);
    assert_eq!(disk.progress.size.load(Ordering::Relaxed), 8300);
    assert_eq!(written(), 8300);

    let (_, again) = game("1", &first_version());
    disk.run(&plan, &again, false).unwrap();
    assert!(again.asked.lock().unwrap().is_empty());
    assert_eq!(written(), 8300);
}

#[test]
fn a_download_goes_on_where_it_stopped() {
    let disk = Disk::new();
    let (plan, mut store) = game("1", &first_version());
    store.cut_after = Some(3);
    let error = disk.run(&plan, &store, false).unwrap_err();
    assert!(matches!(error, Error::Refused(_)), "{error}");
    let (_, again) = game("1", &first_version());
    disk.run(&plan, &again, false).unwrap();
    assert_eq!(again.asked.lock().unwrap().len(), plan.pieces.len() - 3);
    assert_eq!(disk.files()["game.exe"], noise(1, 2300));
}

#[test]
fn an_update_only_fetches_what_changed() {
    let disk = Disk::new();
    let (plan, store) = game("1", &first_version());
    disk.run(&plan, &store, false).unwrap();
    fs::write(disk.folder().join("Data/save.dat"), "mine").unwrap();

    let mut files = first_version();
    files[1].1[4000] ^= 1;
    files.remove(2);
    let (plan, store) = game("2", &files);
    disk.run(&plan, &store, false).unwrap();
    assert_eq!(store.asked.lock().unwrap().len(), 1);
    let found = disk.files();
    assert_eq!(found["Data/a.pak"], files[1].1);
    let names: Vec<_> = found.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        ["Data/a.pak", "Data/save.dat", "empty.txt", "game.exe"]
    );
}

#[test]
fn a_damaged_file_is_repaired() {
    let disk = Disk::new();
    let (plan, store) = game("1", &first_version());
    disk.run(&plan, &store, false).unwrap();
    let damaged = disk.folder().join("game.exe");
    let mut bytes = fs::read(&damaged).unwrap();
    bytes[1500] ^= 1;
    fs::write(&damaged, bytes).unwrap();
    fs::remove_file(disk.folder().join("Data/b.pak")).unwrap();
    let (_, store) = game("1", &first_version());
    disk.run(&plan, &store, true).unwrap();
    assert_eq!(disk.files()["game.exe"], noise(1, 2300));
    assert_eq!(disk.files()["Data/b.pak"], noise(3, 900));
    assert!(store.asked.lock().unwrap().len() < plan.pieces.len());
}

#[test]
fn nothing_is_written_out_of_the_folder_of_the_game() {
    for name in [
        "../a",
        "a/../../b",
        "C:\\a",
        "/etc/a",
        "\\a",
        "a/.. /b",
        "a:b",
        "",
    ] {
        let disk = Disk::new();
        let (plan, store) = game("1", &[(name, noise(1, 10))]);
        let error = disk.run(&plan, &store, false).unwrap_err();
        assert!(matches!(error, Error::UnsafeName(_)), "{name:?}: {error}");
        assert!(disk.files().is_empty());
    }
}

#[test]
fn a_cancelled_download_stops_at_once() {
    let disk = Disk::new();
    let (plan, mut store) = game("1", &first_version());
    store.failures = ATTEMPTS;
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            disk.progress.cancel();
        });
        let start = std::time::Instant::now();
        let error = disk.run(&plan, &store, false).unwrap_err();
        assert!(matches!(error, Error::Cancelled), "{error}");
        assert!(start.elapsed() < Duration::from_secs(2));
    });
}

#[derive(Default)]
struct Silence {
    is_stopped: AtomicBool,
}

impl Source<usize> for Silence {
    fn fetch(&self, _: &usize, _: u32, _: &AtomicU64) -> Result<Vec<u8>> {
        while !self.is_stopped.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
        Err(Error::Network("closed".into()))
    }

    fn hang_up(&self) {
        self.is_stopped.store(true, Ordering::Relaxed);
    }
}

#[test]
fn a_silent_server_does_not_hold_back_the_player() {
    let disk = Disk::new();
    let (plan, _) = game("1", &first_version());
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            disk.progress.cancel();
        });
        let start = std::time::Instant::now();
        let download = Download {
            folder: &disk.folder(),
            record: &disk.root.path().join("game.txt"),
            pace: Pace {
                connections: 4,
                limit: None,
            },
            is_repair: false,
        };
        let error = (download.run(&plan, &Silence::default(), &disk.progress)).unwrap_err();
        assert!(matches!(error, Error::Cancelled), "{error}");
        assert!(start.elapsed() < Duration::from_secs(1));
    });
}

struct Straggler {
    store: Store,
    silence: Silence,
}

impl Source<usize> for Straggler {
    fn fetch(&self, key: &usize, attempt: u32, received: &AtomicU64) -> Result<Vec<u8>> {
        if (*key, attempt) == (2, 0) {
            return self.silence.fetch(key, attempt, received);
        }
        self.store.fetch(key, attempt, received)
    }

    fn hang_up(&self) {
        self.silence.hang_up();
    }
}

#[test]
fn the_last_pieces_do_not_wait_for_a_slow_server() {
    let disk = Disk::new();
    let (plan, store) = game("1", &first_version());
    let source = Straggler {
        store,
        silence: Silence::default(),
    };
    let start = Instant::now();
    let download = Download {
        folder: &disk.folder(),
        record: &disk.root.path().join("game.txt"),
        pace: Pace {
            connections: 4,
            limit: None,
        },
        is_repair: false,
    };
    download.run(&plan, &source, &disk.progress).unwrap();
    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(disk.files()["Data/a.pak"], noise(2, 5100));
    let done = disk.progress.done.load(Ordering::Relaxed);
    assert_eq!(done, plan.download_size());
    let asked = source.store.asked.lock().unwrap();
    assert_eq!(asked.iter().filter(|(key, _)| *key == 2).count(), 1);
}

#[test]
fn a_limit_is_respected() {
    let limit = Limit::new(Some(10_000));
    let start = std::time::Instant::now();
    for _ in 0..4 {
        limit.take(1000, &Progress::default()).unwrap();
    }
    let spent = start.elapsed();
    assert!(spent >= Duration::from_millis(300), "{spent:?}");
    assert!(spent < Duration::from_millis(900), "{spent:?}");
}

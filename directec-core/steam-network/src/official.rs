// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.

use crate::manifest::unlzma;
use crate::pieces::{self, Progress};
use crate::{Error, Result, Web};
use directec_steam::vdf::Table;
use directec_steam::COMPLETE;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

pub(crate) const SERVER: &str = "https://client-update.fastly.steamstatic.com";
const SERVERS: [&str; 3] = [
    SERVER,
    "https://client-update.akamai.steamstatic.com",
    "https://client-update.steamstatic.com",
];
const RECEIPT: &str = "package/directec-prepared.json";
const SYSTEM: &str = "win64";
const REALM: &str = "steamrow";
const ATTEMPTS: u32 = 5;
const PROGRAM: &str = "steam.exe";
const PROGRAM_PACKAGE: &str = "steam_win64";
const LARGEST_PROGRAM: u32 = 64 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Package {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Official {
    pub version: String,
    packages: Vec<Package>,
}

pub(crate) type Body = Box<dyn Read>;
pub(crate) type Open<'a> = &'a dyn Fn(&str, u64) -> Result<(u16, Body)>;

impl Official {
    pub fn find(web: &Web) -> Result<Self> {
        let mut last = Error::Network("Steam client".into());
        for server in SERVERS {
            match Self::find_on(web, server) {
                Ok(official) => return Ok(official),
                Err(error) => last = error,
            }
        }
        Err(last)
    }

    fn find_on(web: &Web, server: &str) -> Result<Self> {
        let (status, list) = web.get(&format!("{server}/steam_client_{SYSTEM}"))?;
        if status != 200 {
            return Err(Error::Network(format!("list of the client: {status}")));
        }
        Self::read(&String::from_utf8_lossy(&list))
    }

    fn read(list: &str) -> Result<Self> {
        let unexpected = || Error::Unexpected("list of the client".into());
        let list = Table::parse(list);
        let list = list.at(&[SYSTEM]).ok_or_else(unexpected)?;
        let packages: Option<Vec<Package>> = (list.tables())
            .map(|(_, package)| {
                let package = package.at(&[REALM]).unwrap_or(package);
                let sum = |name| Some(package.text(name)?.to_ascii_lowercase());
                let (name, size, sha256) = match package.text("zipvz") {
                    Some(name) => {
                        let size = name.rsplit_once('_')?.1.parse().ok()?;
                        (name, size, sum("sha2vz")?)
                    }
                    None => (package.text("file")?, package.number("size")?, sum("sha2")?),
                };
                let is_plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
                let is_safe = name.chars().all(is_plain) && !name.starts_with('.');
                is_safe.then(|| Package {
                    name: name.to_owned(),
                    size,
                    sha256,
                })
            })
            .collect();
        Ok(Self {
            version: list.text("version").unwrap_or_default().to_owned(),
            packages: packages
                .filter(|list| !list.is_empty())
                .ok_or_else(unexpected)?,
        })
    }

    pub fn size(&self) -> u64 {
        self.packages.iter().map(|package| package.size).sum()
    }

    pub fn download(&self, web: &Web, steam: &Path, progress: &Progress) -> Result<()> {
        let mirror = std::cell::Cell::new(0);
        let previous = std::cell::RefCell::new(String::new());
        let open = |name: &str, from| {
            let server = next_server(&mirror, &previous, name);
            Ok(web.open_file(
                &format!("{server}/{name}"),
                from,
                Some(Duration::from_secs(30)),
            )?)
        };
        let folder = steam.join("package");
        self.fetch(&open, &folder, progress, Duration::from_secs(2))?;
        self.put_program(steam)?;
        self.mark_prepared(steam)
    }

    fn mark_prepared(&self, steam: &Path) -> Result<()> {
        let files: Vec<_> = self.packages.iter().map(|p| (&p.name, p.size)).collect();
        let data =
            serde_json::to_vec(&files).map_err(|error| Error::Unexpected(error.to_string()))?;
        let temp = steam.join("package/directec-prepared.tmp");
        fs::write(&temp, data).map_err(pieces::Error::Io)?;
        fs::rename(temp, steam.join(RECEIPT)).map_err(pieces::Error::Io)?;
        Ok(())
    }

    pub fn is_prepared(steam: &Path) -> bool {
        let Ok(file) = File::open(steam.join(RECEIPT)) else {
            return false;
        };
        let Ok(files) = serde_json::from_reader::<_, Vec<(String, u64)>>(file.take(128 << 10))
        else {
            return false;
        };
        let folder = steam.join("package");
        directec_steam::program_in(steam).is_some()
            && files
                .iter()
                .any(|(name, _)| name.starts_with(PROGRAM_PACKAGE))
            && files.iter().all(|(name, size)| {
                *size > 0
                    && !name.starts_with('.')
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
                    && fs::metadata(folder.join(name))
                        .is_ok_and(|f| f.is_file() && f.len() == *size)
            })
    }

    fn put_program(&self, steam: &Path) -> Result<()> {
        let folder = steam.join("package");
        if steam.join(COMPLETE).exists() {
            return Ok(());
        }
        let is_program = |package: &&Package| package.name.starts_with(PROGRAM_PACKAGE);
        let package = (self.packages.iter().find(is_program))
            .ok_or_else(|| Error::Unexpected("client without a program".into()))?;
        let packed = fs::read(folder.join(&package.name)).map_err(pieces::Error::Io)?;
        let program = program_in(packed).map_err(Error::Unexpected)?;
        let part = steam.join("steam.exe.directec");
        fs::write(&part, program).map_err(pieces::Error::Io)?;
        let place = directec_steam::program_in(steam).unwrap_or_else(|| steam.join(PROGRAM));
        fs::rename(&part, place).map_err(pieces::Error::Io)?;
        Ok(())
    }

    fn fetch(&self, open: Open, folder: &Path, progress: &Progress, pause: Duration) -> Result<()> {
        fetch(&self.packages, open, folder, progress, pause)
    }
}

fn next_server(
    index: &std::cell::Cell<usize>,
    previous: &std::cell::RefCell<String>,
    name: &str,
) -> &'static str {
    if *previous.borrow() == name {
        index.set((index.get() + 1) % SERVERS.len());
    } else {
        name.clone_into(&mut previous.borrow_mut());
    }
    SERVERS[index.get()]
}

pub(crate) fn fetch(
    packages: &[Package],
    open: Open,
    folder: &Path,
    progress: &Progress,
    pause: Duration,
) -> Result<()> {
    fs::create_dir_all(folder).map_err(pieces::Error::Io)?;
    let total = packages.iter().map(|package| package.size).sum();
    progress.total.store(total, Ordering::Relaxed);
    let mut before = 0;
    for package in packages {
        let mut attempts = 0;
        let mut had = package.already(folder);
        loop {
            if progress.is_cancelled.load(Ordering::Relaxed) {
                return Err(pieces::Error::Cancelled.into());
            }
            let failure = match package.fetch(open, folder, before, progress) {
                Ok(()) => break,
                Err(error @ Error::Content(pieces::Error::Cancelled | pieces::Error::Io(_))) => {
                    return Err(error)
                }
                Err(error) => error,
            };
            let has = package.already(folder);
            attempts = if has > had { 1 } else { attempts + 1 };
            had = has;
            if attempts == ATTEMPTS {
                return Err(failure);
            }
            std::thread::sleep(pause);
        }
        before += package.size;
    }
    Ok(())
}

fn program_in(packed: Vec<u8>) -> std::result::Result<Vec<u8>, String> {
    let archive = if packed.starts_with(b"VZa") {
        let end = packed.len().checked_sub(6).ok_or("cut")?;
        let size = packed.get(end..end + 4).ok_or("cut")?;
        let size = u32::from_le_bytes(size.try_into().expect("four bytes"));
        if size > LARGEST_PROGRAM {
            return Err("program too large".into());
        }
        unlzma(&packed, size as usize)?
    } else {
        packed
    };
    let mut archive =
        zip::ZipArchive::new(io::Cursor::new(archive)).map_err(|error| error.to_string())?;
    let program = archive
        .by_name(PROGRAM)
        .map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    let read = program
        .take(u64::from(LARGEST_PROGRAM))
        .read_to_end(&mut bytes);
    read.map_err(|error| error.to_string())?;
    if !bytes.starts_with(b"MZ") {
        return Err("not a program".into());
    }
    Ok(bytes)
}

impl Package {
    fn part(&self) -> String {
        format!("{}.directec", self.name)
    }

    fn already(&self, folder: &Path) -> u64 {
        fs::metadata(folder.join(self.part())).map_or(0, |file| file.len())
    }

    fn fetch(&self, open: Open, folder: &Path, before: u64, progress: &Progress) -> Result<()> {
        let (whole, part) = (folder.join(&self.name), folder.join(self.part()));
        let show = |done: u64| progress.done.store(before + done, Ordering::Relaxed);
        let is_there = fs::metadata(&whole).is_ok_and(|file| file.len() == self.size);
        if is_there && self.is_right(&whole)? {
            show(self.size);
            return Ok(());
        }
        let mut done = self.already(folder);
        if done > self.size {
            done = 0;
        }
        if done < self.size {
            let (status, mut body) = open(&self.name, done)?;
            match status {
                206 => {}
                200 => done = 0,
                _ => return Err(Error::Network(format!("{}: {status}", self.name))),
            }
            let mut file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(&part)
                .map_err(pieces::Error::Io)?;
            file.set_len(done).map_err(pieces::Error::Io)?;
            io::Seek::seek(&mut file, io::SeekFrom::End(0)).map_err(pieces::Error::Io)?;
            let mut buffer = vec![0; 256 << 10];
            while done < self.size {
                if progress.is_cancelled.load(Ordering::Relaxed) {
                    return Err(pieces::Error::Cancelled.into());
                }
                let read = body
                    .read(&mut buffer)
                    .map_err(|error| Error::Network(error.to_string()))?;
                if read == 0 {
                    return Err(Error::Network(format!("{}: cut", self.name)));
                }
                let read = read.min((self.size - done) as usize);
                file.write_all(&buffer[..read]).map_err(pieces::Error::Io)?;
                done += read as u64;
                progress.received.fetch_add(read as u64, Ordering::Relaxed);
                show(done);
            }
            file.sync_all().map_err(pieces::Error::Io)?;
        }
        if !self.is_right(&part)? {
            fs::remove_file(&part).map_err(pieces::Error::Io)?;
            return Err(pieces::Error::Damaged(self.name.clone()).into());
        }
        fs::rename(&part, &whole).map_err(pieces::Error::Io)?;
        Ok(())
    }

    fn is_right(&self, path: &Path) -> Result<bool> {
        let mut sum = Sha256::new();
        let mut file = File::open(path).map_err(pieces::Error::Io)?;
        io::copy(&mut file, &mut sum).map_err(pieces::Error::Io)?;
        Ok(crate::content::hex(&sum.finalize()) == self.sha256)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn sum(bytes: &[u8]) -> String {
        crate::content::hex(&Sha256::digest(bytes))
    }

    fn list(first: &[u8], second: &[u8]) -> String {
        let (one, two) = (sum(first), sum(second));
        let size = second.len();
        format!(
            r#""win64" {{ "version" "17"
            "strings_en_all" {{ "file" "strings.zip.ab" "size" "{}" "sha2" "{one}" }}
            "steam_win64" {{
                "steamrow" {{ "file" "row.zip.cd" "size" "9" "sha2" "00" "zipvz" "row.zip.vz.ef_{size}" "sha2vz" "{two}" }}
                "steamchina" {{ "file" "china.zip" "size" "9" "sha2" "00" }}
                "file" "steam.zip.cd" "size" "9" "sha2" "00" }} }}
            "kvsign2" {{ "win64" "00" }}"#,
            first.len()
        )
    }

    #[test]
    fn a_cut_download_goes_on_where_it_was() {
        let (first, second) = (vec![1u8; 700_000], vec![2u8; 300_000]);
        let official = Official::read(&list(&first, &second)).unwrap();
        assert_eq!((&*official.version, official.size()), ("17", 1_000_000));
        let names: Vec<&str> = official
            .packages
            .iter()
            .map(|package| &*package.name)
            .collect();
        assert_eq!(names, ["strings.zip.ab", "row.zip.vz.ef_300000"]);

        let folder = tempfile::tempdir().unwrap();
        let index = std::cell::Cell::new(0);
        let previous = RefCell::new(String::new());
        assert_eq!(next_server(&index, &previous, "a"), SERVERS[0]);
        assert_eq!(next_server(&index, &previous, "a"), SERVERS[1]);
        assert_eq!(next_server(&index, &previous, "b"), SERVERS[1]);
        assert_eq!(next_server(&index, &previous, "b"), SERVERS[2]);
        assert_eq!(next_server(&index, &previous, "b"), SERVERS[0]);
        let asked = RefCell::new(Vec::new());
        let open = |name: &str, from: u64| -> Result<(u16, Body)> {
            asked.borrow_mut().push((name.to_owned(), from));
            let all = if name.starts_with("strings") {
                &first
            } else {
                &second
            };
            let rest = all[from as usize..]
                .iter()
                .copied()
                .take(400_000)
                .collect::<Vec<u8>>();
            Ok((
                if from == 0 { 200 } else { 206 },
                Box::new(io::Cursor::new(rest)),
            ))
        };
        let progress = Progress::default();
        (official.fetch(&open, folder.path(), &progress, Duration::ZERO)).unwrap();
        assert_eq!(
            fs::read(folder.path().join("strings.zip.ab")).unwrap(),
            first
        );
        assert_eq!(
            fs::read(folder.path().join("row.zip.vz.ef_300000")).unwrap(),
            second
        );
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
        assert_eq!(progress.done.load(Ordering::Relaxed), 1_000_000);
        assert_eq!(progress.received.load(Ordering::Relaxed), 1_000_000);
        let expected = [
            ("strings.zip.ab", 0),
            ("strings.zip.ab", 400_000),
            ("row.zip.vz.ef_300000", 0),
        ];
        assert!(asked
            .borrow()
            .iter()
            .map(|(name, from)| (&**name, *from))
            .eq(expected));

        asked.borrow_mut().clear();
        (official.fetch(&open, folder.path(), &progress, Duration::ZERO)).unwrap();
        assert!(asked.borrow().is_empty());
    }

    fn archive(name: &str, bytes: &[u8]) -> Vec<u8> {
        let mut archive = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        archive.start_file(name, options).unwrap();
        archive.write_all(bytes).unwrap();
        archive.finish().unwrap().into_inner()
    }

    #[test]
    fn the_first_start_uses_the_program_of_the_packages() {
        let program = [&b"MZ"[..], &[7; 5000]].concat();
        let clear = archive("steam.exe", &program);
        let packed = crate::manifest::tests::lzma(&clear);
        assert_eq!(program_in(packed.clone()).unwrap(), program);
        assert_eq!(program_in(clear).unwrap(), program);
        assert!(program_in(archive("other.exe", &program)).is_err());
        assert!(program_in(archive("steam.exe", b"text")).is_err());
        assert!(program_in(b"VZa".to_vec()).is_err());

        let steam = tempfile::tempdir().unwrap();
        let name = format!("steam_win64_steamrow.zip.vz.ab_{}", packed.len());
        let official = Official {
            version: String::new(),
            packages: vec![Package {
                name: name.clone(),
                size: packed.len() as u64,
                sha256: sum(&packed),
            }],
        };
        fs::create_dir(steam.path().join("package")).unwrap();
        fs::write(steam.path().join("package").join(name), packed).unwrap();
        let old = steam.path().join("Steam.exe");
        fs::write(&old, "MZ of 2024").unwrap();
        official.put_program(steam.path()).unwrap();
        assert_eq!(fs::read(&old).unwrap(), program);
        assert_eq!(fs::read_dir(steam.path()).unwrap().count(), 2);

        assert!(!Official::is_prepared(steam.path()));
        official.mark_prepared(steam.path()).unwrap();
        assert!(Official::is_prepared(steam.path()));
        let archive = steam
            .path()
            .join("package")
            .join(&official.packages[0].name);
        fs::write(archive, "cut").unwrap();
        assert!(!Official::is_prepared(steam.path()));
        let installed = steam.path().join("package/steam_client_win64.installed");
        fs::write(installed, "").unwrap();
        fs::write(&old, "MZ newer").unwrap();
        official.put_program(steam.path()).unwrap();
        assert_eq!(fs::read(&old).unwrap(), b"MZ newer");
    }

    #[test]
    fn a_package_that_is_not_the_announced_one_is_refused() {
        let official = Official::read(&list(&[1; 50], &[2; 50])).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let open = |_: &str, _: u64| -> Result<(u16, Body)> { Ok((200, Box::new(io::repeat(9)))) };
        let progress = Progress::default();
        let result = official.fetch(&open, folder.path(), &progress, Duration::ZERO);
        assert_eq!(result.unwrap_err().name(), "damaged-download");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);

        progress.cancel();
        let result = official.fetch(&open, folder.path(), &progress, Duration::ZERO);
        assert_eq!(result.unwrap_err().name(), "cancelled");
        for wrong in [
            "",
            "<html>",
            r#""win64" { }"#,
            r#""win64" { "a" { "file" "../x" "size" "1" "sha2" "00" } }"#,
        ] {
            assert!(Official::read(wrong).is_err(), "{wrong}");
        }
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::official::{self, Open, Package, SERVER};
use crate::pieces::{self, Progress};
use crate::{Result, Web};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const VERSION: &str = "1797911173";
const FONTS: &str = "https://store.akamai.steamstatic.com/public/shared/fonts";

const PAGES: &str = "steamui_websrc_all.zip.ef2d9d2258c018527c8541cf5729f0d65cc64e86";
const SOUNDS: &str = "steamui_websrc_sounds_all.zip.51256627daaf49eded6ff51c04f605ffb9cb408b";
const OWN: [(&str, &str); 2] = [(PAGES, "pages.zip"), (SOUNDS, "sounds.zip")];
const SYMBOLS: &str = "symbols.zip";
const ARCHIVES: [(&str, u64, &str); 2] = [
    (
        PAGES,
        43_484_619,
        "cb98bec367eb9f2974262d95b8213a6645773618ae4cf44d655f20cc6c678411",
    ),
    (
        SOUNDS,
        4_675_849,
        "21dbadf007160d8aa80d48e30be1811addcda039909db87a20a5787e5e44a23f",
    ),
];

const BUTTONS: &str = "public_all.zip.58615cf79e79660c24bd52b9a4ea7bad06df11a6";
const BUTTONS_AT: u64 = 23_494_381;
const BUTTONS_SIZE: u64 = 2_276_492;
const BUTTONS_SHA256: &str = "d8752bcc4380a35e05fd4dbaf76815d2e5272a615ac8d0c44b2012490eddc3bf";
const BUTTONS_FOLDER: &str = "controller_base/images/api/light/";

const LETTERS: [(&str, u64, &str); 9] = [
    (
        "MotivaSans-Black.ttf",
        120_816,
        "32d4c8dc451e11db315d047306feea0376fbdc3a77c0ab8f5a8ab154164734d1",
    ),
    (
        "MotivaSans-Bold.ttf",
        123_884,
        "d5692b785e18340807d75f1a969595bc8b1c408fb6fd63947775705e6d6baa66",
    ),
    (
        "MotivaSans-BoldItalic.ttf",
        134_500,
        "6f93f21bc1ecc2d1c24fa2268aafad7f9e76836bb95aa76adda9307caad51c64",
    ),
    (
        "MotivaSans-Light.ttf",
        122_660,
        "6b7a3177485c193a2e80be6269b6b12880e695a8b4349f49fccf87f9205badcc",
    ),
    (
        "MotivaSans-LightItalic.ttf",
        133_600,
        "41464efd9a32a5967b30addc21fe16cd0a35870fda56658b531a9a2434b4d829",
    ),
    (
        "MotivaSans-Medium.ttf",
        124_048,
        "045b433f94502cfa873a39e72d616c73ec1b4c567b7ee0f847f442651683791f",
    ),
    (
        "MotivaSans-Regular.ttf",
        122_684,
        "19b8db163bcc51732457efa40911b4a422f297ff3cd566467d87eab93cef0c14",
    ),
    (
        "MotivaSans-RegularItalic.ttf",
        135_500,
        "97c39175b9c8c46a5f2be987c00be2ef556421fcdada1ed3b327c50cc36cc78b",
    ),
    (
        "MotivaSans-Thin.ttf",
        118_736,
        "0adf4d5edbc82d28879fdfaaf7274ba05162ff8cbbda816d69ed52f1dae547f6",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub kind: &'static str,
    pub file: PathBuf,
    pub entry: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Interface {
    folder: PathBuf,
}

impl Interface {
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.join(VERSION),
        }
    }

    pub fn is_there(&self) -> bool {
        self.folder.join(SYMBOLS).is_file()
    }

    pub fn size() -> u64 {
        packages().iter().map(|package| package.size).sum()
    }

    pub fn download(&self, web: &Web, progress: &Progress) -> Result<()> {
        let open = |name: &str, from: u64| {
            let is_letters = LETTERS.iter().any(|(letters, ..)| *letters == name);
            let (site, from) = match name {
                _ if is_letters => (FONTS, from),
                BUTTONS => (SERVER, from + BUTTONS_AT),
                _ => (SERVER, from),
            };
            Ok(web.open(&format!("{site}/{name}"), from)?)
        };
        self.install(&open, &packages(), progress, Duration::from_secs(2))
    }

    fn install(
        &self,
        open: Open,
        packages: &[Package],
        progress: &Progress,
        pause: Duration,
    ) -> Result<()> {
        official::fetch(packages, open, &self.folder, progress, pause)?;
        let io = pieces::Error::Io;
        let damaged = |error: zip::result::ZipError| pieces::Error::Damaged(error.to_string());
        for (name, own) in OWN {
            let from = self.folder.join(name);
            if packages.iter().any(|package| package.name == name) {
                write_again(&from, &self.folder.join(own)).map_err(damaged)?;
                fs::remove_file(from).map_err(io)?;
            }
        }
        let buttons = self.folder.join(BUTTONS);
        let archive = archive_of(fs::read(&buttons).map_err(io)?).map_err(damaged)?;
        let part = self.folder.join("symbols.part");
        fs::write(&part, archive).map_err(io)?;
        fs::remove_file(buttons).map_err(io)?;
        fs::rename(part, self.folder.join(SYMBOLS)).map_err(io)?;
        self.forget_others();
        Ok(())
    }

    fn forget_others(&self) {
        let around = self
            .folder
            .parent()
            .and_then(|folder| fs::read_dir(folder).ok());
        for other in around.into_iter().flatten().flatten() {
            if other.path() != self.folder {
                let _ = fs::remove_dir_all(other.path());
            }
        }
    }

    pub fn place(&self, address: &str) -> Option<Place> {
        let (path, question) = address.split_once('?').unwrap_or((address, ""));
        let path = match path.trim_start_matches('/') {
            "" => "index.html",
            path => path,
        };
        if path == "custom_fonts/clientui.uifont" {
            let name = question.replace("ExtraBold", "Black") + ".ttf";
            let (name, ..) = LETTERS.iter().find(|(known, ..)| *known == name)?;
            return Some(Place {
                kind: "font/ttf",
                file: self.folder.join(name),
                entry: None,
            });
        }
        let kind = match path.rsplit_once('.')?.1 {
            "html" => "text/html",
            "js" => "text/javascript",
            "css" => "text/css",
            "json" => "application/json",
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "jpg" => "image/jpeg",
            "ttf" => "font/ttf",
            "wav" => "audio/wav",
            "m4a" => "audio/mp4",
            "webm" => "video/webm",
            _ => return None,
        };
        let (archive, entry) = match path.strip_prefix("steaminputglyphs/") {
            Some(name) => (SYMBOLS, format!("{BUTTONS_FOLDER}{name}")),
            None if path.starts_with("sounds/") => (OWN[1].1, format!("steamui/{path}")),
            None => (OWN[0].1, format!("steamui/{path}")),
        };
        Some(Place {
            kind,
            file: self.folder.join(archive),
            entry: Some(entry),
        })
    }
}

fn packages() -> Vec<Package> {
    let buttons = (BUTTONS, BUTTONS_SIZE, BUTTONS_SHA256);
    let all = ARCHIVES.iter().chain(&LETTERS).chain([&buttons]);
    all.map(|(name, size, sha256)| Package {
        name: (*name).into(),
        size: *size,
        sha256: (*sha256).into(),
    })
    .collect()
}

fn write_again(from: &Path, to: &Path) -> zip::result::ZipResult<()> {
    let mut from = zip::ZipArchive::new(io::BufReader::new(fs::File::open(from)?))?;
    let mut own = zip::ZipWriter::new(io::BufWriter::new(fs::File::create(to)?));
    for at in 0..from.len() {
        let file = from.by_index_raw(at)?;
        if file.is_file() {
            own.raw_copy_file(file)?;
        }
    }
    own.finish()?.flush()?;
    Ok(())
}

fn archive_of(mut files: Vec<u8>) -> zip::result::ZipResult<Vec<u8>> {
    files.extend(b"PK\x01\x02");
    files.extend([0; 60]);
    let mut from = io::Cursor::new(files);
    let mut to = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    while let Some(mut file) = zip::read::read_zipfile_from_stream(&mut from)? {
        if file.is_file() {
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            to.start_file(file.name().to_owned(), options)?;
            let mut content = Vec::new();
            file.read_to_end(&mut content)?;
            to.write_all(&content)?;
        }
    }
    Ok(to.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn sum(bytes: &[u8]) -> String {
        crate::content::hex(&Sha256::digest(bytes))
    }

    fn archive(files: &[(&str, &[u8])]) -> (Vec<u8>, usize) {
        let mut archive = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, content) in files {
            let options = zip::write::SimpleFileOptions::default();
            archive.start_file(*name, options).unwrap();
            archive.write_all(content).unwrap();
        }
        let bytes = archive.finish().unwrap().into_inner();
        let list = bytes
            .windows(4)
            .position(|four| four == b"PK\x01\x02")
            .unwrap();
        (bytes, list)
    }

    fn read(place: &Place) -> Vec<u8> {
        let mut archive = zip::ZipArchive::new(fs::File::open(&place.file).unwrap()).unwrap();
        let mut content = Vec::new();
        let mut entry = archive.by_name(place.entry.as_deref().unwrap()).unwrap();
        entry.read_to_end(&mut content).unwrap();
        content
    }

    #[test]
    fn the_pages_are_ready_once_everything_is_right() {
        let (pages, _) = archive(&[("steamui/index.html", b"<html>")]);
        let pages = [&b"unknown bytes"[..], &pages].concat();
        let (buttons, end) = archive(&[(&format!("{BUTTONS_FOLDER}a.svg"), b"<svg>"), ("b", b"2")]);
        let buttons = &buttons[..end];
        let packages = [(PAGES, &pages[..]), (BUTTONS, buttons)].map(|(name, bytes)| Package {
            name: name.into(),
            size: bytes.len() as u64,
            sha256: sum(bytes),
        });
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("former")).unwrap();
        let interface = Interface::new(folder.path());
        let answers = |name: &str| {
            if name == BUTTONS {
                buttons.to_vec()
            } else {
                pages.clone()
            }
        };
        let progress = Progress::default();
        let run = |open: Open| interface.install(open, &packages, &progress, Duration::ZERO);

        let wrong = |name: &str, _: u64| -> Result<(u16, official::Body)> {
            Ok((
                200,
                Box::new(io::Cursor::new(
                    answers(name).iter().map(|byte| !byte).collect::<Vec<u8>>(),
                )),
            ))
        };
        assert_eq!(run(&wrong).unwrap_err().name(), "damaged-download");
        assert!(!interface.is_there());

        let right = |name: &str, _: u64| -> Result<(u16, official::Body)> {
            Ok((200, Box::new(io::Cursor::new(answers(name)))))
        };
        run(&right).unwrap();
        assert!(interface.is_there());
        assert_eq!(
            read(&interface.place("/index.html?LANGUAGE=french").unwrap()),
            b"<html>"
        );
        assert_eq!(
            read(&interface.place("/steaminputglyphs/a.svg").unwrap()),
            b"<svg>"
        );
        let own = fs::read(interface.folder.join("pages.zip")).unwrap();
        assert!(own.starts_with(b"PK\x03\x04"));
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
        assert_eq!(fs::read_dir(&interface.folder).unwrap().count(), 2);
    }

    #[test]
    fn each_address_has_its_place() {
        let interface = Interface::new(Path::new("x"));
        let place = |address: &str| interface.place(address);
        let page = place("/chunk~a.js?contenthash=b").unwrap();
        assert_eq!(
            (page.kind, page.entry.as_deref()),
            ("text/javascript", Some("steamui/chunk~a.js"))
        );
        assert!(page.file.ends_with("pages.zip"));
        assert!(place("/sounds/a.wav").unwrap().file.ends_with("sounds.zip"));
        let letters = place("/custom_fonts/clientui.uifont?MotivaSans-ExtraBold").unwrap();
        assert!(letters.file.ends_with("MotivaSans-Black.ttf"));
        for wrong in ["/custom_fonts/clientui.uifont?../../a", "/a", "/a.exe"] {
            assert_eq!(place(wrong), None, "{wrong}");
        }
        assert_eq!(Interface::size(), 51_573_388);
    }
}

// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const LOG: &str = "logs/webhelper.txt";
const CONSOLE: &str = "name:SP BPM_uid";
const DESKTOP: &str = "name:SP Desktop_uid";

pub(crate) struct BigPicture {
    log: PathBuf,
    read: u64,
    rest: Vec<u8>,
    is_open: bool,
    is_left: bool,
}

impl BigPicture {
    pub(crate) fn new(folder: &Path) -> Self {
        let log = folder.join(LOG);
        Self {
            read: std::fs::metadata(&log).map_or(0, |log| log.len()),
            log,
            rest: Vec::new(),
            is_open: false,
            is_left: false,
        }
    }

    pub(crate) fn is_left(&mut self) -> bool {
        let _ = self.read_on();
        self.is_left
    }

    fn read_on(&mut self) -> std::io::Result<()> {
        let length = std::fs::metadata(&self.log)?.len();
        if length == self.read {
            return Ok(());
        }
        if length < self.read {
            self.read = 0;
            self.rest.clear();
        }
        let mut file = File::open(&self.log)?;
        file.seek(SeekFrom::Start(self.read))?;
        self.read += file.take(length - self.read).read_to_end(&mut self.rest)? as u64;
        let end = self.rest.iter().rposition(|&byte| byte == b'\n');
        let lines: Vec<u8> = self.rest.drain(..end.map_or(0, |end| end + 1)).collect();
        for line in String::from_utf8_lossy(&lines).lines() {
            if line.contains(CONSOLE) {
                (self.is_open, self.is_left) = (true, false);
            } else if line.contains(DESKTOP) {
                self.is_left = self.is_open;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const OPENED: &str = "[2026-12-24 19:37:37] SP Shared JS Context: CreatingPopup name:SP BPM_uid0 browser:65536 parent:0\r\n";
    const LEFT: &str = "[2026-12-24 20:04:27] SP Shared JS Context: CreatingPopup name:SP Desktop_uid0 browser:65536 parent:0\r\n";

    #[test]
    fn leaving_is_seen_once_big_picture_was_there() {
        let root = tempfile::tempdir().unwrap();
        let log = root.path().join(LOG);
        assert!(!BigPicture::new(root.path()).is_left());
        std::fs::create_dir_all(log.parent().unwrap()).unwrap();
        std::fs::write(&log, [OPENED, LEFT].concat()).unwrap();
        let write = |text: &str| {
            let mut file = File::options().append(true).open(&log).unwrap();
            file.write_all(text.as_bytes()).unwrap();
        };
        let mut watched = BigPicture::new(root.path());
        assert!(!watched.is_left());
        write(LEFT);
        assert!(!watched.is_left());
        write(OPENED);
        write("[2026-12-24 19:39:44] MainMenu_uid2: WasHidden 0: (0, 0) 430x1218\r\n");
        assert!(!watched.is_left());
        let (start, end) = LEFT.split_at(70);
        write(start);
        assert!(!watched.is_left());
        write(end);
        assert!(watched.is_left());
        write(OPENED);
        assert!(!watched.is_left());
        std::fs::write(&log, LEFT).unwrap();
        assert!(watched.is_left());
    }
}

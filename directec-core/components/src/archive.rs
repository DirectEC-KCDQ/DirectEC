// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Safe extraction of tar.zst, tar.xz, tar.gz, tar, ZIP and 7z archives.
//!
//! Checks applied to every entry:
//! - the path is relative and stays inside the destination;
//! - symbolic links resolve inside the destination, and nothing is ever written
//!   *through* a link;
//! - devices, FIFOs and hard links to outside files are refused;
//! - entry count and total unpacked size are bounded.

use crate::{Error, Result};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Component as PathPart, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    TarZstd,
    TarXz,
    TarGzip,
    Tar,
    Zip,
    SevenZip,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_entries: usize,
    pub max_unpacked: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_entries: 60_000,
            max_unpacked: 6 << 30,
        }
    }
}

const COPY_CHUNK: usize = 256 * 1024;

impl Format {
    pub fn detect(file: &mut File) -> Result<Self> {
        let mut head = [0u8; 262];
        let mut len = 0;
        while len < head.len() {
            match file.read(&mut head[len..])? {
                0 => break,
                n => len += n,
            }
        }
        file.seek(SeekFrom::Start(0))?;
        let head = &head[..len];
        if head.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
            Ok(Self::TarZstd)
        } else if head.starts_with(&[0xFD, b'7', b'z', b'X', b'Z', 0]) {
            Ok(Self::TarXz)
        } else if head.starts_with(&[0x1F, 0x8B]) {
            Ok(Self::TarGzip)
        } else if head.starts_with(b"PK\x03\x04") {
            Ok(Self::Zip)
        } else if head.starts_with(&[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C]) {
            Ok(Self::SevenZip)
        } else if head.len() >= 262 && &head[257..262] == b"ustar" {
            Ok(Self::Tar)
        } else {
            Err(Error::UnknownFormat)
        }
    }
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; COPY_CHUNK];
    loop {
        match file.read(&mut buffer)? {
            0 => break,
            n => hasher.update(&buffer[..n]),
        }
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Unpacks `archive` into `destination`, which must exist and be empty.
///
/// `on_bytes` receives the running total of unpacked bytes and returns `false`
/// to cancel.
pub fn extract(
    archive: &Path,
    destination: &Path,
    limits: Limits,
    on_bytes: &mut dyn FnMut(u64) -> bool,
) -> Result<()> {
    extract_mapped(
        archive,
        destination,
        limits,
        &|path| Some(path.to_path_buf()),
        on_bytes,
    )
}

/// Same as [`extract`], with entries renamed or skipped by `map`.
///
/// `map` receives an already normalised relative path. Its result is checked
/// again, so a careless mapping cannot weaken the guarantees of this module.
pub fn extract_mapped(
    archive: &Path,
    destination: &Path,
    limits: Limits,
    map: &dyn Fn(&Path) -> Option<PathBuf>,
    on_bytes: &mut dyn FnMut(u64) -> bool,
) -> Result<()> {
    let mut file = File::open(archive)?;
    let format = Format::detect(&mut file)?;
    let mut writer = Writer {
        root: destination.to_path_buf(),
        limits,
        entries: 0,
        unpacked: 0,
        links: BTreeSet::new(),
        map,
        on_bytes,
        buffer: vec![0u8; COPY_CHUNK],
    };
    let file = BufReader::with_capacity(COPY_CHUNK, file);
    match format {
        Format::Tar => writer.tar(file),
        Format::TarXz => writer.tar(lzma_rust2::XzReader::new(file, true)),
        Format::TarGzip => writer.tar(flate2::bufread::MultiGzDecoder::new(file)),
        Format::TarZstd => writer.tar(
            ruzstd::decoding::StreamingDecoder::new(file)
                .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?,
        ),
        Format::Zip => writer.zip(file),
        Format::SevenZip => writer.seven_zip(file),
    }
}

struct Writer<'a> {
    root: PathBuf,
    limits: Limits,
    entries: usize,
    unpacked: u64,
    /// Links created so far, relative to the root.
    links: BTreeSet<PathBuf>,
    map: &'a dyn Fn(&Path) -> Option<PathBuf>,
    on_bytes: &'a mut dyn FnMut(u64) -> bool,
    buffer: Vec<u8>,
}

/// Checks a name exactly as stored in an archive, where a backslash is never a
/// legitimate separator.
fn entry_path(raw: &Path) -> Result<Option<PathBuf>> {
    if raw.to_string_lossy().contains(['\\', '\0']) {
        return Err(Error::UnsafePath(raw.display().to_string()));
    }
    relative_path(raw)
}

/// Lexically normalises a path. `None` means the archive root itself.
fn relative_path(raw: &Path) -> Result<Option<PathBuf>> {
    let unsafe_path = || Error::UnsafePath(raw.display().to_string());
    let mut clean = PathBuf::new();
    for part in raw.components() {
        match part {
            PathPart::Normal(name) => clean.push(name),
            PathPart::CurDir => {}
            PathPart::ParentDir | PathPart::RootDir | PathPart::Prefix(_) => {
                return Err(unsafe_path())
            }
        }
    }
    Ok((!clean.as_os_str().is_empty()).then_some(clean))
}

/// Resolves a link target lexically, relative to the link's own directory.
fn link_stays_inside(link: &Path, target: &Path) -> bool {
    let mut depth = link.components().count() as i64 - 1;
    for part in target.components() {
        match part {
            PathPart::Normal(_) => depth += 1,
            PathPart::CurDir => {}
            PathPart::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            PathPart::RootDir | PathPart::Prefix(_) => return false,
        }
    }
    !target.as_os_str().is_empty()
}

impl Writer<'_> {
    /// Destination chosen by the caller, `None` to skip the entry.
    fn mapped(&self, raw: &Path) -> Result<Option<PathBuf>> {
        match entry_path(raw)?.and_then(|clean| (self.map)(&clean)) {
            // Host separators are expected here: the raw name was checked above.
            Some(path) => relative_path(&path),
            None => Ok(None),
        }
    }

    fn count_entry(&mut self) -> Result<()> {
        self.entries += 1;
        if self.entries > self.limits.max_entries {
            return Err(Error::TooLarge("entry count"));
        }
        Ok(())
    }

    /// Absolute destination, after checking that no parent is a link.
    fn resolve(&self, relative: &Path) -> Result<PathBuf> {
        if relative
            .ancestors()
            .any(|ancestor| self.links.contains(ancestor))
        {
            return Err(Error::UnsafePath(relative.display().to_string()));
        }
        Ok(self.root.join(relative))
    }

    fn write_file(&mut self, relative: &Path, reader: &mut dyn Read, exec: bool) -> Result<()> {
        let path = self.resolve(relative)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&path)?;
        loop {
            let n = reader.read(&mut self.buffer)?;
            if n == 0 {
                break;
            }
            self.unpacked += n as u64;
            if self.unpacked > self.limits.max_unpacked {
                return Err(Error::TooLarge("unpacked size"));
            }
            out.write_all(&self.buffer[..n])?;
            if !(self.on_bytes)(self.unpacked) {
                return Err(Error::Cancelled);
            }
        }
        set_mode(&path, exec)
    }

    fn tar(&mut self, reader: impl Read) -> Result<()> {
        let mut archive = tar::Archive::new(reader);
        for entry in archive.entries()? {
            let mut entry = entry?;
            self.count_entry()?;
            let raw = entry.path()?.into_owned();
            let Some(relative) = self.mapped(&raw)? else {
                continue;
            };
            match entry.header().entry_type() {
                tar::EntryType::Directory => fs::create_dir_all(self.resolve(&relative)?)?,
                tar::EntryType::Regular | tar::EntryType::Continuous => {
                    let exec = entry.header().mode().unwrap_or(0) & 0o111 != 0;
                    self.write_file(&relative, &mut entry, exec)?;
                }
                tar::EntryType::Symlink => {
                    let target = entry
                        .link_name()?
                        .ok_or_else(|| Error::UnsafePath(raw.display().to_string()))?
                        .into_owned();
                    self.symlink(&relative, &target)?;
                }
                tar::EntryType::Link => {
                    let target = entry
                        .link_name()?
                        .ok_or_else(|| Error::UnsafePath(raw.display().to_string()))?
                        .into_owned();
                    let source = self
                        .mapped(&target)?
                        .ok_or_else(|| Error::UnsafePath(target.display().to_string()))?;
                    let source = self.resolve(&source)?;
                    let path = self.resolve(&relative)?;
                    if let Some(parent) = path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::copy(source, path)?;
                }
                tar::EntryType::XGlobalHeader => {}
                _ => return Err(Error::UnsafePath(raw.display().to_string())),
            }
        }
        Ok(())
    }

    fn zip(&mut self, reader: impl Read + Seek) -> Result<()> {
        let to_io = |e: zip::result::ZipError| Error::Io(std::io::Error::other(e.to_string()));
        let mut archive = zip::ZipArchive::new(reader).map_err(to_io)?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(to_io)?;
            self.count_entry()?;
            let Some(relative) = self.mapped(Path::new(entry.name()))? else {
                continue;
            };
            if entry.is_symlink() {
                // No driver or component package needs links inside a ZIP.
                return Err(Error::UnsafePath(entry.name().to_owned()));
            }
            if entry.is_dir() {
                fs::create_dir_all(self.resolve(&relative)?)?;
            } else {
                let exec = entry.unix_mode().unwrap_or(0) & 0o111 != 0;
                self.write_file(&relative, &mut entry, exec)?;
            }
        }
        Ok(())
    }

    fn seven_zip(&mut self, reader: impl Read + Seek) -> Result<()> {
        let to_io = |e: sevenz_rust2::Error| Error::Io(std::io::Error::other(e.to_string()));
        let password = sevenz_rust2::Password::empty();
        let mut archive = sevenz_rust2::ArchiveReader::new(reader, password).map_err(to_io)?;
        // Our own errors go through a library that only knows its own.
        let mut failure = None;
        let result = archive.for_each_entries(|entry, content| {
            self.seven_zip_entry(entry, content).map_err(|error| {
                failure = Some(error);
                // Only an error ends the reading: `false` goes on with the next block.
                sevenz_rust2::Error::Io(std::io::ErrorKind::Interrupted.into(), "".into())
            })?;
            Ok(true)
        });
        match failure {
            Some(error) => Err(error),
            None => result.map_err(to_io),
        }
    }

    fn seven_zip_entry(
        &mut self,
        entry: &sevenz_rust2::ArchiveEntry,
        content: &mut dyn Read,
    ) -> Result<()> {
        self.count_entry()?;
        // Attributes of Unix are in the upper half: a link holds its target as content.
        const LINK: u32 = 0o120_000;
        if (entry.windows_attributes >> 16) & 0o170_000 == LINK {
            return Err(Error::UnsafePath(entry.name.clone()));
        }
        // The files of an archive share their stream: one that is skipped is read as well.
        let Some(relative) = self.mapped(Path::new(&entry.name))? else {
            std::io::copy(content, &mut std::io::sink())?;
            return Ok(());
        };
        if entry.is_directory {
            fs::create_dir_all(self.resolve(&relative)?)?;
            return Ok(());
        }
        self.write_file(&relative, content, false)
    }

    fn symlink(&mut self, relative: &Path, target: &Path) -> Result<()> {
        if !link_stays_inside(relative, target) {
            return Err(Error::UnsafePath(format!(
                "{} -> {}",
                relative.display(),
                target.display()
            )));
        }
        let path = self.resolve(relative)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        create_symlink(target, &path)?;
        self.links.insert(relative.to_path_buf());
        Ok(())
    }
}

#[cfg(unix)]
fn create_symlink(target: &Path, link: &Path) -> Result<()> {
    if fs::symlink_metadata(link).is_ok() {
        fs::remove_file(link)?;
    }
    Ok(std::os::unix::fs::symlink(target, link)?)
}

/// Links are only meaningful on the device; the development host records them
/// as small text files so that tests can inspect the result.
#[cfg(not(unix))]
fn create_symlink(target: &Path, link: &Path) -> Result<()> {
    Ok(fs::write(link, target.to_string_lossy().as_bytes())?)
}

#[cfg(unix)]
fn set_mode(path: &Path, exec: bool) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if exec { 0o755 } else { 0o644 };
    Ok(fs::set_permissions(path, fs::Permissions::from_mode(mode))?)
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _exec: bool) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tar_with(entries: &[(&str, tar::EntryType, &str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (name, kind, link, data) in entries {
            let mut header = tar::Header::new_ustar();
            // Written raw: `Builder` refuses the hostile names we need.
            header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            header.as_old_mut().linkname[..link.len()].copy_from_slice(link.as_bytes());
            header.set_entry_type(*kind);
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append(&header, *data).unwrap();
        }
        builder.into_inner().unwrap()
    }

    fn unpack(bytes: &[u8], limits: Limits) -> (tempfile::TempDir, Result<()>) {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.tar");
        fs::write(&archive, bytes).unwrap();
        let out = dir.path().join("out");
        fs::create_dir(&out).unwrap();
        let result = extract(&archive, &out, limits, &mut |_| true);
        (dir, result)
    }

    use tar::EntryType::{Fifo, Regular, Symlink};

    #[test]
    fn regular_files_and_inner_links_are_extracted() {
        let tar = tar_with(&[
            ("./lib/wine/wine", Regular, "", b"elf"),
            ("bin/wine", Symlink, "../lib/wine/wine", b""),
        ]);
        let (dir, result) = unpack(&tar, Limits::default());
        result.unwrap();
        assert_eq!(
            fs::read(dir.path().join("out/lib/wine/wine")).unwrap(),
            b"elf"
        );
        assert!(fs::symlink_metadata(dir.path().join("out/bin/wine")).is_ok());
    }

    #[test]
    fn paths_leaving_the_destination_are_refused() {
        for name in ["../evil", "/etc/evil", "a/../../evil", "a\\..\\evil"] {
            let (dir, result) = unpack(&tar_with(&[(name, Regular, "", b"x")]), Limits::default());
            assert!(matches!(result, Err(Error::UnsafePath(_))), "{name}");
            assert!(!dir.path().join("evil").exists());
        }
    }

    #[test]
    fn links_leaving_the_destination_are_refused() {
        for target in ["/data", "../../x", "../..", ""] {
            let (_dir, result) = unpack(
                &tar_with(&[("d/l", Symlink, target, b"")]),
                Limits::default(),
            );
            assert!(matches!(result, Err(Error::UnsafePath(_))), "{target:?}");
        }
    }

    #[test]
    fn nothing_is_written_through_a_link() {
        let tar = tar_with(&[
            ("real/file", Regular, "", b"ok"),
            ("alias", Symlink, "real", b""),
            ("alias/file", Regular, "", b"overwritten"),
        ]);
        let (dir, result) = unpack(&tar, Limits::default());
        assert!(matches!(result, Err(Error::UnsafePath(_))));
        assert_eq!(fs::read(dir.path().join("out/real/file")).unwrap(), b"ok");
    }

    #[test]
    fn special_files_are_refused() {
        let (_dir, result) = unpack(&tar_with(&[("pipe", Fifo, "", b"")]), Limits::default());
        assert!(matches!(result, Err(Error::UnsafePath(_))));
    }

    /// Written with `sevenz_rust2`, whose reader is the only part DirectEC contains.
    fn seven_zip_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer =
            sevenz_rust2::ArchiveWriter::new(std::io::Cursor::new(Vec::new())).unwrap();
        for (name, content) in entries {
            let entry = sevenz_rust2::ArchiveEntry::new_file(name);
            writer.push_archive_entry(entry, Some(*content)).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn a_7z_archive_gets_the_same_checks() {
        let good = seven_zip_with(&[
            ("a.dll", b"one"),
            ("Licenses/b.txt", b"two"),
            ("empty", b""),
        ]);
        let (dir, result) = unpack(&good, Limits::default());
        result.unwrap();
        let read = |name: &str| fs::read(dir.path().join("out").join(name)).unwrap();
        assert_eq!(
            (read("a.dll"), read("Licenses/b.txt")),
            (b"one".into(), b"two".into())
        );
        assert_eq!(read("empty"), b"");

        // The first of the two blocks fails: the second one must not hide it.
        let bad = seven_zip_with(&[("../evil", b"x"), ("fine", b"y")]);
        let (dir, result) = unpack(&bad, Limits::default());
        assert!(matches!(result, Err(Error::UnsafePath(_))));
        assert!(!dir.path().join("evil").exists());
        let limits = Limits {
            max_unpacked: 4,
            ..Limits::default()
        };
        assert!(matches!(unpack(&good, limits).1, Err(Error::TooLarge(_))));
    }

    #[test]
    fn limits_stop_archive_bombs() {
        let big = vec![0u8; 4096];
        let tar = tar_with(&[("a", Regular, "", &big), ("b", Regular, "", &big)]);
        let small = Limits {
            max_entries: 10,
            max_unpacked: 5000,
        };
        assert!(matches!(unpack(&tar, small).1, Err(Error::TooLarge(_))));
        let few = Limits {
            max_entries: 1,
            max_unpacked: 1 << 20,
        };
        assert!(matches!(unpack(&tar, few).1, Err(Error::TooLarge(_))));
    }

    #[test]
    fn a_mapping_renames_and_skips_but_cannot_escape() {
        let tar = tar_with(&[
            (".wine/user.reg", Regular, "", b"reg"),
            (".wine/dosdevices/z:", Symlink, "/data/elsewhere", b""),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.tar");
        fs::write(&archive, tar).unwrap();
        let out = dir.path().join("out");
        fs::create_dir(&out).unwrap();
        let strip = |path: &Path| {
            let inner = path.strip_prefix(".wine").ok()?;
            (!inner.starts_with("dosdevices")).then(|| inner.to_path_buf())
        };
        extract_mapped(&archive, &out, Limits::default(), &strip, &mut |_| true).unwrap();
        assert_eq!(fs::read(out.join("user.reg")).unwrap(), b"reg");
        assert!(!out.join("dosdevices").exists());

        let escape = |_: &Path| Some(PathBuf::from("../outside"));
        assert!(matches!(
            extract_mapped(&archive, &out, Limits::default(), &escape, &mut |_| true),
            Err(Error::UnsafePath(_))
        ));
    }

    #[test]
    fn garbage_is_not_an_archive() {
        assert!(matches!(
            unpack(b"definitely not an archive", Limits::default()).1,
            Err(Error::UnknownFormat)
        ));
    }
}

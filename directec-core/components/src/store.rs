// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use crate::archive::{extract, sha256_file, Limits};
use crate::{authors, modules, Error, Kind, PackageInfo, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const RECEIPT: &str = "directec.json";
const STAGING: &str = ".staging";
/// Name given to a driver that comes without a package.
const BARE_DRIVER: &str = "vulkan.so";

/// An installed component, as described by its receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    #[serde(flatten)]
    pub info: PackageInfo,
    /// Digest of the archive it was installed from.
    pub sha256: String,
    pub unpacked_bytes: u64,
    /// Imported by the player, as opposed to pinned by a DirectEC manifest.
    pub imported: bool,
    #[serde(skip)]
    pub path: PathBuf,
}

pub struct InstallRequest<'a> {
    pub archive: &'a Path,
    /// Mandatory for downloads, `None` for files picked by the player.
    pub expected_sha256: Option<&'a str>,
    /// Overrides the version found in the package.
    pub label: Option<&'a str>,
    /// Kind to assume when the archive carries no metadata at all.
    pub kind_hint: Option<Kind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Verifying,
    Unpacking { bytes: u64 },
    Finishing,
}

pub struct Store {
    root: PathBuf,
    limits: Limits,
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        // Leftovers of an interrupted installation.
        let staging = root.join(STAGING);
        if staging.exists() {
            fs::remove_dir_all(&staging)?;
        }
        Ok(Self {
            root,
            limits: Limits::default(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Verifies, unpacks and registers an archive. `progress` returns `false`
    /// to cancel; nothing is left behind in that case.
    pub fn install(
        &self,
        request: &InstallRequest<'_>,
        progress: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<Component> {
        if !progress(Progress::Verifying) {
            return Err(Error::Cancelled);
        }
        let sha256 = sha256_file(request.archive)?;
        if let Some(expected) = request.expected_sha256 {
            if !expected.eq_ignore_ascii_case(&sha256) {
                return Err(Error::HashMismatch {
                    expected: expected.to_owned(),
                    actual: sha256,
                });
            }
        }

        let staging = self.root.join(STAGING).join(&sha256[..16]);
        if staging.exists() {
            fs::remove_dir_all(&staging)?;
        }
        fs::create_dir_all(&staging)?;
        let result = self.unpack_and_register(request, &sha256, &staging, progress);
        if staging.exists() {
            // Only present on failure: success renames it away.
            fs::remove_dir_all(&staging)?;
        }
        result
    }

    fn unpack_and_register(
        &self,
        request: &InstallRequest<'_>,
        sha256: &str,
        staging: &Path,
        progress: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<Component> {
        let mut unpacked = 0;
        let mut reported = 0;
        let mut on_bytes = |bytes| {
            unpacked = bytes;
            // One callback per 4 MiB is plenty for a progress bar.
            if bytes - reported >= 4 << 20 {
                reported = bytes;
                progress(Progress::Unpacking { bytes })
            } else {
                true
            }
        };
        let info = match magic(request.archive)? {
            [0x7F, b'E', b'L', b'F'] => {
                unpacked = fs::copy(request.archive, staging.join(BARE_DRIVER))?;
                Some(bare_driver(&staging.join(BARE_DRIVER), sha256)?)
            }
            [b'M', b'Z', ..] => {
                let info = modules::unpack(request.archive, staging, self.limits, &mut on_bytes)?;
                // Most of what was read is not kept.
                unpacked = info.files.iter().try_fold(0, |sum, file| {
                    fs::metadata(staging.join(&file.source)).map(|m| sum + m.len())
                })?;
                Some(info)
            }
            _ => {
                extract(request.archive, staging, self.limits, &mut on_bytes)?;
                None
            }
        };
        if !progress(Progress::Finishing) {
            return Err(Error::Cancelled);
        }

        let mut info = match info {
            Some(info) => info,
            None => read_metadata(staging, request.kind_hint)?,
        };
        if let Some(label) = request.label {
            info.version = label.to_owned();
        }
        check_files(staging, &info)?;

        let id = slugify(&info.version);
        let destination = self.root.join(info.kind.slug()).join(&id);
        let component = Component {
            id,
            info,
            sha256: sha256.to_owned(),
            unpacked_bytes: unpacked,
            imported: request.expected_sha256.is_none(),
            path: destination.clone(),
        };
        let receipt =
            serde_json::to_vec_pretty(&component).map_err(|e| Error::BadMetadata(e.to_string()))?;
        fs::write(staging.join(RECEIPT), receipt)?;

        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        if destination.exists() {
            fs::remove_dir_all(&destination)?;
        }
        fs::rename(staging, &destination)?;
        Ok(component)
    }

    /// Installed components, sorted by kind then identifier.
    pub fn list(&self) -> Result<Vec<Component>> {
        let mut found = Vec::new();
        for kind in Kind::ALL {
            let directory = self.root.join(kind.slug());
            if !directory.exists() {
                continue;
            }
            for entry in fs::read_dir(directory)? {
                if let Some(component) = read_receipt(&entry?.path()) {
                    found.push(component);
                }
            }
        }
        found.sort_by(|a, b| (a.info.kind, &a.id).cmp(&(b.info.kind, &b.id)));
        Ok(found)
    }

    pub fn get(&self, kind: Kind, id: &str) -> Result<Component> {
        // `slugify` is idempotent: anything it would alter is not an identifier.
        if slugify(id) != id {
            return Err(Error::NotInstalled(id.to_owned()));
        }
        read_receipt(&self.root.join(kind.slug()).join(id))
            .ok_or_else(|| Error::NotInstalled(id.to_owned()))
    }

    pub fn remove(&self, kind: Kind, id: &str) -> Result<()> {
        let component = self.get(kind, id)?;
        Ok(fs::remove_dir_all(component.path)?)
    }
}

fn read_receipt(directory: &Path) -> Option<Component> {
    let bytes = fs::read(directory.join(RECEIPT)).ok()?;
    let mut component: Component = serde_json::from_slice(&bytes).ok()?;
    component.path = directory.to_path_buf();
    Some(component)
}

/// The first bytes of a file, which tell what it is.
fn magic(path: &Path) -> Result<[u8; 4]> {
    let mut magic = Vec::new();
    fs::File::open(path)?.take(4).read_to_end(&mut magic)?;
    magic.resize(4, 0);
    Ok([magic[0], magic[1], magic[2], magic[3]])
}

/// The only libraries that mean something alone are the Vulkan drivers, which
/// Android finds by their symbol `HMI`.
fn bare_driver(library: &Path, sha256: &str) -> Result<PackageInfo> {
    const HEADER: [u8; 6] = *b"\x7fELF\x02\x01";
    const AARCH64: [u8; 2] = 183u16.to_le_bytes();
    let bytes = fs::read(library)?;
    let is_arm64 = bytes.starts_with(&HEADER) && bytes.get(18..20) == Some(&AARCH64[..]);
    let has = |name: &[u8]| bytes.windows(name.len()).any(|part| part == name);
    if !is_arm64 || !has(b"\0HMI\0") || !has(b"vulkan") {
        return Err(Error::UnsupportedKind("shared library".into()));
    }
    Ok(PackageInfo {
        kind: Kind::GpuDriver,
        version: format!("driver-{}", &sha256[..8]),
        description: String::new(),
        files: Vec::new(),
        wine: None,
        library: Some(BARE_DRIVER.into()),
        min_api: None,
    })
}

fn read_metadata(directory: &Path, hint: Option<Kind>) -> Result<PackageInfo> {
    let read = |name: &str| -> Result<Option<String>> {
        match fs::read(directory.join(name)) {
            // Some packagers save the file as Windows-1252.
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    };
    if let Some(json) = read("profile.json")? {
        return PackageInfo::from_wcp_profile(&json);
    }
    if let Some(json) = read("meta.json")? {
        return PackageInfo::from_driver_meta(&json);
    }
    match hint {
        Some(Kind::RuntimeLibs) => Ok(PackageInfo {
            kind: Kind::RuntimeLibs,
            version: "runtime-libs".into(),
            description: String::new(),
            files: Vec::new(),
            wine: None,
            library: None,
            min_api: None,
        }),
        _ => authors::read(directory)?.ok_or_else(|| {
            Error::BadMetadata("neither metadata nor a layout known to DirectEC".into())
        }),
    }
}

/// A package that lists files it does not contain is broken: refuse it now
/// rather than at game launch.
fn check_files(directory: &Path, info: &PackageInfo) -> Result<()> {
    let wine = info.wine.iter().flat_map(|w| {
        [Some(&w.bin), Some(&w.lib), w.prefix_pack.as_ref()]
            .into_iter()
            .flatten()
    });
    let required = info
        .files
        .iter()
        .map(|f| &f.source)
        .chain(info.library.iter())
        .chain(wine);
    for relative in required {
        if !directory.join(relative).exists() {
            return Err(Error::MissingFile(PathBuf::from(relative)));
        }
    }
    if let Some(wine) = &info.wine {
        // Without it, games would start and never show anything.
        let driver = Path::new(&wine.lib).join("wine/aarch64-unix/winewayland.so");
        if !directory.join(driver).exists() {
            return Err(Error::NoWayland);
        }
    }
    Ok(())
}

/// Turns a free-form version into a safe directory name.
fn slugify(text: &str) -> String {
    let mut slug = String::with_capacity(text.len());
    for c in text.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+') {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches(|c| c == '-' || c == '.');
    let slug: String = slug.chars().take(80).collect();
    if slug.is_empty() {
        "component".to_owned()
    } else {
        slug.trim_end_matches(['-', '.']).to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Target;
    use std::io::Write;

    fn package(dir: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let path = dir.join(name);
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (file, content) in files {
            zip.start_file(*file, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    const DXVK: &str = r#"{"type":"DXVK","versionName":"3.2.1 (arm64ec)","files":[
        {"source":"system32/d3d11.dll","target":"${system32}/d3d11.dll"}]}"#;

    fn request(archive: &Path) -> InstallRequest<'_> {
        InstallRequest {
            archive,
            expected_sha256: None,
            label: None,
            kind_hint: None,
        }
    }

    #[test]
    fn install_list_and_remove() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let archive = package(
            dir.path(),
            "dxvk.zip",
            &[("profile.json", DXVK), ("system32/d3d11.dll", "MZ")],
        );
        let installed = store.install(&request(&archive), &mut |_| true).unwrap();
        assert_eq!(installed.id, "3.2.1-arm64ec");
        assert!(installed.imported);
        assert_eq!(store.list().unwrap(), vec![installed.clone()]);
        assert!(installed.path.join("system32/d3d11.dll").exists());
        store.remove(Kind::Dxvk, &installed.id).unwrap();
        assert!(store.list().unwrap().is_empty());
        assert!(matches!(
            store.remove(Kind::Dxvk, &installed.id),
            Err(Error::NotInstalled(_))
        ));
    }

    #[test]
    fn archives_of_the_authors_need_no_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let install = |name: &str, files: &[(&str, &str)]| {
            let archive = package(dir.path(), name, files);
            store.install(&request(&archive), &mut |_| true)
        };

        let both = [
            ("dxvk-9.9/x64/d3d11.dll", "64"),
            ("dxvk-9.9/x32/d3d11.dll", "32"),
            ("dxvk-9.9/x32/readme.txt", ""),
        ];
        let dxvk = install("dxvk.zip", &both).unwrap();
        assert_eq!((dxvk.info.kind, dxvk.id.as_str()), (Kind::Dxvk, "dxvk-9.9"));
        let found: Vec<_> = dxvk
            .info
            .files
            .iter()
            .map(|f| (f.target, &*f.name))
            .collect();
        assert_eq!(
            found,
            [
                (Target::System32, "d3d11.dll"),
                (Target::Syswow64, "d3d11.dll")
            ]
        );
        let library = dxvk.path.join(&dxvk.info.files[1].source);
        assert_eq!(fs::read_to_string(library).unwrap(), "32");

        let vkd3d = [
            ("vkd3d-proton-9/x86/d3d12.dll", ""),
            ("vkd3d-proton-9/setup.sh", ""),
        ];
        assert_eq!(install("v.zip", &vkd3d).unwrap().info.kind, Kind::Vkd3d);
        let d7vk = [("d7vk-v9/x32/ddraw.dll", "")];
        assert_eq!(install("d7.zip", &d7vk).unwrap().info.kind, Kind::D7vk);
        let mono = [
            ("wine-mono-9/bin/libmono-2.0-x86_64.dll", ""),
            ("wine-mono-9/support/winemono-support.msi", ""),
        ];
        let mono = install("mono.zip", &mono).unwrap();
        assert_eq!((mono.info.kind, &*mono.id), (Kind::Mono, "wine-mono-9"));

        for unknown in [
            [("a/x64/other.dll", ""), ("a/x64/more.dll", "")],
            [("a/x64/d3d11.dll", ""), ("b/x64/d3d11.dll", "")],
        ] {
            let result = install("unknown.zip", &unknown);
            assert!(matches!(result, Err(Error::BadMetadata(_))), "{result:?}");
        }
    }

    #[test]
    fn optiscaler_is_known_by_its_files() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("components")).unwrap();
        let files = [
            ("OptiScaler.dll", ""),
            ("amd_fidelityfx_dx12.dll", ""),
            ("amd_fidelityfx_upscaler_dx12.dll", ""),
        ];
        let archive = package(dir.path(), "opti.wcp", &files);
        let request = InstallRequest {
            label: Some("optiscaler-0.9.5"),
            ..request(&archive)
        };
        let component = store.install(&request, &mut |_| true).unwrap();
        assert_eq!(component.info.kind, Kind::Upscaler);
        assert_eq!(component.id, "optiscaler-0.9.5");
    }

    #[test]
    fn a_wine_must_be_able_to_draw() {
        const PROFILE: &str = r#"{"type":"Wine","versionName":"11",
            "wine":{"binPath":"bin","libPath":"lib"}}"#;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let install = |driver: &str| {
            let files = [
                ("profile.json", PROFILE),
                ("bin/wineserver", ""),
                (driver, ""),
            ];
            let archive = package(dir.path(), "wine.zip", &files);
            store.install(&request(&archive), &mut |_| true)
        };
        let result = install("lib/wine/aarch64-unix/winex11.so");
        assert!(matches!(result, Err(Error::NoWayland)), "{result:?}");
        let wine = install("lib/wine/aarch64-unix/winewayland.so").unwrap();
        assert_eq!(wine.info.kind, Kind::Wine);
    }

    #[test]
    fn a_wrong_digest_installs_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let archive = package(
            dir.path(),
            "dxvk.zip",
            &[("profile.json", DXVK), ("system32/d3d11.dll", "MZ")],
        );
        let bad = InstallRequest {
            expected_sha256: Some("00"),
            ..request(&archive)
        };
        assert!(matches!(
            store.install(&bad, &mut |_| true),
            Err(Error::HashMismatch { .. })
        ));
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn an_incomplete_package_is_refused_and_cleaned_up() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let archive = package(dir.path(), "dxvk.zip", &[("profile.json", DXVK)]);
        assert!(matches!(
            store.install(&request(&archive), &mut |_| true),
            Err(Error::MissingFile(_))
        ));
        let leftovers = fs::read_dir(store.root().join(STAGING)).unwrap().count();
        assert_eq!(leftovers, 0);
    }

    #[test]
    fn cancelling_leaves_no_component() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let archive = package(
            dir.path(),
            "dxvk.zip",
            &[("profile.json", DXVK), ("system32/d3d11.dll", "MZ")],
        );
        let result = store.install(&request(&archive), &mut |p| p != Progress::Finishing);
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn identifiers_cannot_escape_the_store() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        for id in ["../../etc", "..", "a/b", ""] {
            assert!(matches!(
                store.remove(Kind::Dxvk, id),
                Err(Error::NotInstalled(_))
            ));
        }
        assert_eq!(slugify("../../etc"), "etc");
        assert_eq!(
            slugify("Mesa Turnip v27.0.0 — A8xx"),
            "mesa-turnip-v27.0.0-a8xx"
        );
        assert_eq!(slugify("***"), "component");
    }

    #[test]
    fn a_driver_may_come_as_a_single_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let elf = |machine: u8, content: &[u8]| {
            let mut bytes = vec![0u8; 64];
            bytes[..6].copy_from_slice(b"\x7fELF\x02\x01");
            bytes[18] = machine;
            bytes.extend_from_slice(content);
            let path = dir.path().join("library.so");
            fs::write(&path, bytes).unwrap();
            path
        };
        let driver = elf(183, b"\0HMI\0hw.vulkan");
        let mut wanted = request(&driver);
        wanted.label = Some("Turnip 27");
        let component = store.install(&wanted, &mut |_| true).unwrap();
        assert_eq!(component.info.kind, Kind::GpuDriver);
        assert_eq!(component.info.version, "Turnip 27");
        let library = component.info.library.as_deref().unwrap();
        assert!(component.path.join(library).exists());

        for path in [elf(62, b"\0HMI\0vulkan"), elf(183, b"\0other\0")] {
            let result = store.install(&request(&path), &mut |_| true);
            assert!(matches!(result, Err(Error::UnsupportedKind(_))));
        }
        assert_eq!(store.list().unwrap().len(), 1);
    }
}

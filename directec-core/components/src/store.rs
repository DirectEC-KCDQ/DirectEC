// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
use crate::archive::{sha256_file, Limits};
use crate::opening::{open, Opened};
use crate::{traits, Error, Kind, PackageInfo, Result, Trait};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const RECEIPT: &str = "directec.json";
const STAGING: &str = ".staging";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    #[serde(flatten)]
    pub info: PackageInfo,
    pub sha256: String,
    pub unpacked_bytes: u64,
    pub imported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traits: Option<Vec<Trait>>,
    #[serde(skip)]
    pub path: PathBuf,
}

pub struct InstallRequest<'a> {
    pub archive: &'a Path,
    pub expected_sha256: Option<&'a str>,
    pub name: Option<&'a str>,
    pub label: Option<&'a str>,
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
        fs::remove_dir_all(&staging)?;
        result
    }

    fn unpack_and_register(
        &self,
        request: &InstallRequest<'_>,
        sha256: &str,
        work: &Path,
        progress: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<Component> {
        let opened = open(request, sha256, work, self.limits, progress)?;
        if !progress(Progress::Finishing) {
            return Err(Error::Cancelled);
        }
        let Opened {
            folder,
            mut info,
            bytes,
        } = opened;
        if let Some(label) = request.label {
            info.version = label.to_owned();
        }
        check_files(&folder, &info)?;

        let id = slugify(&info.version);
        let destination = self.root.join(info.kind.slug()).join(&id);
        let component = Component {
            id,
            traits: traits::read(&folder, &info),
            info,
            sha256: sha256.to_owned(),
            unpacked_bytes: bytes,
            imported: request.expected_sha256.is_none(),
            path: destination.clone(),
        };
        write_receipt(&folder, &component)?;

        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        if destination.exists() {
            fs::remove_dir_all(&destination)?;
        }
        fs::rename(folder, &destination)?;
        Ok(component)
    }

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
        if slugify(id) != id {
            return Err(Error::NotInstalled(id.to_owned()));
        }
        read_receipt(&self.root.join(kind.slug()).join(id))
            .ok_or_else(|| Error::NotInstalled(id.to_owned()))
    }

    pub fn rename(&self, kind: Kind, id: &str, label: &str, sha256: &str) -> Result<Component> {
        let mut component = self.get(kind, id)?;
        let path = self.root.join(kind.slug()).join(slugify(label));
        if path.exists() {
            return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists).into());
        }
        fs::rename(&component.path, &path)?;
        component.id = slugify(label);
        label.clone_into(&mut component.info.version);
        sha256.clone_into(&mut component.sha256);
        component.imported = false;
        component.path = path;
        write_receipt(&component.path, &component)?;
        Ok(component)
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
    directory
        .file_name()?
        .to_str()?
        .clone_into(&mut component.id);
    if component.traits.is_none() {
        component.traits = traits::read(directory, &component.info);
        if component.traits.is_some() {
            let _ = write_receipt(directory, &component);
        }
    }
    Some(component)
}

fn write_receipt(directory: &Path, component: &Component) -> Result<()> {
    let receipt =
        serde_json::to_vec_pretty(component).map_err(|e| Error::BadMetadata(e.to_string()))?;
    let next = directory.join(format!("{RECEIPT}.new"));
    fs::write(&next, receipt)?;
    Ok(fs::rename(next, directory.join(RECEIPT))?)
}

const EGL: &str = "lib/libEGL.so.1";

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
    let egl = Path::new(EGL);
    if info.kind == Kind::Opengl && !directory.join(egl).exists() {
        return Err(Error::MissingFile(egl.into()));
    }
    if let Some(wine) = &info.wine {
        let driver = Path::new(&wine.unix()).join("winewayland.so");
        if !directory.join(driver).exists() {
            return Err(Error::NoWayland);
        }
        if let Some(linux) = &wine.linux {
            let linux = Path::new(linux);
            let parts = ["FEX", "FEXServer", "root"].map(|part| linux.join(part));
            for part in parts.into_iter().chain([Path::new(&wine.bin).join("wine")]) {
                if !directory.join(&part).exists() {
                    return Err(Error::MissingFile(part));
                }
            }
        }
    }
    Ok(())
}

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
        let files: Vec<_> = files.iter().map(|(n, c)| (*n, c.as_bytes())).collect();
        package_of(dir, name, &files)
    }

    fn package_of(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join(name);
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (file, content) in files {
            zip.start_file(*file, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn a_build_of_dxvk_is_known_by_its_libraries() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let traits_of = |texts: &[&str]| {
            let library = format!("MZ\0{}\0\u{1}", texts.join("\0"));
            let archive = package(
                dir.path(),
                "dxvk.zip",
                &[("profile.json", DXVK), ("system32/d3d11.dll", &library)],
            );
            let installed = store.install(&request(&archive), &mut |_| true).unwrap();
            installed.traits.unwrap()
        };
        let gpl = "dxvk.enableGraphicsPipelineLibrary";
        assert_eq!(traits_of(&[]), []);
        assert_eq!(
            traits_of(&["v3.2.1-arm64ec", gpl]),
            [Trait::Gpl, Trait::TimelineSemaphore]
        );
        assert_eq!(
            traits_of(&["v2.4.1-293-g4c0cbbef-gplasync", gpl, "dxvk.enableAsync"]),
            [Trait::Gplasync, Trait::BinarySemaphore]
        );
        assert_eq!(
            traits_of(&["Game: ", "DXVK: ", "3.2.1", "Build: ", "22.1.8", gpl]),
            [Trait::Gpl, Trait::TimelineSemaphore]
        );
        assert_eq!(
            traits_of(&["v1.10.3", "DXVK_ASYNC"]),
            [Trait::Async, Trait::BinarySemaphore]
        );
        assert_eq!(
            traits_of(&["v2.7.1", gpl, "DXVK_DISABLE_TIMELINE_SEMAPHORES"]),
            [Trait::Gpl, Trait::BinarySemaphoreOption]
        );
        assert_eq!(
            traits_of(&["v2.10", gpl, "dxvk.framePace"]),
            [Trait::Gpl, Trait::TimelineSemaphore, Trait::LowLatency]
        );
    }

    #[test]
    fn a_receipt_of_an_older_version_is_completed() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let library = "MZ\0v2.4.1\0dxvk.enableAsync\0";
        let files = [("profile.json", DXVK), ("system32/d3d11.dll", library)];
        let archive = package(dir.path(), "dxvk.zip", &files);
        let installed = store.install(&request(&archive), &mut |_| true).unwrap();
        let receipt = installed.path.join(RECEIPT);
        let mut old: serde_json::Value =
            serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();
        assert!(old.as_object_mut().unwrap().remove("traits").is_some());
        fs::write(&receipt, old.to_string()).unwrap();
        assert_eq!(store.list().unwrap(), [installed]);
        assert!(fs::read_to_string(&receipt).unwrap().contains("\"async\""));
    }

    #[test]
    fn a_component_can_change_its_name_without_being_downloaded_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let files = [("profile.json", DXVK), ("system32/d3d11.dll", "MZ")];
        let archive = package(dir.path(), "dxvk.zip", &files);
        let old = store.install(&request(&archive), &mut |_| true).unwrap();
        let name = "DXVK 3.2.1 Direct'EC-v2";
        let new = store.rename(Kind::Dxvk, &old.id, name, "abc").unwrap();
        assert_eq!(new.id, "dxvk-3.2.1-direct-ec-v2");
        assert_eq!((new.info.version.as_str(), new.imported), (name, false));
        assert_eq!(store.list().unwrap(), std::slice::from_ref(&new));
        assert!(new.path.join("system32/d3d11.dll").exists());
        assert!(!old.path.exists());
        assert!(matches!(
            store.rename(Kind::Dxvk, &old.id, name, "abc"),
            Err(Error::NotInstalled(_))
        ));
        store.install(&request(&archive), &mut |_| true).unwrap();
        assert!(store.rename(Kind::Dxvk, &old.id, name, "abc").is_err());
        assert_eq!(store.list().unwrap().len(), 2);
    }

    #[test]
    #[ignore = "needs the packages"]
    fn the_catalogue_tells_what_the_packages_are() {
        let folder = PathBuf::from(std::env::var_os("DIRECTEC_PACKAGES").unwrap());
        let catalogue = include_str!("../../../third_party/manifests/catalog.json");
        let catalogue: serde_json::Value = serde_json::from_str(catalogue).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let mut wrong = Vec::new();
        for file in fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            let id = path.file_stem().unwrap().to_string_lossy().into_owned();
            let mut request = request(&path);
            request.label = Some(&id);
            let installed = store.install(&request, &mut |_| true).unwrap();
            let traits = serde_json::to_value(&installed.traits).unwrap();
            println!("{id}: {traits}");
            let entries = catalogue["components"].as_array().unwrap();
            let entry = entries.iter().find(|entry| entry["id"] == installed.id);
            if entry.is_some_and(|entry| entry["traits"] != traits) {
                wrong.push(id);
            }
        }
        assert_eq!(wrong, [""; 0]);
    }

    const DXVK: &str = r#"{"type":"DXVK","versionName":"3.2.1 (arm64ec)","files":[
        {"source":"system32/d3d11.dll","target":"${system32}/d3d11.dll"}]}"#;

    fn request(archive: &Path) -> InstallRequest<'_> {
        InstallRequest {
            archive,
            expected_sha256: None,
            name: archive.file_name().and_then(|name| name.to_str()),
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
    fn a_component_is_found_whatever_is_around_it() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let install = |name: &str, files: &[(&str, &[u8])]| {
            let archive = package_of(dir.path(), name, files);
            let component = store.install(&request(&archive), &mut |_| true)?;
            for file in &component.info.files {
                assert!(component.path.join(&file.source).is_file(), "{file:?}");
            }
            Ok::<_, Error>((
                component.info.kind,
                component.id,
                component.info.files.len(),
            ))
        };

        let windows: [(&str, &[u8]); 3] = [
            ("system32/d3d11.dll", b"MZ64"),
            ("system32/DXGI.dll", b"MZ64"),
            ("syswow64/d3d11.dll", b"MZ32"),
        ];
        let expected = (Kind::Dxvk, "dxvk-gplasync-pre-reg-2.4.1-1".to_owned(), 3);
        let found = install("dxvk-gplasync-pre-reg-2.4.1-1.zip", &windows).unwrap();
        assert_eq!(found, expected);

        let in_a_folder: [(&str, &[u8]); 4] = [
            ("DXVK/profile.json", DXVK.as_bytes()),
            ("DXVK/system32/d3d11.dll", b"MZ"),
            ("__MACOSX/DXVK/._profile.json", b""),
            ("read me.txt", b"hello"),
        ];
        let found = install("a.zip", &in_a_folder).unwrap();
        assert_eq!(found, (Kind::Dxvk, "3.2.1-arm64ec".to_owned(), 1));

        let inner = package_of(dir.path(), "inner", &in_a_folder);
        let inner = fs::read(inner).unwrap();
        let found = install("b.zip", &[("release/dxvk.wcp", &inner)]).unwrap();
        assert_eq!(found, (Kind::Dxvk, "3.2.1-arm64ec".to_owned(), 1));

        let fex: [(&str, &[u8]); 3] = [
            ("libarm64ecfex.dll", b"MZ"),
            ("libwow64fex.dll", b"MZ"),
            ("other.dll", b"MZ"),
        ];
        let found = install("Fex-20260103.zip", &fex).unwrap();
        assert_eq!(found, (Kind::Fex, "fex-20260103".to_owned(), 2));

        let driver = [
            &b"\x7fELF\x02\x01"[..],
            &[0; 12],
            &[183, 0],
            b"\0HMI\0vulkan",
        ]
        .concat();
        let found = install("Turnip 9.zip", &[("lib/vulkan.adreno.so", &driver)]).unwrap();
        assert_eq!(found, (Kind::GpuDriver, "turnip-9".to_owned(), 0));

        let two: [(&str, &[u8]); 2] = [("a.wcp", &inner), ("b.wcp", &inner)];
        let result = install("two.zip", &two);
        assert!(matches!(result, Err(Error::BadMetadata(_))), "{result:?}");
        assert!(!store.root().join(STAGING).read_dir().unwrap().any(|_| true));
    }

    #[test]
    fn opengl_comes_with_the_egl_of_wine() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let profile = r#"{"type":"OpenGL","versionName":"zink-1","versionCode":0,"files":[]}"#;
        let install = |name: &str, library: &str| {
            let files = [("profile.json", profile), (library, "")];
            store.install(&request(&package(dir.path(), name, &files)), &mut |_| true)
        };
        let opengl = install("a.zip", "lib/libEGL.so.1").unwrap();
        assert_eq!((opengl.info.kind, &*opengl.id), (Kind::Opengl, "zink-1"));
        let result = install("b.zip", "lib/libEGL.so");
        assert!(matches!(result, Err(Error::MissingFile(_))), "{result:?}");
    }

    #[test]
    fn the_fsr_of_amd_is_known_by_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("components")).unwrap();
        let files = [
            ("amd_fidelityfx_upscaler_dx12.dll", ""),
            ("LICENSE-AMD.txt", ""),
        ];
        let archive = package(dir.path(), "fsr.zip", &files);
        let request = InstallRequest {
            label: Some("fsr-4.1.2-amd"),
            ..request(&archive)
        };
        let component = store.install(&request, &mut |_| true).unwrap();
        assert_eq!(component.info.kind, Kind::Upscaler);
        assert_eq!(component.id, "fsr-4.1.2-amd");
        let library = component.info.library.as_deref();
        assert_eq!(library, Some("amd_fidelityfx_upscaler_dx12.dll"));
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
    fn a_wine_with_its_linux_brings_what_translates_it() {
        const PROFILE: &str = r#"{"type":"Wine","versionName":"11-x64",
            "wine":{"binPath":"bin","libPath":"lib","linuxPath":"linux"}}"#;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("store")).unwrap();
        let install = |names: &[&str]| {
            let mut files = vec![
                ("profile.json", PROFILE),
                ("bin/wineserver", ""),
                ("lib/wine/x86_64-unix/winewayland.so", ""),
            ];
            files.extend(names.iter().map(|name| (*name, "")));
            let archive = package(dir.path(), "wine.zip", &files);
            store.install(&request(&archive), &mut |_| true)
        };
        let half = install(&["linux/FEX", "linux/root/bin/sh"]);
        assert!(matches!(half, Err(Error::MissingFile(_))), "{half:?}");
        let whole = [
            "linux/FEX",
            "linux/FEXServer",
            "linux/root/bin/sh",
            "bin/wine",
        ];
        assert!(install(&whole[..3]).is_err());
        assert_eq!(install(&whole).unwrap().info.kind, Kind::Wine);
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

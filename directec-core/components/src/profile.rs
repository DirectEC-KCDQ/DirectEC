// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::{Error, Kind, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    System32,
    Syswow64,
    WineUnix,
    WinSxs,
    Drive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMapping {
    pub source: String,
    pub target: Target,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WineLayout {
    pub bin: String,
    pub lib: String,
    pub prefix_pack: Option<String>,
    #[serde(default)]
    pub shares_files: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linux: Option<String>,
}

impl WineLayout {
    pub fn unix(&self) -> String {
        let processor = match self.linux {
            Some(_) => "x86_64",
            None => "aarch64",
        };
        format!("{}/wine/{processor}-unix", self.lib)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageInfo {
    pub kind: Kind,
    pub version: String,
    pub description: String,
    #[serde(default)]
    pub files: Vec<FileMapping>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wine: Option<WineLayout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_api: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WcpProfile {
    #[serde(rename = "type")]
    package_type: String,
    version_name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    files: Vec<WcpFile>,
    #[serde(alias = "proton")]
    wine: Option<WcpWine>,
}

#[derive(Deserialize)]
struct WcpFile {
    source: String,
    target: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WcpWine {
    bin_path: String,
    lib_path: String,
    prefix_pack: Option<String>,
    #[serde(default)]
    shares_files: bool,
    linux_path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriverMeta {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    driver_version: String,
    library_name: String,
    min_api: Option<u32>,
}

fn parse<'a, T: Deserialize<'a>>(json: &'a str) -> Result<T> {
    serde_json::from_str(json.trim_start_matches('\u{feff}'))
        .map_err(|e| Error::BadMetadata(e.to_string()))
}

fn relative(path: &str) -> Result<String> {
    let trimmed = path.trim_start_matches("./").trim_end_matches('/');
    let safe = !trimmed.is_empty()
        && !trimmed.starts_with('/')
        && !trimmed.contains(['\\', '\0', ':'])
        && trimmed
            .split('/')
            .all(|part| !part.is_empty() && part != ".." && part != ".");
    if safe {
        Ok(trimmed.to_owned())
    } else {
        Err(Error::UnsafePath(path.to_owned()))
    }
}

impl FileMapping {
    fn from_wcp(file: &WcpFile) -> Result<Self> {
        let source = relative(&file.source)?;
        let (target, rest) = [
            ("${system32}/", Target::System32),
            ("${syswow64}/", Target::Syswow64),
            ("${libdir}/wine/aarch64-unix/", Target::WineUnix),
        ]
        .into_iter()
        .find_map(|(prefix, target)| Some((target, file.target.strip_prefix(prefix)?)))
        .ok_or_else(|| Error::BadMetadata(format!("unknown target {}", file.target)))?;
        let name = relative(rest)?;
        if name.contains('/') {
            return Err(Error::UnsafePath(file.target.clone()));
        }
        Ok(Self {
            source,
            target,
            name,
        })
    }
}

impl PackageInfo {
    pub fn from_wcp_profile(json: &str) -> Result<Self> {
        let profile: WcpProfile = parse(json)?;
        let kind = Kind::from_package_type(&profile.package_type)
            .ok_or(Error::UnsupportedKind(profile.package_type))?;
        let wine = profile
            .wine
            .map(|w| -> Result<WineLayout> {
                Ok(WineLayout {
                    bin: relative(&w.bin_path)?,
                    lib: relative(&w.lib_path)?,
                    prefix_pack: w.prefix_pack.as_deref().map(relative).transpose()?,
                    shares_files: w.shares_files,
                    linux: w.linux_path.as_deref().map(relative).transpose()?,
                })
            })
            .transpose()?;
        if kind == Kind::Wine && wine.is_none() {
            return Err(Error::BadMetadata("Wine package without layout".into()));
        }
        Ok(Self {
            kind,
            version: profile.version_name,
            description: profile.description,
            files: profile
                .files
                .iter()
                .map(FileMapping::from_wcp)
                .collect::<Result<_>>()?,
            wine,
            library: None,
            min_api: None,
        })
    }

    pub fn from_driver_meta(json: &str) -> Result<Self> {
        let meta: DriverMeta = parse(json)?;
        let library = relative(&meta.library_name)?;
        if library.contains('/') {
            return Err(Error::UnsafePath(meta.library_name));
        }
        Ok(Self {
            kind: Kind::GpuDriver,
            version: meta.name,
            description: if meta.description.is_empty() {
                meta.driver_version
            } else {
                meta.description
            },
            files: Vec::new(),
            wine: None,
            library: Some(library),
            min_api: meta.min_api,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fex_package_maps_its_pe_and_unix_files() {
        let info = PackageInfo::from_wcp_profile(
            r#"{"type":"FEXCore","versionName":"FEXCore-2612-unix","versionCode":0,
                "description":"d","files":[
                {"source":"aarch64-unix/libarm64ecfex.so","target":"${libdir}/wine/aarch64-unix/libarm64ecfex.so"},
                {"source":"system32/libarm64ecfex.dll","target":"${system32}/libarm64ecfex.dll"}]}"#,
        )
        .unwrap();
        assert_eq!(info.kind, Kind::Fex);
        assert_eq!(info.files[0].target, Target::WineUnix);
        assert_eq!(info.files[1].name, "libarm64ecfex.dll");
    }

    #[test]
    fn a_proton_package_exposes_its_layout() {
        let info = PackageInfo::from_wcp_profile(
            r#"{"type":"Proton","versionName":"11.0-3-arm64ec","files":[],
                "wine":{"binPath":"bin","libPath":"lib","prefixPack":"prefixPack.txz"}}"#,
        )
        .unwrap();
        let wine = info.wine.unwrap();
        assert_eq!((wine.bin.as_str(), wine.lib.as_str()), ("bin", "lib"));
        assert_eq!(wine.prefix_pack.as_deref(), Some("prefixPack.txz"));
        assert!(!wine.shares_files);
        let info = PackageInfo::from_wcp_profile(
            r#"{"type":"Proton","versionName":"11",
                "wine":{"binPath":"bin","libPath":"lib","sharesFiles":true}}"#,
        );
        assert!(info.unwrap().wine.unwrap().shares_files);
    }

    #[test]
    fn a_wine_may_bring_its_own_linux() {
        let read = |more: &str| {
            let profile = format!(
                r#"{{"type":"Wine","versionName":"11",
                "wine":{{"binPath":"bin","libPath":"lib"{more}}}}}"#
            );
            PackageInfo::from_wcp_profile(&profile).map(|info| info.wine.unwrap())
        };
        assert_eq!(read("").unwrap().unix(), "lib/wine/aarch64-unix");
        let second = read(r#","linuxPath":"linux/""#).unwrap();
        assert_eq!(second.linux.as_deref(), Some("linux"));
        assert_eq!(second.unix(), "lib/wine/x86_64-unix");
        assert!(read(r#","linuxPath":"../linux""#).is_err());
    }

    #[test]
    fn a_driver_package_names_its_library() {
        let info = PackageInfo::from_driver_meta(
            r#"{"schemaVersion":1,"name":"Mesa Turnip A8xx","minApi":28,
                "driverVersion":"Vulkan 1.4","libraryName":"libvulkan_freedreno.so"}"#,
        )
        .unwrap();
        assert_eq!(info.library.as_deref(), Some("libvulkan_freedreno.so"));
        assert_eq!(info.description, "Vulkan 1.4");
    }

    #[test]
    fn hostile_metadata_is_rejected() {
        for target in [
            "${system32}/../../evil.dll",
            "${system32}/sub/evil.dll",
            "/system/bin/sh",
            "${home}/x",
        ] {
            let json = format!(
                r#"{{"type":"DXVK","versionName":"x","files":[{{"source":"a.dll","target":"{target}"}}]}}"#
            );
            assert!(PackageInfo::from_wcp_profile(&json).is_err(), "{target}");
        }
        for library in ["../x.so", "/vendor/x.so", "a/b.so", "", "c:\\\\x"] {
            let json = format!(r#"{{"name":"n","libraryName":"{library}"}}"#);
            assert!(PackageInfo::from_driver_meta(&json).is_err(), "{library}");
        }
    }

    #[test]
    fn unknown_kinds_are_reported_by_name() {
        let error = PackageInfo::from_wcp_profile(r#"{"type":"Soup","versionName":"1"}"#);
        assert!(matches!(error, Err(Error::UnsupportedKind(k)) if k == "Soup"));
    }
}

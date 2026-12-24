// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_shader_delivery::contribution::Contribution;
use directec_shader_delivery::foz::{Key, Kind};
use directec_shader_delivery::keyring::Keyring;
use directec_shader_delivery::manifest::unhex;
use directec_shader_delivery::pool::Pool;
use directec_shader_delivery::recipes::shader_code;
use directec_shader_delivery::Error as DsdError;
use ed25519_dalek::{SigningKey, VerifyingKey};
use std::error::Error;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: dsd check <zip> <folder> | dsd add <zip> <library> <contributor> | \
                     dsd verify <library> | dsd public | dsd renew <library> <old public key> | \
                     dsd keys <revision> <public key>...";

fn key() -> Result<SigningKey, Box<dyn Error>> {
    secret("DSD_SIGNING_KEY")
}

fn secret(name: &str) -> Result<SigningKey, Box<dyn Error>> {
    let text = std::env::var(name).map_err(|_| format!("{name} is not set"))?;
    let bytes = unhex::<32>(text.trim()).ok_or_else(|| format!("{name} is not a key"))?;
    Ok(SigningKey::from_bytes(&bytes))
}

struct Work(PathBuf);

impl Work {
    fn new() -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!("dsd-{}", std::process::id()));
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fault(error: &DsdError) -> Option<&'static str> {
    match error {
        DsdError::UnknownFormat
        | DsdError::Damaged(_)
        | DsdError::Missing(_)
        | DsdError::BadManifest(_)
        | DsdError::BadArchive(_) => Some("damaged"),
        DsdError::OtherVersion => Some("version"),
        DsdError::TooLarge(_) => Some("too-large"),
        DsdError::Io(error) => match error.kind() {
            ErrorKind::UnexpectedEof | ErrorKind::InvalidData | ErrorKind::InvalidInput => {
                Some("damaged")
            }
            _ => None,
        },
        _ => None,
    }
}

fn check(path: &Path, folder: &Path) -> Result<(), DsdError> {
    let work = Work::new()?;
    let mut contribution = Contribution::open(path, &work.0)?;
    std::fs::create_dir_all(folder)?;
    let mut shaders = 0;
    for (index, recipes) in contribution.recipes.iter_mut().enumerate() {
        let keys: Vec<Key> = recipes.keys().collect();
        for key in keys.into_iter().filter(|key| key.kind == Kind::Shader) {
            let code = shader_code(&recipes.content(key)?)
                .ok_or_else(|| DsdError::Damaged(key.to_string()))?;
            let bytes: Vec<u8> = code.into_iter().flat_map(u32::to_le_bytes).collect();
            let name = format!("{index}-{:016x}.spv", key.hash);
            std::fs::write(folder.join(name), bytes)?;
            shaders += 1;
        }
    }
    let pipelines: usize = (contribution.recipes.iter())
        .map(|recipes| recipes.pipelines().len())
        .sum();
    println!("{pipelines} pipelines, {shaders} shaders");
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["check", path, folder] => check(path.as_ref(), folder.as_ref()).map_err(|error| {
            if let Some(word) = fault(&error) {
                println!("{word}");
            }
            error.into()
        }),
        ["add", path, library, contributor] => {
            let work = Work::new()?;
            let mut contribution = Contribution::open(path.as_ref(), &work.0.join("in"))?;
            let pool = Pool::new(library.as_ref(), key()?);
            let report = pool.add(&mut contribution, contributor, &work.0.join("out"))?;
            println!("{}", serde_json::to_string(&report)?);
            Ok(())
        }
        ["verify", library] => {
            let (manifests, packs) = Pool::new(library.as_ref(), key()?).verify()?;
            println!("{manifests} manifests, {packs} packs");
            Ok(())
        }
        ["public"] => {
            let public = key()?.verifying_key();
            let digits: String = (public.to_bytes().iter())
                .map(|byte| format!("{byte:02x}"))
                .collect();
            println!("{digits}");
            Ok(())
        }
        ["renew", library, old] => {
            let old = unhex::<32>(old).ok_or("not a public key")?;
            let old = VerifyingKey::from_bytes(&old)?;
            let count = Pool::new(library.as_ref(), key()?).renew(old)?;
            println!("{count} manifests");
            Ok(())
        }
        ["keys", revision, ref keys @ ..] => {
            let keys = keys.iter().map(|key| (*key).to_owned()).collect();
            let list = Keyring::new(revision.parse()?, keys)?;
            print!("{}", list.sign(&secret("DSD_ROOT_KEY")?)?);
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

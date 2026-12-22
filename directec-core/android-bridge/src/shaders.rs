// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Direct Shader Delivery, as the application asks for it. The application does the
//! downloads; what it received is only used once its signature was checked here.

use crate::core::{answer, check_name, Core, Failure, SessionRequest};
use directec_runtime::Target;
use directec_shader_delivery::contribution::{self, Game};
use directec_shader_delivery::library::{Library, Stack};
use directec_shader_delivery::manifest::{public_key, Manifest, Offer, Subject};
use directec_shader_delivery::profile::{Device, Profile};
use directec_shader_delivery::Error;
use directec_steam::app_of;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Each request uses a part of it.
#[derive(Deserialize)]
pub struct Request {
    session: SessionRequest,
    /// Name of the recipes, given by `shaders/status`.
    #[serde(default)]
    stack: String,
    /// The manifest, as it was downloaded.
    #[serde(default)]
    manifest: String,
    /// Where the packs were downloaded, or where the work is done.
    #[serde(default)]
    folder: PathBuf,
    #[serde(default)]
    archive: PathBuf,
    /// Title of the game.
    #[serde(default)]
    name: String,
    /// Version of the system.
    #[serde(default)]
    system: String,
}

impl Request {
    fn library(&self, core: &Core) -> Result<Library, Failure> {
        let name = check_name(&self.session.fingerprint)?;
        Ok(Library::new(&core.layout().cache(name)))
    }

    fn driver(&self, core: &Core) -> String {
        let stack = core.stack(&self.session);
        stack.map_or_else(|_| String::new(), |it| it.driver_name(&self.session.build))
    }

    /// Games of Steam are the same for everyone, the others are named by their program.
    fn app(&self) -> String {
        let app = match &self.session.target {
            Target::Program { folder, .. } => app_of(folder),
            Target::Steam { app_id, .. } => *app_id,
            _ => None,
        };
        match app {
            Some(app) => format!("steam-{app}"),
            None => format!("exe-{}", self.session.fingerprint),
        }
    }

    fn subject(&self, stack: &str) -> Subject {
        Subject {
            app: self.app(),
            version: self.session.fingerprint.clone(),
            stack: stack.into(),
        }
    }

    /// Of the last session, or what can be told before the first one.
    fn profile(&self, stack: &Stack) -> Profile {
        let device = stack.device();
        let device = device.unwrap_or_else(|| Device::named(&self.session.gpu));
        device.profile()
    }

    fn open(&self, core: &Core) -> Result<(Stack, Option<Offer>), Failure> {
        let stack = self.library(core)?.stack(&self.stack);
        let stack = stack.ok_or_else(|| Failure::new("bad-request", &self.stack))?;
        let subject = self.subject(&self.stack);
        let manifest = Manifest::open(&self.manifest, &public_key(), &subject)?;
        let offer = manifest.best(&self.profile(&stack)).cloned();
        Ok((stack, offer))
    }
}

/// What is known of the shaders of a game, and where the library would have more.
pub fn status(core: &Core, request: &Request) -> Result<Value, Failure> {
    let library = request.library(core)?;
    let driver = request.driver(core);
    let expected = core.stack(&request.session);
    let expected = expected.map_or_else(|_| Vec::new(), |stack| stack.shader_stacks());
    let mut stacks = Vec::new();
    for stack in library.current(&expected)? {
        stacks.push(json!({
            "name": stack.name,
            "manifest": request.subject(&stack.name).path(),
            "profile": request.profile(&stack),
            "summary": stack.summary(&driver)?,
        }));
    }
    Ok(json!({ "app": request.app(), "stacks": stacks }))
}

/// The packs to download for this phone.
pub fn offer(core: &Core, request: &Request) -> Result<Value, Failure> {
    let (stack, offer) = request.open(core)?;
    let subject = request.subject(&stack.name);
    let Some(offer) = offer else {
        return Ok(json!({ "pipelines": 0, "missing": [] }));
    };
    let missing: Vec<Value> = (stack.missing(&offer).iter())
        .map(|(_, pack)| {
            json!({
                "path": pack.path(&subject),
                "sha256": pack.sha256,
                "bytes": pack.bytes,
            })
        })
        .collect();
    let pipelines = offer.packs.last().map_or(0, |pack| pack.pipelines);
    Ok(json!({ "pipelines": pipelines, "profile": offer.profile, "missing": missing }))
}

/// Takes the packs, downloaded as `<folder>/<sha256>.foz`.
pub fn receive(core: &Core, request: &Request) -> Result<Value, Failure> {
    let (stack, offer) = request.open(core)?;
    if let Some(offer) = offer {
        stack.receive(&offer, |pack| {
            let path = request.folder.join(format!("{}.foz", pack.sha256));
            std::fs::read(path).map_err(Error::from)
        })?;
    }
    status(core, request)
}

/// Writes what the player may share.
pub fn export(core: &Core, request: &Request) -> Result<Value, Failure> {
    let game = Game {
        app: request.app(),
        name: request.name.chars().take(120).collect(),
        version: request.session.fingerprint.clone(),
    };
    answer(contribution::export(
        &request.library(core)?,
        &request.driver(core),
        game,
        &request.system,
        &request.folder,
        &request.archive,
    )?)
}

pub fn delete(core: &Core, request: &Request) -> Result<Value, Failure> {
    request.library(core)?.delete()?;
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core(folder: &std::path::Path) -> Core {
        Core::new(folder.to_str().unwrap(), "/lib").unwrap()
    }

    fn request() -> Value {
        json!({
            "session": {
                "target": { "type": "program", "folder": "/games/dmc4", "executable": "a.exe" },
                "settings": {},
                "prefix": "dmc4",
                "fingerprint": "0123abcd",
                "gpu": "Adreno (TM) 840",
                "build": "nubia/NX809J",
            },
            "name": "Devil May Cry 4",
            "system": "Android 16",
        })
    }

    fn call(core: &Core, method: &str, request: &Value) -> Value {
        serde_json::from_str(&core.call(method, &request.to_string())).unwrap()
    }

    #[test]
    fn a_game_that_was_never_started_has_nothing_to_share() {
        let folder = tempfile::tempdir().unwrap();
        let core = core(folder.path());
        let status = call(&core, "shaders/status", &request());
        assert_eq!(status["ok"], json!({ "app": "exe-0123abcd", "stacks": [] }));
        let mut export = request();
        export["folder"] = json!(folder.path().join("work"));
        export["archive"] = json!(folder.path().join("a.zip"));
        let answer = call(&core, "shaders/export", &export);
        assert_eq!(answer["error"]["code"], "nothing-to-share");
        assert_eq!(call(&core, "shaders/delete", &request())["ok"], Value::Null);
    }

    #[test]
    fn the_library_is_asked_for_the_chips_of_the_same_generation() {
        let folder = tempfile::tempdir().unwrap();
        let core = core(folder.path());
        let stack = folder.path().join("cache/0123abcd/shaders/dxvk-3.2.1");
        std::fs::create_dir_all(stack).unwrap();
        let status = call(&core, "shaders/status", &request());
        let found = &status["ok"]["stacks"][0];
        assert_eq!(found["manifest"], "exe-0123abcd/0123abcd/dxvk-3.2.1.json");
        assert_eq!(found["profile"]["family"], "adreno-8xx");
        assert_eq!(found["summary"]["recorded"], 0);
    }

    #[test]
    fn a_manifest_somebody_else_wrote_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let core = core(folder.path());
        let mut request = request();
        request["stack"] = json!("dxvk-3.2.1");
        request["manifest"] = json!(format!("ed25519 {}\n{{}}", "00".repeat(64)));
        for method in ["shaders/offer", "shaders/receive"] {
            let answer = call(&core, method, &request);
            assert_eq!(answer["error"]["code"], "bad-signature");
        }
        request["stack"] = json!("../..");
        let answer = call(&core, "shaders/offer", &request);
        assert_eq!(answer["error"]["code"], "bad-request");
    }
}

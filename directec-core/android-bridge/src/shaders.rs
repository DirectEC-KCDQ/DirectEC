// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Direct Shader Delivery, as the application asks for it. The application does the
//! downloads; what it received is only used once its signature was checked here.

use crate::core::{answer, check_name, Core, Failure, SessionRequest};
use directec_runtime::Target;
use directec_shader_delivery::contribution::{self, Game};
use directec_shader_delivery::keyring::{self, Keyring};
use directec_shader_delivery::library::{Library, Stack};
use directec_shader_delivery::manifest::{Manifest, Subject};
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

    fn open(&self, core: &Core) -> Result<(Stack, Manifest), Failure> {
        let stack = self.library(core)?.stack(&self.stack);
        let stack = stack.ok_or_else(|| Failure::new("bad-request", &self.stack))?;
        let subject = self.subject(&self.stack);
        let keys = Keyring::kept(&list_of_keys(core), &keyring::root());
        let manifest = Manifest::open(&self.manifest, &keys.trusted(), &subject)?;
        // Otherwise something that was withdrawn could be given again.
        if manifest.revision < stack.revision() {
            let reason = "older than what was already received";
            return Err(Error::BadManifest(reason.into()).into());
        }
        Ok((stack, manifest))
    }
}

fn list_of_keys(core: &Core) -> PathBuf {
    core.layout().files.join("shader-keys.json")
}

/// The list of the keys to trust, as it was downloaded.
#[derive(Deserialize)]
pub struct Keys {
    text: String,
}

pub fn keys(core: &Core, request: &Keys) -> Result<Value, Failure> {
    let list = Keyring::receive(&list_of_keys(core), &request.text, &keyring::root())?;
    Ok(json!({ "revision": list.revision }))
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
    let (stack, manifest) = request.open(core)?;
    let subject = &manifest.subject;
    let own = request.profile(&stack);
    let Some(offer) = manifest.best(&own) else {
        let others: Vec<_> = manifest.offers.iter().map(|offer| &offer.profile).collect();
        return Ok(json!({ "pipelines": 0, "missing": [], "others": others }));
    };
    let missing: Vec<Value> = (stack.missing(offer).iter())
        .map(|(_, pack)| {
            json!({
                "path": pack.path(subject),
                "sha256": pack.sha256,
                "bytes": pack.bytes,
            })
        })
        .collect();
    let pipelines = offer.packs.last().map_or(0, |pack| pack.pipelines);
    Ok(json!({
        "pipelines": pipelines,
        "fit": offer.fit(&own),
        "profile": offer.profile,
        "systems": offer.systems,
        "missing": missing,
    }))
}

/// Takes the packs, downloaded as `<folder>/<sha256>.foz`.
pub fn receive(core: &Core, request: &Request) -> Result<Value, Failure> {
    let (stack, manifest) = request.open(core)?;
    if let Some(offer) = manifest.best(&request.profile(&stack)) {
        let editor = request.library(core)?.editor()?;
        stack.receive(offer, manifest.revision, &editor, |pack| {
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
    let library = request.library(core)?;
    library.delete(&library.editor()?)?;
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
    fn the_shaders_of_a_running_game_are_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let core = core(folder.path());
        let game = Library::new(&core.layout().cache("0123abcd"));
        let editor = game.editor().unwrap();
        let answer = call(&core, "shaders/delete", &request());
        assert_eq!(answer["error"]["code"], "shaders-in-use");
        assert!(call(&core, "shaders/status", &request())["ok"].is_object());
        drop(editor);
        assert_eq!(call(&core, "shaders/delete", &request())["ok"], Value::Null);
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
        let keys = json!({ "text": request["manifest"] });
        let answer = call(&core, "shaders/keys", &keys);
        assert_eq!(answer["error"]["code"], "bad-signature");
        request["stack"] = json!("../..");
        let answer = call(&core, "shaders/offer", &request);
        assert_eq!(answer["error"]["code"], "bad-request");
    }
}

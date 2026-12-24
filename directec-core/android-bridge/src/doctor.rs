// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::core::{answer, check_name, Core, Failure, SessionRequest};
use directec_direct_doctor::{Device, Doctor, Error, Patient};
use directec_runtime::Target;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        match error {
            Error::Playing => Self::new("game-running", error),
            Error::Unknown => Self::new("not-found", error),
            Error::Io(error) => error.into(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct Visit {
    session: SessionRequest,
    folder: Option<PathBuf>,
    #[serde(default)]
    executable: String,
    is_32bit: bool,
    #[serde(default)]
    inspection: Map<String, Value>,
    #[serde(default)]
    offered: BTreeMap<String, Vec<String>>,
    symptom: Option<String>,
}

impl Visit {
    fn found(&self, name: &str) -> &Value {
        self.inspection.get(name).unwrap_or(&Value::Null)
    }
}

#[derive(Debug, Deserialize)]
pub struct Order {
    #[serde(flatten)]
    visit: Visit,
    cause: String,
    treatment: String,
    player: Map<String, Value>,
    now: u64,
}

#[derive(Debug, Deserialize)]
pub struct Undo {
    id: u64,
    player: Map<String, Value>,
}

#[derive(Debug, Deserialize)]
pub struct Verdict {
    id: u64,
    has_worked: bool,
    #[serde(flatten)]
    device: Device,
}

pub fn doctor(core: &Core) -> Doctor {
    let layout = core.layout();
    Doctor::new(layout.files.join("doctor"), layout.logs())
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn name_of(value: impl serde::Serialize) -> Result<String, Failure> {
    Ok(answer(value)?.as_str().unwrap_or_default().to_owned())
}

fn patient(core: &Core, visit: &Visit) -> Result<Patient, Failure> {
    let session = &visit.session;
    let mut offered = visit.offered.clone();
    for component in core.components()? {
        let known = offered.entry(name_of(component.info.kind)?).or_default();
        if !known.contains(&component.id) {
            known.push(component.id);
        }
    }
    let mut used = BTreeMap::new();
    if let Ok(stack) = core.stack(session) {
        for component in stack.used(&session.settings) {
            used.insert(name_of(component.info.kind)?, component.id.clone());
        }
    }
    let settings = match answer(&session.settings)? {
        Value::Object(settings) => settings,
        _ => Map::new(),
    };
    Ok(Patient {
        game: check_name(&session.fingerprint)?.to_owned(),
        folder: visit.folder.clone(),
        executable: visit.executable.clone(),
        is_32bit: visit.is_32bit,
        engine: text(visit.found("engine")),
        store: match session.target {
            Target::Steam { .. } => "steam",
            _ if session.epic.is_some() => "epic",
            _ => "",
        }
        .to_owned(),
        anti_cheats: (visit.found("anti_cheats").as_array())
            .map_or_else(Vec::new, |names| names.iter().map(text).collect()),
        settings,
        used,
        offered,
        device: Device {
            gpu: session.gpu.clone(),
            system: session.build.clone(),
        },
    })
}

pub fn consult(core: &Core, visit: &Visit) -> Result<Value, Failure> {
    let patient = patient(core, visit)?;
    answer(doctor(core).consult(&patient, visit.symptom.as_deref())?)
}

pub fn treat(core: &Core, order: &Order) -> Result<Value, Failure> {
    let patient = patient(core, &order.visit)?;
    let choice = (order.cause.as_str(), order.treatment.as_str());
    let symptom = order.visit.symptom.as_deref();
    answer(doctor(core).treat(&patient, symptom, choice, &order.player, order.now)?)
}

pub fn restore(core: &Core, undo: &Undo) -> Result<Value, Failure> {
    answer(doctor(core).restore(undo.id, &undo.player)?)
}

pub fn conclude(core: &Core, verdict: &Verdict) -> Result<Value, Failure> {
    answer(doctor(core).conclude(verdict.id, verdict.has_worked, &verdict.device)?)
}

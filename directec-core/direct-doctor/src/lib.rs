// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

mod files;
mod journal;
mod knowledge;
mod memory;
mod words;

pub use journal::{is_playing, End, Journal, Playing};
pub use knowledge::{Knowledge, Origin, Severity};
pub use memory::{Device, LARGEST};

use directec_direct_debug::{module_of, parse_line, Action, Level, Line, Source, Watcher};
use knowledge::{Case, Recipe};
use memory::{Episode, Memory};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use words::{sketch, words, Sketch};

const SHOWN: usize = 4;
const LOOKED_AT: usize = 200;
const WIDEST: usize = 240;
const LASTING: u64 = 60;
const VAGUE: [&str; 2] = ["crash", "stopped"];
const ILLEGAL: i32 = 4;
const KILL: i32 = 9;
const CLOSE: usize = 20;

#[derive(Debug)]
pub enum Error {
    Playing,
    Unknown,
    Io(io::Error),
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Playing => f.write_str("a game is running"),
            Self::Unknown => f.write_str("no such treatment"),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, Default)]
pub struct Patient {
    pub game: String,
    pub folder: Option<PathBuf>,
    pub executable: String,
    pub is_32bit: bool,
    pub engine: String,
    pub store: String,
    pub anti_cheats: Vec<String>,
    pub settings: Map<String, Value>,
    pub used: BTreeMap<String, String>,
    pub offered: BTreeMap<String, Vec<String>>,
    pub device: Device,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Certainty {
    Sure,
    Likely,
    Possible,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cause {
    pub id: String,
    pub origin: Origin,
    pub severity: Severity,
    pub certainty: Certainty,
    pub title: String,
    pub advice: String,
    pub evidence: Vec<String>,
    pub opens: Option<String>,
    pub treatments: Vec<Treatment>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Treatment {
    pub key: String,
    pub label: String,
    pub changes: Map<String, Value>,
    pub component: Option<Part>,
    pub module: Option<String>,
    pub files: Vec<String>,
    pub has_worked: bool,
    #[serde(skip)]
    paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub id: u64,
    pub game: String,
    pub cause: String,
    pub title: String,
    pub treatment: String,
    pub label: String,
    pub given: Map<String, Value>,
    pub before: BTreeMap<String, Option<Value>>,
    pub files: Vec<PathBuf>,
    pub words: Sketch,
    pub has_worked: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Consultation {
    pub has_log: bool,
    pub is_healthy: bool,
    pub causes: Vec<Cause>,
    pub treatments: Vec<Applied>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Applied {
    pub id: u64,
    pub title: String,
    pub treatment: String,
    pub label: String,
    pub has_worked: Option<bool>,
    pub is_tried: bool,
    pub files: Vec<String>,
}

pub type Changes = BTreeMap<String, Option<Value>>;

impl Patient {
    fn fact(&self, name: &str) -> Value {
        match name {
            "engine" => self.engine.as_str().into(),
            "store" => self.store.as_str().into(),
            setting => self.settings.get(setting).cloned().unwrap_or_default(),
        }
    }
}

#[derive(Debug)]
struct Proof {
    id: String,
    is_sure: bool,
    lines: Vec<String>,
}

#[derive(Debug, Default)]
struct Reading {
    proofs: Vec<Proof>,
    modules: BTreeMap<String, Option<String>>,
    others: Vec<(Source, String)>,
    query: HashSet<String>,
    tried: Option<(String, String, String)>,
    since: usize,
    fell_in: Option<(String, String)>,
    has_fallen: bool,
}

pub struct Doctor {
    knowledge: Knowledge,
    folder: PathBuf,
    logs: PathBuf,
}

impl Doctor {
    pub fn new(folder: impl Into<PathBuf>, logs: impl Into<PathBuf>) -> Self {
        Self {
            knowledge: Knowledge::builtin(),
            folder: folder.into(),
            logs: logs.into(),
        }
    }

    fn check_idle(&self) -> Result<(), Error> {
        match is_playing(&self.logs)? {
            true => Err(Error::Playing),
            false => Ok(()),
        }
    }

    pub fn consult(&self, patient: &Patient, symptom: Option<&str>) -> Result<Consultation, Error> {
        self.check_idle()?;
        let mut memory = self.memory(patient);
        let journal = Journal::read(&self.logs).filter(|journal| journal.game == patient.game);
        let mut records = self.records()?;
        let reading = match &journal {
            Some(_) => self.read_log()?,
            None => Reading::default(),
        };
        if let Some(journal) = &journal {
            self.judge(&mut records, &mut memory, journal, &reading);
            self.save_records(&records)?;
        }
        let causes = self.causes(patient, &mut memory, journal.as_ref(), &reading, symptom);
        memory.save(&self.folder, LARGEST)?;
        Ok(Consultation {
            has_log: journal.is_some(),
            is_healthy: journal.is_some() && causes.is_empty(),
            causes,
            treatments: records
                .iter()
                .rev()
                .filter(|record| record.game == patient.game)
                .map(|record| Applied {
                    id: record.id,
                    title: record.title.clone(),
                    treatment: record.treatment.clone(),
                    label: record.label.clone(),
                    has_worked: record.has_worked,
                    is_tried: journal.as_ref().is_some_and(|j| j.started > record.id),
                    files: names(&record.files),
                })
                .collect(),
        })
    }

    pub fn treat(
        &self,
        patient: &Patient,
        symptom: Option<&str>,
        (cause, treatment): (&str, &str),
        player: &Map<String, Value>,
        now: u64,
    ) -> Result<Changes, Error> {
        let consultation = self.consult(patient, symptom)?;
        let cause = consultation
            .causes
            .into_iter()
            .find(|known| known.id == cause)
            .ok_or(Error::Unknown)?;
        let treatment = cause
            .treatments
            .iter()
            .find(|known| known.key == treatment)
            .ok_or(Error::Unknown)?;

        let mut player = player.clone();
        let mut changes = Changes::new();
        let mut records = self.records()?;
        let is_useless =
            |record: &Record| record.game == patient.game && record.has_worked == Some(false);
        while let Some(index) = records.iter().rposition(is_useless) {
            let undone = undo(&mut records, index, &player)?;
            apply(&mut player, &undone);
            changes.extend(undone);
            self.save_records(&records)?;
        }

        let mut given = treatment.changes.clone();
        if let Some(module) = &treatment.module {
            let mut modules = match player.get("modules") {
                Some(Value::Object(modules)) => modules.clone(),
                _ => Map::new(),
            };
            modules.insert(module.clone(), true.into());
            given.insert("modules".into(), modules.into());
        }
        let before = given
            .keys()
            .map(|key| (key.clone(), player.get(key).cloned()))
            .collect();
        let words = match self.read_log() {
            Ok(reading) if consultation.has_log => sketch(&reading.query),
            _ => Sketch::new(),
        };
        records.push(Record {
            id: records.last().map_or(now, |last| now.max(last.id + 1)),
            game: patient.game.clone(),
            cause: cause.id.clone(),
            title: cause.title.clone(),
            treatment: treatment.key.clone(),
            label: treatment.label.clone(),
            given: given.clone(),
            before,
            files: treatment.paths.clone(),
            words,
            has_worked: None,
        });
        self.save_records(&records)?;
        if let Err(error) = files::set_aside(&treatment.paths) {
            records.pop();
            self.save_records(&records)?;
            return Err(error.into());
        }
        changes.extend(given.into_iter().map(|(key, value)| (key, Some(value))));
        Ok(changes)
    }

    pub fn restore(&self, id: u64, player: &Map<String, Value>) -> Result<Changes, Error> {
        self.check_idle()?;
        let mut records = self.records()?;
        let index = position(&records, id)?;
        let changes = undo(&mut records, index, player)?;
        self.save_records(&records)?;
        Ok(changes)
    }

    pub fn conclude(&self, id: u64, has_worked: bool, device: &Device) -> Result<(), Error> {
        self.check_idle()?;
        let mut records = self.records()?;
        let index = position(&records, id)?;
        let record = &mut records[index];
        record.has_worked = Some(has_worked);
        let mut memory = Memory::open(&self.folder, device, self.knowledge.revision);
        memory.learn(episode(record, has_worked));
        memory.save(&self.folder, LARGEST)?;
        Ok(self.save_records(&records)?)
    }

    pub fn forget(&self, game: &str) -> Result<(), Error> {
        self.check_idle()?;
        let mut records = self.records()?;
        for record in records.iter().filter(|record| record.game == game) {
            files::put_back(&record.files)?;
        }
        records.retain(|record| record.game != game);
        Ok(self.save_records(&records)?)
    }

    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_file(memory::file(&self.folder)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    pub fn size(&self) -> u64 {
        fs::metadata(memory::file(&self.folder)).map_or(0, |file| file.len())
    }

    fn memory(&self, patient: &Patient) -> Memory {
        Memory::open(&self.folder, &patient.device, self.knowledge.revision)
    }

    fn records(&self) -> io::Result<Vec<Record>> {
        match fs::read(self.folder.join("treatments.json")) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    fn save_records(&self, records: &[Record]) -> io::Result<()> {
        files::write(&self.folder.join("treatments.json"), &records)
    }

    fn read_log(&self) -> io::Result<Reading> {
        match File::open(self.logs.join("session.log")) {
            Ok(file) => self.read(BufReader::new(file)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Reading::default()),
            Err(error) => Err(error),
        }
    }

    fn read(&self, mut log: impl BufRead) -> io::Result<Reading> {
        let mut reading = Reading::default();
        let mut raw = Vec::new();
        let mut seen = HashSet::new();
        let mut watcher = Watcher::default();
        let mut is_helper_down = false;
        loop {
            raw.clear();
            if log.read_until(b'\n', &mut raw)? == 0 {
                return Ok(reading);
            }
            let text = String::from_utf8_lossy(&raw);
            let text = text.trim();
            reading.since += usize::from(!reading.has_fallen);
            if reading.fell_in.is_none() && !is_helper_down {
                reading.fell_in = fallen_module(text).map(|name| (name, shorten(text)));
            }
            let line = parse_line(text);
            let finding = watcher.examine(&line);
            if line.source == Source::Program {
                if let Some(case) = self.knowledge.of_program(line.text) {
                    prove(&mut reading, case.id.clone(), false, shorten(text));
                }
            }
            let is_quiet = line.level < Level::Warning || line.source == Source::Program;
            if finding.is_none() && is_quiet {
                continue;
            }
            if text.ends_with("starting debugger...") {
                is_helper_down = finding.as_ref().is_some_and(|f| f.id == "helper-crash");
                reading.has_fallen |= !is_helper_down;
            }
            if !watcher.is_about_game(&line) || self.knowledge.is_harmless(line.text) {
                continue;
            }
            if let Some((name, status)) = tried(&line) {
                if !self.knowledge.is_optional(&name) {
                    let module = module_of(&name).map(str::to_owned);
                    reading.modules.insert(format!("missing-{name}"), module);
                    reading.tried = Some((name, status, shorten(text)));
                    reading.since = 0;
                }
            }
            let is_sure = (finding.as_ref())
                .is_none_or(|finding| finding.severity == directec_direct_debug::Severity::Fatal);
            let case = match &finding {
                Some(finding) if finding.id.starts_with("missing-") => Some(finding.id.clone()),
                Some(finding) => self.knowledge.of_finding(&finding.id).map(|c| c.id.clone()),
                None => self
                    .knowledge
                    .of_line(line.text)
                    .map(|case| case.id.clone()),
            };
            if let Some(id) = case {
                if let Some(finding) = finding.filter(|_| id.starts_with("missing-")) {
                    let module = match finding.action {
                        Some(Action::InstallRedistributable { name }) => Some(name),
                        _ => None,
                    };
                    reading.modules.insert(id.clone(), module);
                }
                prove(&mut reading, id, is_sure, shorten(text));
            }
            if line.level < Level::Error || seen.len() >= LOOKED_AT {
                continue;
            }
            let found: Vec<String> = words(line.channel).chain(words(line.text)).collect();
            if seen.insert(sketch(&found)) {
                reading.query.extend(found);
                reading.others.push((line.source, shorten(text)));
            }
        }
    }

    fn causes(
        &self,
        patient: &Patient,
        memory: &mut Memory,
        journal: Option<&Journal>,
        reading: &Reading,
        symptom: Option<&str>,
    ) -> Vec<Cause> {
        let end = journal.and_then(|journal| journal.end.as_ref());
        let has_lasted = end.is_some_and(|end| end.seconds >= LASTING);
        let own_end = end.filter(|end| !end.is_closed);
        let went_well = end.is_some_and(|end| has_gone_well(end, reading));
        let is_silent = end.is_some_and(|end| {
            !has_lasted && !end.is_closed && end.has_shown == Some(false) && end.code == Some(0)
        });
        let is_over = |id: &str| {
            went_well && symptom.is_none() && self.knowledge.case(id).is_some_and(|c| c.early)
        };
        let is_library = |id: &str| id.starts_with("missing-");
        let has_failed = own_end.is_some_and(|end| {
            end.signal.is_some_and(is_crash) || (!has_lasted && end.code.is_some_and(|c| c != 0))
        }) || is_silent
            || (reading.proofs.iter())
                .any(|proof| proof.is_sure && !is_library(&proof.id) && !is_over(&proof.id));
        let mut found: Vec<(String, Certainty, Vec<String>)> = Vec::new();
        let mut guesses = HashSet::new();
        for Proof { id, is_sure, lines } in &reading.proofs {
            if is_over(id) {
                continue;
            }
            let certainty = match is_library(id) {
                true if !has_lasted && (*is_sure || has_failed) => Certainty::Sure,
                false if *is_sure => Certainty::Sure,
                _ if has_failed || symptom.is_some() => Certainty::Likely,
                _ => continue,
            };
            found.push((id.clone(), certainty, lines.clone()));
        }
        if let Some(error) = end.and_then(|end| end.error.clone()) {
            found.push(("not-started".into(), Certainty::Sure, vec![error]));
        }
        let is_killed =
            own_end.is_some_and(|end| end.signal == Some(KILL) && end.has_shown.is_some());
        if journal.is_some() && end.is_none() || is_killed {
            found.push(("killed".into(), Certainty::Likely, Vec::new()));
        }
        let is_new = !found.iter().any(|(id, ..)| id == "illegal-instruction");
        if is_new && own_end.is_some_and(|end| end.signal == Some(ILLEGAL)) {
            found.push(("illegal-instruction".into(), Certainty::Sure, Vec::new()));
        }
        let code = own_end.filter(|_| found.is_empty() && !has_lasted);
        let hint = match code.and_then(|end| end.code) {
            Some(0x1d) => Some("illegal-instruction"),
            Some(0x42) => Some("module-refused"),
            Some(0x7b) => Some("wrong-architecture"),
            _ => None,
        };
        if let Some(id) = hint {
            found.push((id.into(), Certainty::Likely, Vec::new()));
        }
        let is_vague = |id: &str| VAGUE.contains(&id);
        let is_alone = found.iter().all(|(id, ..)| is_vague(id));
        if let Some((name, status, line)) = reading
            .tried
            .as_ref()
            .filter(|_| has_failed && !went_well && is_alone && reading.since <= CLOSE)
        {
            let id = match status.as_str() {
                "c0000135" => format!("missing-{name}"),
                _ => "wrong-architecture".to_owned(),
            };
            found.push((id, Certainty::Likely, vec![line.clone()]));
        }
        let has_crashed = own_end.is_some_and(|end| end.signal.is_some_and(is_crash));
        if has_crashed {
            match found.iter_mut().find(|(id, ..)| id == "crash") {
                Some((_, certainty, _)) => *certainty = Certainty::Sure,
                None => found.push(("crash".into(), Certainty::Sure, Vec::new())),
            }
        }
        let has_stopped = has_failed || !found.is_empty() || symptom == Some("no-start");
        if let Some(folder) = patient.folder.as_ref().filter(|folder| {
            has_stopped && !has_lasted && files::is_partial(folder, &patient.executable)
        }) {
            let place = folder.display().to_string();
            found.push(("wrong-folder".into(), Certainty::Likely, vec![place]));
        }
        if has_failed && found.is_empty() {
            found.push(("stopped".into(), Certainty::Likely, Vec::new()));
        }
        let is_barred = !has_lasted && (!found.is_empty() || symptom == Some("no-start"));
        let is_known = found.iter().any(|(id, ..)| id == "anti-cheat");
        if is_barred && !is_known && patient.anti_cheats.iter().any(|name| name != "denuvo") {
            found.push(("anti-cheat".into(), Certainty::Likely, Vec::new()));
        }
        let is_ill = symptom.is_some() || !found.is_empty();
        let may_touch = !found.iter().any(|(id, ..)| id == "wrong-folder")
            && patient.anti_cheats.iter().all(|name| name == "denuvo");
        let own_files = match &patient.folder {
            Some(folder) if is_ill && may_touch => files::own_graphics(folder, &patient.executable),
            _ => Vec::new(),
        };
        if !own_files.is_empty() {
            let names = names(&own_files);
            let named = found.iter().filter(|(id, ..)| id == "module-refused");
            let is_named = named.flat_map(|(_, _, lines)| lines).any(|line| {
                let line = line.to_lowercase();
                names.iter().any(|name| line.contains(&name.to_lowercase()))
            });
            let certainty = if is_named {
                Certainty::Sure
            } else {
                Certainty::Likely
            };
            found.push(("own-graphics".into(), certainty, names));
        }
        if is_ill && reading.proofs.iter().all(|proof| proof.id == "crash") {
            for id in self.guess(memory, reading) {
                if !found.iter().any(|(known, ..)| *known == id) {
                    guesses.insert(id.clone());
                    let lines = reading.others.iter().take(SHOWN);
                    let lines = lines.map(|(_, line)| line.clone()).collect();
                    found.push((id, Certainty::Likely, lines));
                }
            }
        }
        if let Some(symptom) = symptom {
            for case in &self.knowledge.cases {
                let is_known = found.iter().any(|(id, ..)| *id == case.id);
                if !is_known && case.symptoms.iter().any(|known| known == symptom) {
                    found.push((case.id.clone(), Certainty::Possible, Vec::new()));
                }
            }
        }

        let rank = |id: &str| self.knowledge.cases.iter().position(|case| case.id == id);
        let fits = |id: &str| {
            let case = self.knowledge.case(id);
            symptom.is_some_and(|s| case.is_some_and(|c| c.symptoms.iter().any(|k| k == s)))
        };
        let doubt = |id: &str, certainty: Certainty| match self.knowledge.case(id) {
            Some(case) if certainty == Certainty::Possible => {
                (!case.signs.is_empty(), case.symptoms.len())
            }
            _ => (false, 0),
        };
        let has_fallen =
            (found.iter()).any(|(id, sure, _)| id == "crash" && *sure == Certainty::Sure);
        found.sort_by_key(|(id, certainty, _)| {
            let is_suspect = has_fallen && matches!(id.as_str(), "own-graphics" | "anti-cheat");
            let weight = match certainty {
                Certainty::Possible => 6,
                _ if guesses.contains(id) => 4,
                Certainty::Sure if id == "crash" => 2,
                Certainty::Likely if is_vague(id) => 5,
                Certainty::Likely if is_suspect => 3,
                Certainty::Sure => 0,
                Certainty::Likely => 1,
            };
            let is_other = weight > 0 && !fits(id);
            (weight, is_other, doubt(id, *certainty), rank(id))
        });
        found
            .into_iter()
            .filter_map(|(id, certainty, evidence)| {
                let context = (patient, &*memory, own_files.as_slice());
                match self.knowledge.case(&id) {
                    Some(case) => Some(self.cause(case, certainty, evidence, reading, context)),
                    None => missing(id, certainty, evidence, reading, patient, memory),
                }
            })
            .collect()
    }

    fn guess(&self, memory: &mut Memory, reading: &Reading) -> Vec<String> {
        const GUESSES: usize = 2;
        let words = sketch(&reading.query);
        if words.is_empty() {
            return Vec::new();
        }
        if let Some(cause) = memory.recall(&words) {
            return vec![cause.to_owned()];
        }
        if let Some(causes) = memory.answer(&words) {
            return causes.to_vec();
        }
        let causes: Vec<String> = self
            .knowledge
            .search(&reading.query)
            .into_iter()
            .take(GUESSES)
            .map(|case| case.id.clone())
            .collect();
        memory.keep_answer(words, causes.clone());
        causes
    }

    fn cause(
        &self,
        case: &Case,
        certainty: Certainty,
        mut evidence: Vec<String>,
        reading: &Reading,
        (patient, memory, own_files): (&Patient, &Memory, &[PathBuf]),
    ) -> Cause {
        let mut culprit = None;
        if let Some((module, line)) = reading.fell_in.as_ref().filter(|_| case.id == "crash") {
            culprit = origin_of(module);
            evidence.insert(0, line.clone());
            evidence.truncate(SHOWN);
        }
        let other = Recipe::Other {
            other: "vkd3d".to_owned(),
        };
        let is_of_vkd3d = evidence.iter().any(|line| line.contains("vkd3d"));
        let mut treatments: Vec<Treatment> = case
            .treatments
            .iter()
            .map(|recipe| match recipe {
                Recipe::Other { other: kind } if is_of_vkd3d && kind == "dxvk" => &other,
                _ => recipe,
            })
            .filter_map(|recipe| self.treatment(recipe, &case.id, patient, memory, own_files))
            .collect();
        let mut known = HashSet::new();
        treatments.retain(|treatment| known.insert(treatment.key.clone()));
        for treatment in &mut treatments {
            treatment.has_worked = memory.successes(&case.id, &treatment.key) > 0;
        }
        treatments.sort_by_key(|treatment| {
            let successes = memory.successes(&case.id, &treatment.key);
            let is_aimed = culprit.is_some_and(|culprit| aims_at(treatment, culprit));
            (std::cmp::Reverse(successes), !is_aimed)
        });
        Cause {
            id: case.id.clone(),
            origin: culprit.unwrap_or(case.origin),
            severity: case.severity,
            certainty,
            title: case.title.clone(),
            advice: case.advice.clone(),
            evidence,
            opens: case.opens.clone(),
            treatments,
        }
    }

    fn treatment(
        &self,
        recipe: &Recipe,
        cause: &str,
        patient: &Patient,
        memory: &Memory,
        own_files: &[PathBuf],
    ) -> Option<Treatment> {
        let is_new = |key: &str| !memory.has_failed(&patient.game, cause, key);
        match recipe {
            Recipe::Settings {
                label,
                set,
                needs,
                bits,
                when,
            } => {
                let own_bits = if patient.is_32bit { 32 } else { 64 };
                if bits.is_some_and(|bits| bits != own_bits)
                    || (when.iter()).any(|(name, values)| !values.contains(&patient.fact(name)))
                    || (set.iter()).all(|(key, value)| patient.settings.get(key) == Some(value))
                {
                    return None;
                }
                let component = match needs {
                    Some(kind) => Some(self.part(kind, patient, &|_| true)?),
                    None => None,
                };
                let key: Vec<String> = set.iter().map(|(k, v)| format!("{k}={v}")).collect();
                let key = key.join(",");
                is_new(&key).then(|| Treatment {
                    key,
                    label: label.clone(),
                    changes: set.clone(),
                    component,
                    ..Treatment::default()
                })
            }
            Recipe::Other { other } => {
                let used = patient.used.get(other);
                if used.is_none() && other != "gpu-driver" {
                    return None;
                }
                let used = used.map_or("system", String::as_str);
                let key = |id: &str| format!("{other}={id}");
                let part = self.part(other, patient, &|id| id != used && is_new(&key(id)))?;
                Some(Treatment {
                    key: key(&part.id),
                    changes: Map::from_iter([(other.replace('-', "_"), json!(part.id))]),
                    component: Some(part).filter(|part| part.id != "system"),
                    ..Treatment::default()
                })
            }
            Recipe::SetAside { .. } => {
                let key = "set-aside";
                (!own_files.is_empty() && is_new(key)).then(|| Treatment {
                    key: key.into(),
                    files: names(own_files),
                    paths: own_files.to_vec(),
                    ..Treatment::default()
                })
            }
        }
    }

    fn part(&self, kind: &str, patient: &Patient, suits: &dyn Fn(&str) -> bool) -> Option<Part> {
        let offered = patient.offered.get(kind).map_or(&[][..], Vec::as_slice);
        let first = self
            .knowledge
            .first
            .get(kind)
            .map_or(&[][..], Vec::as_slice);
        let system = (kind == "gpu-driver").then(|| "system".to_owned());
        first
            .iter()
            .filter(|id| offered.contains(id))
            .chain(offered)
            .chain(&system)
            .filter(|id| !self.knowledge.never.contains(id))
            .find(|id| suits(id))
            .map(|id| Part {
                kind: kind.to_owned(),
                id: id.clone(),
            })
    }

    fn judge(
        &self,
        records: &mut [Record],
        memory: &mut Memory,
        journal: &Journal,
        reading: &Reading,
    ) {
        let end = journal.end.as_ref();
        let is_over = |id: &str| {
            end.is_some_and(|end| has_gone_well(end, reading))
                && self.knowledge.case(id).is_some_and(|case| case.early)
        };
        let has_cause = |id: &str| reading.proofs.iter().any(|p| p.id == id) && !is_over(id);
        let went_well = end.is_some_and(|end| {
            let is_killed = end.signal == Some(KILL) && !end.is_closed && end.has_shown.is_some();
            let has_fallen = end.signal.is_some_and(is_crash) || is_killed;
            end.error.is_none() && !has_fallen && end.seconds >= LASTING
        });
        for record in records.iter_mut().filter(|record| {
            record.has_worked.is_none()
                && record.game == journal.game
                && record.id < journal.started
        }) {
            let has_fallen =
                record.cause == "crash" && end.is_some_and(|end| end.signal.is_some_and(is_crash));
            let was_seen = record.cause.starts_with("missing-")
                || self
                    .knowledge
                    .case(&record.cause)
                    .is_some_and(|case| case.symptoms.is_empty())
                || record.cause == "crash";
            let has_worked = if has_cause(&record.cause) || has_fallen {
                false
            } else if was_seen && went_well {
                true
            } else {
                continue;
            };
            record.has_worked = Some(has_worked);
            memory.learn(episode(record, has_worked));
        }
    }
}

fn episode(record: &Record, has_worked: bool) -> Episode {
    Episode {
        game: record.game.clone(),
        cause: record.cause.clone(),
        treatment: record.treatment.clone(),
        has_worked,
        words: record.words.clone(),
    }
}

fn position(records: &[Record], id: u64) -> Result<usize, Error> {
    let found = records.iter().position(|record| record.id == id);
    found.ok_or(Error::Unknown)
}

fn apply(player: &mut Map<String, Value>, changes: &Changes) {
    for (key, value) in changes {
        match value {
            Some(value) => player.insert(key.clone(), value.clone()),
            None => player.remove(key),
        };
    }
}

fn undo(
    records: &mut Vec<Record>,
    index: usize,
    player: &Map<String, Value>,
) -> io::Result<Changes> {
    files::put_back(&records[index].files)?;
    let record = records.remove(index);
    let mut changes = Changes::new();
    for (key, before) in record.before {
        let later = records[index..]
            .iter_mut()
            .filter(|later| later.game == record.game)
            .find_map(|later| later.before.get_mut(&key));
        if let Some(later) = later {
            *later = before;
        } else if player.get(&key) == record.given.get(&key) {
            changes.insert(key, before);
        }
    }
    Ok(changes)
}

fn missing(
    id: String,
    certainty: Certainty,
    evidence: Vec<String>,
    reading: &Reading,
    patient: &Patient,
    memory: &Memory,
) -> Option<Cause> {
    let name = id.strip_prefix("missing-")?;
    let module = reading.modules.get(&id)?.clone();
    let key = module.as_ref().map(|module| format!("module={module}"));
    let is_used = |module: &str| {
        patient
            .settings
            .get("modules")
            .is_some_and(|m| m[module] == true)
    };
    let treatments = module
        .iter()
        .zip(key)
        .filter(|(module, key)| !is_used(module) && !memory.has_failed(&patient.game, &id, key))
        .map(|(module, key)| Treatment {
            has_worked: memory.successes(&id, &key) > 0,
            key,
            module: Some(module.clone()),
            ..Treatment::default()
        })
        .collect();
    Some(Cause {
        origin: Origin::Game,
        severity: Severity::Fatal,
        certainty,
        title: format!("Bibliothèque manquante : {name}"),
        advice: match module {
            Some(_) => "Installe-la depuis les modules Windows de ce jeu.",
            None => "Ce fichier fait normalement partie du jeu. Vérifie que tout le dossier a été importé.",
        }
        .into(),
        evidence,
        opens: None,
        treatments,
        id,
    })
}

fn has_gone_well(end: &End, reading: &Reading) -> bool {
    let is_fine = end.error.is_none() && end.signal.is_none() && end.code.is_none_or(|c| c == 0);
    let is_seen = end.has_shown != Some(false);
    end.seconds >= LASTING && is_seen && !reading.has_fallen && (end.is_closed || is_fine)
}

fn prove(reading: &mut Reading, id: String, is_sure: bool, line: String) {
    match reading.proofs.iter_mut().find(|proof| proof.id == id) {
        Some(proof) => {
            proof.is_sure |= is_sure;
            if proof.lines.len() < SHOWN && !proof.lines.contains(&line) {
                proof.lines.push(line);
            }
        }
        None => reading.proofs.push(Proof {
            id,
            is_sure,
            lines: vec![line],
        }),
    }
}

fn tried(line: &Line<'_>) -> Option<(String, String)> {
    const ANSWERS: [&str; 9] = [
        "c0000135", "c000007b", "c000012f", "c0000020", "c0000221", "c000011b", "c000012e",
        "c0000130", "c0000131",
    ];
    let (_, rest) = line.text.split_once("Failed to load module L\"")?;
    let (path, status) = rest.split_once("\"; status=")?;
    let name = path.rsplit(['\\', '/']).next()?.to_lowercase();
    let is_library = !name.contains(".exe");
    let is_known = line.channel == "module" && is_library && ANSWERS.contains(&status);
    is_known.then(|| (name, status.to_owned()))
}

fn fallen_module(text: &str) -> Option<String> {
    let rest = text.strip_prefix("=>0 ")?;
    let (_, module) = rest.rsplit_once(" in ")?;
    let name = module.split_whitespace().next()?.to_lowercase();
    Some(name.trim_end_matches(".dll").to_owned())
}

fn origin_of(module: &str) -> Option<Origin> {
    Some(match module {
        "d3d8" | "d3d9" | "d3d10core" | "d3d11" | "dxgi" => Origin::Dxvk,
        "d3d12" | "d3d12core" => Origin::Vkd3d,
        "winewayland" | "win32u" | "winegstreamer" | "mfplat" | "quartz" => Origin::Wine,
        name if name.contains("vulkan") => Origin::Driver,
        name if name.contains("fex") || name.contains("box64") => Origin::Translator,
        _ => return None,
    })
}

fn aims_at(treatment: &Treatment, origin: Origin) -> bool {
    let kind = treatment.key.split('=').next().unwrap_or_default();
    match origin {
        Origin::Dxvk => kind == "dxvk" || kind == "set-aside",
        Origin::Vkd3d => kind == "vkd3d",
        Origin::Driver => kind == "gpu-driver",
        Origin::Translator => matches!(kind, "fex" | "translation_preset" | "translator32"),
        _ => false,
    }
}

fn is_crash(signal: i32) -> bool {
    signal != 15 && signal != 9
}

fn names(files: &[PathBuf]) -> Vec<String> {
    let name = |file: &PathBuf| Path::file_name(file).map(|name| name.to_string_lossy().into());
    files.iter().filter_map(name).collect()
}

fn shorten(text: &str) -> String {
    match text.char_indices().nth(WIDEST) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

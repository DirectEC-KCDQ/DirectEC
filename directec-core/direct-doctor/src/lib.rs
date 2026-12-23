// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Direct'Doctor: finds why the last game failed, proposes a treatment, applies it, and
//! undoes it when it did not help.
//!
//! Everything happens on the phone, without network. It only works when the player asks for
//! it and no game runs, see [`Playing`].
//!
//! 1. The log is read again. Signs known for sure come first ([`Knowledge`]), then errors
//!    that look like ones cured here before ([`Memory`]), then the closest texts.
//! 2. Treatments that failed on this phone are not proposed again; those that worked come
//!    first.
//! 3. Each one is written down before it is applied, so that it can always be undone.

mod files;
mod journal;
mod knowledge;
mod memory;
mod words;

pub use journal::{is_playing, End, Journal, Playing};
pub use knowledge::{Knowledge, Origin, Severity};
pub use memory::{Device, LARGEST};

use directec_direct_debug::{diagnose, parse_line, Action, Level, Source};
use knowledge::{Case, Recipe};
use memory::{Episode, Memory};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use words::{sketch, words, Sketch};

/// Lines shown for a cause.
const SHOWN: usize = 4;
/// Different errors looked at when none is known.
const LOOKED_AT: usize = 200;
const WIDEST: usize = 240;
/// A game that lasted this long is not dying at its start any more.
const LASTING: u64 = 60;

#[derive(Debug)]
pub enum Error {
    /// A game runs.
    Playing,
    /// The treatment is not possible any more.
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

/// The game looked at, and what it would start with now.
#[derive(Debug, Clone, Default)]
pub struct Patient {
    /// Fingerprint.
    pub game: String,
    pub folder: Option<PathBuf>,
    /// From the folder.
    pub executable: String,
    pub is_32bit: bool,
    pub settings: Map<String, Value>,
    /// Identifiers by kind.
    pub used: BTreeMap<String, String>,
    /// What can be installed, or is.
    pub offered: BTreeMap<String, Vec<String>>,
    pub device: Device,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Certainty {
    /// Written in the log.
    Sure,
    /// Looks like something known, or cured before.
    Likely,
    /// What usually gives these symptoms.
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

/// One change that may help.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Treatment {
    pub key: String,
    /// Empty when the rest says it all.
    pub label: String,
    /// Settings, with their new values.
    pub changes: Map<String, Value>,
    /// To be installed first if it is not.
    pub component: Option<Part>,
    /// Name in `windows-modules.json`.
    pub module: Option<String>,
    /// Names of the files of the game set aside.
    pub files: Vec<String>,
    /// It cured the same cause on this phone.
    pub has_worked: bool,
    #[serde(skip)]
    paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub kind: String,
    pub id: String,
}

/// A treatment that was applied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// Milliseconds since 1970.
    pub id: u64,
    pub game: String,
    pub cause: String,
    pub title: String,
    pub treatment: String,
    pub label: String,
    /// Settings of the player it gave, and what they were. `None` was the choice of DirectEC.
    pub given: Map<String, Value>,
    pub before: BTreeMap<String, Option<Value>>,
    pub files: Vec<PathBuf>,
    pub words: Sketch,
    /// Whether it helped, once known.
    pub has_worked: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Consultation {
    /// The last session was one of this game.
    pub has_log: bool,
    /// The log shows nothing wrong.
    pub is_healthy: bool,
    pub causes: Vec<Cause>,
    /// Treatments of this game, the last one first.
    pub treatments: Vec<Applied>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Applied {
    pub id: u64,
    pub title: String,
    pub treatment: String,
    pub label: String,
    pub has_worked: Option<bool>,
    /// The game was started since: the player can tell.
    pub is_tried: bool,
    pub files: Vec<String>,
}

/// Settings of the player to change; `None` gives the choice back to DirectEC.
pub type Changes = BTreeMap<String, Option<Value>>;

/// What the errors of a session say.
#[derive(Debug, Default)]
struct Reading {
    /// Evidence by case, `missing-*` included.
    proofs: Vec<(String, Vec<String>)>,
    modules: BTreeMap<String, Option<String>>,
    /// Errors without a known sign.
    others: Vec<(Source, String)>,
    query: HashSet<String>,
    /// Where the program was when it fell.
    fell_in: Option<(String, String)>,
}

pub struct Doctor {
    knowledge: Knowledge,
    /// Memory and records.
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

    /// Looks for what is wrong. `symptom` is what the player sees, if they said it.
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

    /// Applies a treatment of the last consultation. Those that failed for this game are
    /// undone first, so that useless changes never pile up. `player` is what the player
    /// chose so far.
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
        // Written first: a phone that turns off now can still be put back.
        self.save_records(&records)?;
        if let Err(error) = files::set_aside(&treatment.paths) {
            records.pop();
            self.save_records(&records)?;
            return Err(error.into());
        }
        changes.extend(given.into_iter().map(|(key, value)| (key, Some(value))));
        Ok(changes)
    }

    /// Puts everything back as it was before a treatment, but for what the player changed
    /// since.
    pub fn restore(&self, id: u64, player: &Map<String, Value>) -> Result<Changes, Error> {
        self.check_idle()?;
        let mut records = self.records()?;
        let index = position(&records, id)?;
        let changes = undo(&mut records, index, player)?;
        self.save_records(&records)?;
        Ok(changes)
    }

    /// The player tells whether a treatment helped.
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

    /// A game leaves DirectEC: its files are put back, and its records go away.
    pub fn forget(&self, game: &str) -> Result<(), Error> {
        self.check_idle()?;
        let mut records = self.records()?;
        for record in records.iter().filter(|record| record.game == game) {
            // Its folder may be gone.
            files::put_back(&record.files)?;
        }
        records.retain(|record| record.game != game);
        Ok(self.save_records(&records)?)
    }

    /// Forgets what was learnt. Treatments can still be undone.
    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_file(memory::file(&self.folder)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Bytes [`Self::clear`] gives back.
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
        loop {
            raw.clear();
            if log.read_until(b'\n', &mut raw)? == 0 {
                return Ok(reading);
            }
            let text = String::from_utf8_lossy(&raw);
            let text = text.trim();
            if reading.fell_in.is_none() {
                reading.fell_in = fallen_module(text).map(|name| (name, shorten(text)));
            }
            let line = parse_line(text);
            if line.level < Level::Warning || line.source == Source::Program {
                continue;
            }
            let finding = diagnose(&line);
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
                let line = shorten(text);
                match reading.proofs.iter_mut().find(|(known, _)| *known == id) {
                    Some((_, lines)) if lines.len() < SHOWN && !lines.contains(&line) => {
                        lines.push(line);
                    }
                    Some(_) => {}
                    None => reading.proofs.push((id, vec![line])),
                }
            }
            if line.level < Level::Error || seen.len() >= LOOKED_AT {
                continue;
            }
            let found: Vec<String> = words(line.channel).chain(words(line.text)).collect();
            // The same error with other numbers says nothing new.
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
        let mut found: Vec<(String, Certainty, Vec<String>)> = reading
            .proofs
            .iter()
            .map(|(id, lines)| (id.clone(), Certainty::Sure, lines.clone()))
            .collect();
        let end = journal.and_then(|journal| journal.end.as_ref());
        if let Some(error) = end.and_then(|end| end.error.clone()) {
            found.push(("not-started".into(), Certainty::Sure, vec![error]));
        }
        if journal.is_some() && end.is_none() {
            found.push(("killed".into(), Certainty::Likely, Vec::new()));
        }
        let has_crashed = end.is_some_and(|end| end.signal.is_some_and(is_crash));
        if has_crashed && !found.iter().any(|(id, ..)| id == "crash") {
            found.push(("crash".into(), Certainty::Sure, Vec::new()));
        }
        // Errors are common in a game that works: they are only looked at when it does not.
        let is_ill = symptom.is_some() || !found.is_empty();
        let own_files = match &patient.folder {
            Some(folder) if is_ill => files::own_graphics(folder, &patient.executable),
            _ => Vec::new(),
        };
        if !own_files.is_empty() {
            found.push(("own-graphics".into(), Certainty::Likely, names(&own_files)));
        }
        if is_ill && reading.proofs.iter().all(|(id, _)| id == "crash") {
            for id in self.guess(memory, reading) {
                if !found.iter().any(|(known, ..)| *known == id) {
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
        // Missing files have no rank, and come first: nothing works without them.
        found.sort_by_key(|(id, certainty, _)| (*certainty, !fits(id), rank(id)));
        found
            .into_iter()
            .filter_map(|(id, certainty, evidence)| {
                let context = (patient, &*memory, own_files.as_slice());
                match self.knowledge.case(&id) {
                    Some(case) => Some(self.cause(case, certainty, evidence, reading, context)),
                    None => missing(id, evidence, reading, patient, memory),
                }
            })
            .collect()
    }

    /// For errors without a sign: what cured them before, or the closest texts. Kept, so
    /// that the same errors are answered at once.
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
        let mut treatments: Vec<Treatment> = case
            .treatments
            .iter()
            .filter_map(|recipe| self.treatment(recipe, &case.id, patient, memory, own_files))
            .collect();
        for treatment in &mut treatments {
            treatment.has_worked = memory.successes(&case.id, &treatment.key) > 0;
        }
        // Stable: the order of the knowledge decides between equals.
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

    /// `None` if it would change nothing, is not possible, or failed before.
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
            } => {
                let own_bits = if patient.is_32bit { 32 } else { 64 };
                if bits.is_some_and(|bits| bits != own_bits)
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
                // Not a part of this game: another version would change nothing.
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
                    // The driver of the phone is always there.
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

    /// The best version of a kind among those that suit.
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

    /// What the last session says about the treatments given before it. The log only proves
    /// something for causes it has signs of; the player tells about the others.
    fn judge(
        &self,
        records: &mut [Record],
        memory: &mut Memory,
        journal: &Journal,
        reading: &Reading,
    ) {
        let has_cause = |id: &str| reading.proofs.iter().any(|(known, _)| known == id);
        let end = journal.end.as_ref();
        let went_well = end.is_some_and(|end| {
            end.error.is_none() && !end.signal.is_some_and(is_crash) && end.seconds >= LASTING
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

/// Removes a record, and tells the settings to put back.
fn undo(
    records: &mut Vec<Record>,
    index: usize,
    player: &Map<String, Value>,
) -> io::Result<Changes> {
    files::put_back(&records[index].files)?;
    let record = records.remove(index);
    let mut changes = Changes::new();
    for (key, before) in record.before {
        // A later treatment changed it again: it is the one that will put it back.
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

/// A library the game asks for and does not find.
fn missing(
    id: String,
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
        certainty: Certainty::Sure,
        title: format!("Bibliothèque manquante : {name}"),
        advice: match module {
            Some(_) => "Microsoft la fournit : installe-la depuis les modules Windows de ce jeu.",
            None => "Ce fichier fait normalement partie du jeu. Vérifie que tout le dossier a été importé.",
        }
        .into(),
        evidence,
        opens: None,
        treatments,
        id,
    })
}

/// `=>0 0x000001400012a4 in d3d11 (+0x12a4)`, first line of what Wine says of a crash.
fn fallen_module(text: &str) -> Option<String> {
    let rest = text.strip_prefix("=>0 ")?;
    let (_, module) = rest.rsplit_once(" in ")?;
    let name = module.split_whitespace().next()?.to_lowercase();
    Some(name.trim_end_matches(".dll").to_owned())
}

/// `None` for the parts of Windows where most games fall by their own fault.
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

/// Neither the player nor Android, which end a game with 15 and 9.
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

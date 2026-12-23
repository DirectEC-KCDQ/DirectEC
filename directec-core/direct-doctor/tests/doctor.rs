// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Games that fail, and what becomes of them.

use directec_direct_doctor::*;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

const GAME: &str = "0123456789abcdef";
const CRASH: &str = "wine: Unhandled page fault on read access to 0000 at address 7B01 (thread 0024), starting debugger...";
const LOST: &str = "err:   DxvkSubmissionQueue: Command submission failed: VK_ERROR_DEVICE_LOST";

struct Clinic {
    folder: tempfile::TempDir,
    doctor: Doctor,
    patient: Patient,
    player: Map<String, Value>,
    now: u64,
}

fn map(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

impl Clinic {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let game = folder.path().join("game");
        fs::create_dir_all(game.join("bin")).unwrap();
        fs::write(game.join("bin/game.exe"), "game").unwrap();
        let offered = [
            ("dxvk", vec!["dxvk-3.2.1-arm64ec", "dxvk-3.1.1-arm64ec"]),
            ("fex", vec!["fex-2612-directec1", "fex-2612"]),
            ("wowbox64", vec!["wowbox64-0.4.2"]),
            ("gpu-driver", vec!["turnip-26.0.0-a8xx", "turnip-26.0.0-r8"]),
        ];
        let of = |list: Vec<&str>| list.into_iter().map(String::from).collect();
        Self {
            doctor: Doctor::new(folder.path().join("doctor"), folder.path().join("logs")),
            patient: Patient {
                game: GAME.into(),
                folder: Some(game),
                executable: "bin/game.exe".into(),
                is_32bit: false,
                settings: map(json!({ "translation_preset": "stable", "gpu_turbo": false })),
                used: BTreeMap::from([
                    ("dxvk".into(), "dxvk-3.2.1-arm64ec".into()),
                    ("fex".into(), "fex-2612-directec1".into()),
                ]),
                offered: offered.map(|(kind, list)| (kind.into(), of(list))).into(),
                device: Device {
                    gpu: "Adreno (TM) 840".into(),
                    system: "android-16".into(),
                },
            },
            player: Map::new(),
            now: 1_000,
            folder,
        }
    }

    /// A session that leaves this log and ends like this.
    fn play(&mut self, log: &str, end: Option<End>) {
        self.now += 1_000;
        let logs = self.folder.path().join("logs");
        fs::create_dir_all(&logs).unwrap();
        fs::write(logs.join("session.log"), log).unwrap();
        let journal = Journal {
            game: GAME.into(),
            settings: Map::new(),
            started: self.now,
            end,
        };
        journal.write(&logs).unwrap();
    }

    fn play_well(&mut self) {
        self.play("info:  DXVK: v3.2.1", Some(lasting(600)));
    }

    fn consult(&self, symptom: Option<&str>) -> Consultation {
        self.doctor.consult(&self.patient, symptom).unwrap()
    }

    fn causes(&self, symptom: Option<&str>) -> Vec<String> {
        self.consult(symptom)
            .causes
            .into_iter()
            .map(|c| c.id)
            .collect()
    }

    /// Applies the first treatment of a cause, as the application would.
    fn treat(&mut self, symptom: Option<&str>, cause: &str) -> Treatment {
        self.now += 1_000;
        let causes = self.consult(symptom).causes;
        let cause = causes.into_iter().find(|known| known.id == cause).unwrap();
        let treatment = cause.treatments[0].clone();
        let choice = (cause.id.as_str(), treatment.key.as_str());
        let changes = self
            .doctor
            .treat(&self.patient, symptom, choice, &self.player, self.now)
            .unwrap();
        self.change(changes);
        treatment
    }

    fn change(&mut self, changes: Changes) {
        for (key, value) in changes {
            match value {
                Some(value) => {
                    self.patient.settings.insert(key.clone(), value.clone());
                    self.player.insert(key, value);
                }
                None => {
                    self.player.remove(&key);
                    if key == "translation_preset" {
                        self.patient.settings.insert(key, "stable".into());
                    } else {
                        self.patient.settings.remove(&key);
                    }
                }
            }
        }
    }

    fn game(&self, name: &str) -> PathBuf {
        self.folder.path().join("game").join(name)
    }
}

fn lasting(seconds: u64) -> End {
    End {
        seconds,
        code: Some(0),
        ..End::default()
    }
}

#[test]
fn a_game_that_works_is_left_alone() {
    let mut clinic = Clinic::new();
    assert!(!clinic.consult(None).has_log);
    assert!(!clinic.consult(None).is_healthy);
    // Errors that any game gives.
    clinic.play(
        "0024:err:ole:marshal_object something\n0024:fixme:d3d9:stub",
        Some(lasting(600)),
    );
    let found = clinic.consult(None);
    assert!(found.has_log && found.is_healthy && found.causes.is_empty());
}

#[test]
fn the_log_of_another_game_says_nothing() {
    let mut clinic = Clinic::new();
    clinic.play(LOST, Some(lasting(5)));
    clinic.patient.game = "another".into();
    let found = clinic.consult(None);
    assert!(!found.has_log && !found.is_healthy && found.causes.is_empty());
}

#[test]
fn nothing_is_done_while_a_game_runs() {
    let mut clinic = Clinic::new();
    clinic.play(LOST, None);
    let logs = clinic.folder.path().join("logs");
    let playing = Playing::start(&logs).unwrap();
    assert!(is_playing(&logs).unwrap());
    let doctor = &clinic.doctor;
    let is_refused = |result: Result<(), Error>| matches!(result, Err(Error::Playing));
    assert!(is_refused(doctor.consult(&clinic.patient, None).map(drop)));
    let choice = ("device-lost", "gpu_turbo=false");
    let treated = doctor.treat(&clinic.patient, None, choice, &Map::new(), 1);
    assert!(is_refused(treated.map(drop)));
    assert!(is_refused(doctor.restore(1, &Map::new()).map(drop)));
    assert!(is_refused(doctor.conclude(1, true, &Device::default())));
    drop(playing);
    assert!(!is_playing(&logs).unwrap());
    assert!(!clinic.consult(None).causes.is_empty());
}

#[test]
fn each_failure_leads_to_the_next_treatment_and_is_undone() {
    let mut clinic = Clinic::new();
    clinic.play(CRASH, Some(lasting(5)));
    let first = clinic.treat(None, "crash");
    assert_eq!(first.key, "translation_preset=\"compatible\"");
    assert_eq!(clinic.player["translation_preset"], "compatible");

    clinic.play(CRASH, Some(lasting(5)));
    assert_eq!(clinic.consult(None).treatments[0].has_worked, Some(false));
    let second = clinic.treat(None, "crash");
    assert_eq!(second.component.as_ref().unwrap().id, "dxvk-3.1.1-arm64ec");
    // The first one is gone.
    assert_eq!(clinic.player, map(json!({ "dxvk": "dxvk-3.1.1-arm64ec" })));
    assert_eq!(clinic.consult(None).treatments.len(), 1);

    clinic.play_well();
    let cured = clinic.consult(None);
    assert_eq!(cured.treatments[0].has_worked, Some(true));
    assert!(cured.is_healthy);

    // Another game with the same cause starts with what worked.
    clinic.patient.game = "another".into();
    clinic.patient.settings = map(json!({ "translation_preset": "stable" }));
    let causes = clinic.consult(Some("crash")).causes;
    let crash = causes.iter().find(|cause| cause.id == "crash").unwrap();
    assert_eq!(crash.treatments[0].key, "dxvk=dxvk-3.1.1-arm64ec");
    assert!(crash.treatments[0].has_worked);
}

#[test]
fn a_treatment_is_undone_in_one_go() {
    let mut clinic = Clinic::new();
    clinic.player = map(json!({ "fps_cap": 60 }));
    let before = clinic.player.clone();
    clinic.play(CRASH, Some(lasting(5)));
    clinic.treat(None, "crash");
    let id = clinic.consult(None).treatments[0].id;
    let changes = clinic.doctor.restore(id, &clinic.player).unwrap();
    clinic.change(changes);
    assert_eq!(clinic.player, before);
    assert!(clinic.consult(None).treatments.is_empty());
    assert!(matches!(
        clinic.doctor.restore(id, &clinic.player),
        Err(Error::Unknown)
    ));
}

#[test]
fn what_the_player_changed_since_stays() {
    let mut clinic = Clinic::new();
    clinic.play(CRASH, Some(lasting(5)));
    clinic.treat(None, "crash");
    clinic
        .player
        .insert("translation_preset".into(), "extreme".into());
    let id = clinic.consult(None).treatments[0].id;
    assert!(clinic
        .doctor
        .restore(id, &clinic.player)
        .unwrap()
        .is_empty());
}

#[test]
fn a_mod_is_set_aside_and_put_back() {
    let mut clinic = Clinic::new();
    fs::write(clinic.game("bin/DXGI.dll"), "mod").unwrap();
    clinic.play(CRASH, Some(lasting(5)));
    let treatment = clinic.treat(None, "own-graphics");
    assert_eq!(treatment.files, ["DXGI.dll"]);
    assert!(!clinic.game("bin/DXGI.dll").exists());
    assert_eq!(
        fs::read(clinic.game("bin/DXGI.dll.directec-doctor")).unwrap(),
        b"mod"
    );
    assert_eq!(fs::read(clinic.game("bin/game.exe")).unwrap(), b"game");
    let id = clinic.consult(None).treatments[0].id;
    // What was learnt may be cleared: undoing does not need it.
    assert!(clinic.doctor.size() > 0);
    clinic.doctor.clear().unwrap();
    assert_eq!(clinic.doctor.size(), 0);
    clinic.doctor.restore(id, &clinic.player).unwrap();
    assert_eq!(fs::read(clinic.game("bin/DXGI.dll")).unwrap(), b"mod");
    assert!(!clinic.game("bin/DXGI.dll.directec-doctor").exists());
}

#[test]
fn files_come_back_when_the_game_leaves() {
    let mut clinic = Clinic::new();
    fs::write(clinic.game("bin/d3d11.dll"), "mod").unwrap();
    clinic.play(CRASH, Some(lasting(5)));
    clinic.treat(None, "own-graphics");
    clinic.doctor.forget(GAME).unwrap();
    assert!(clinic.game("bin/d3d11.dll").exists());
    assert!(clinic.consult(None).treatments.is_empty());
    // Nothing is left of the folder: no reason to fail.
    clinic.treat(None, "own-graphics");
    fs::remove_dir_all(clinic.game("")).unwrap();
    clinic.doctor.forget(GAME).unwrap();
}

#[test]
fn files_of_a_game_with_an_anti_cheat_are_never_touched() {
    let mut clinic = Clinic::new();
    fs::write(clinic.game("bin/dxgi.dll"), "mod").unwrap();
    fs::create_dir_all(clinic.game("EasyAntiCheat")).unwrap();
    fs::write(clinic.game("EasyAntiCheat/EasyAntiCheat_x64.dll"), "").unwrap();
    clinic.play(CRASH, Some(lasting(5)));
    let causes = clinic.consult(None).causes;
    assert!(causes.iter().all(|cause| cause.id != "own-graphics"));
    let files = causes.iter().flat_map(|cause| &cause.treatments);
    assert!(files
        .into_iter()
        .all(|treatment| treatment.files.is_empty()));
}

#[test]
fn a_missing_library_comes_before_the_crash_it_causes() {
    let mut clinic = Clinic::new();
    let missing = r#"0024:err:module:import_dll Library MSVCP120.dll (which is needed by L"C:\\a.dll") not found"#;
    clinic.play(&format!("{CRASH}\n{missing}\n"), Some(lasting(1)));
    let causes = clinic.consult(None).causes;
    assert_eq!(causes[0].id, "missing-msvcp120.dll");
    assert_eq!(causes[0].evidence, [missing]);
    clinic.player = map(json!({ "modules": { "xact": true } }));
    let treatment = clinic.treat(None, "missing-msvcp120.dll");
    assert_eq!(treatment.module.as_deref(), Some("vcrun2013"));
    assert_eq!(
        clinic.player["modules"],
        json!({ "xact": true, "vcrun2013": true })
    );
    let id = clinic.consult(None).treatments[0].id;
    let changes = clinic.doctor.restore(id, &clinic.player).unwrap();
    assert_eq!(changes["modules"], Some(json!({ "xact": true })));
}

#[test]
fn the_place_of_the_crash_names_the_culprit() {
    let mut clinic = Clinic::new();
    clinic.play(
        &format!("{CRASH}\nBacktrace:\n=>0 0x000001800a12a4 in d3d11 (+0x12a4) (0x01)\n"),
        Some(lasting(5)),
    );
    let causes = clinic.consult(None).causes;
    let crash = causes.iter().find(|cause| cause.id == "crash").unwrap();
    assert_eq!(crash.origin, Origin::Dxvk);
    assert_eq!(crash.treatments[0].key, "dxvk=dxvk-3.1.1-arm64ec");
    assert!(crash.evidence[0].contains("d3d11"));
}

#[test]
fn risky_drivers_are_never_chosen() {
    let mut clinic = Clinic::new();
    clinic.play(LOST, Some(lasting(5)));
    let causes = clinic.consult(None).causes;
    let keys: Vec<_> = causes[0]
        .treatments
        .iter()
        .map(|t| t.key.as_str())
        .collect();
    assert!(keys.contains(&"gpu-driver=turnip-26.0.0-r8"), "{keys:?}");
    // It is off already.
    assert!(!keys.contains(&"gpu_turbo=false"));
}

#[test]
fn a_session_that_died_without_a_word_was_closed() {
    let mut clinic = Clinic::new();
    clinic.play("info:  DXVK: v3.2.1", None);
    let causes = clinic.consult(None).causes;
    assert_eq!(causes[0].id, "killed");
    // Without a line in the log, a mod is a suspect all the same.
    fs::write(clinic.game("bin/dxgi.dll"), "mod").unwrap();
    assert_eq!(clinic.causes(None), ["own-graphics", "killed"]);
    assert_eq!(causes[0].origin, Origin::Phone);
}

#[test]
fn symptoms_are_enough_to_begin_and_the_player_concludes() {
    let mut clinic = Clinic::new();
    clinic.play_well();
    assert_eq!(clinic.causes(Some("slow")), ["slow"]);
    clinic.treat(Some("slow"), "slow");
    assert!(!clinic.consult(None).treatments[0].is_tried);
    clinic.play_well();
    let applied = clinic.consult(None).treatments;
    // Nothing in a log says that a game is fast.
    assert_eq!(applied[0].has_worked, None);
    assert!(applied[0].is_tried);
    let (doctor, device) = (&clinic.doctor, &clinic.patient.device);
    doctor.conclude(applied[0].id, false, device).unwrap();
    let next = &clinic.consult(Some("slow")).causes[0].treatments;
    assert!(next
        .iter()
        .all(|treatment| treatment.key != "render_scale=75"));
}

#[test]
fn unknown_errors_are_remembered_with_what_cured_them() {
    let mut clinic = Clinic::new();
    let odd =
        "0024:err:mfplat:resolver video decoder refused\n0024:err:quartz:filter playback stopped";
    let crash = End {
        signal: Some(11),
        ..lasting(5)
    };
    clinic.play(odd, Some(crash.clone()));
    let causes = clinic.causes(None);
    assert_eq!(&causes[..1], ["crash"]);
    assert!(causes.contains(&"codec".to_owned()), "{causes:?}");
    // The answer is kept for the same errors.
    assert_eq!(clinic.causes(None), causes);
    clinic.treat(None, "codec");
    clinic.play_well();
    let id = clinic.consult(None).treatments[0].id;
    clinic
        .doctor
        .conclude(id, true, &clinic.patient.device)
        .unwrap();
    clinic.patient.game = GAME.into();
    clinic
        .patient
        .settings
        .insert("media_codecs".into(), true.into());
    clinic.play(odd, Some(crash));
    let causes = clinic.consult(None).causes;
    let codec = causes.iter().find(|cause| cause.id == "codec").unwrap();
    assert_eq!(codec.certainty, Certainty::Likely);
    assert!(codec.treatments[0].has_worked);
}

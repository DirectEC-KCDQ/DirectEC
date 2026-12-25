// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_direct_doctor::*;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs;

const NOISE: &str = r#"0024:err:kerberos:kerberos_LsaApInitializePackage no Kerberos support, expect problems
0044:err:ntoskrnl:ZwLoadDriver failed to create driver L"\\Registry\\Machine\\System\\CurrentControlSet\\Services\\winebth": c00000e5
0230:err:module:import_dll Library SDL2.dll (which is needed by L"C:\\Program Files (x86)\\Steam\\bin\\gldriverquery.exe") not found
0230:err:module:loader_init Importing dlls for L"C:\\Program Files (x86)\\Steam\\bin\\gldriverquery.exe" failed, status c0000135
0298:err:vulkan:vkCreateInstance Exception 0xc0000005 in Unix call.
wine: Unhandled page fault on read access to 0000000000000000 at address 000000007BC1 in L"C:\\Program Files (x86)\\Steam\\bin\\vulkandriverquery.exe" (thread 0298), starting debugger...
=>0 0x0000007bc1 in winevulkan (+0x7bc1)
info:  DXVK: v3.2.1"#;
const FALLEN: &str = r#"wine: Unhandled page fault on read access to 0000000000000018 at address 00000001400441DC in L"G:\\bin\\game.exe" (thread 00cc), starting debugger..."#;

#[derive(Clone, Copy)]
struct Session {
    name: &'static str,
    log: &'static str,
    end: Option<(u64, i32, Option<i32>)>,
    symptom: Option<&'static str>,
    engine: &'static str,
    store: &'static str,
    anti_cheat: &'static str,
    preset: &'static str,
    is_32bit: bool,
    cause: &'static str,
    certainty: Certainty,
    treatment: &'static str,
}

const SESSION: Session = Session {
    name: "",
    log: "",
    end: Some((4, 1, None)),
    symptom: None,
    engine: "",
    store: "",
    anti_cheat: "",
    preset: "stable",
    is_32bit: false,
    cause: "",
    certainty: Certainty::Sure,
    treatment: "",
};
const COMPATIBLE: &str = r#"translation_preset="compatible""#;
const STABLE: &str = r#"translation_preset="stable""#;
const PLAYED: Option<(u64, i32, Option<i32>)> = Some((1800, 0, None));

const SESSIONS: &[Session] = &[
    Session { name: "a game of Steam that works", end: PLAYED, store: "steam", ..SESSION },
    Session {
        name: "an extension without its library, in a game that works",
        log: r#"00cc:err:module:import_dll Library discord_game_sdk.dll (which is needed by L"G:\\bin\\overlay.dll") not found"#,
        end: PLAYED,
        ..SESSION
    },
    Session { name: "a game left at once by the player", end: Some((8, 0, None)), ..SESSION },
    Session {
        name: "the compiler of FEX fell before a game that works",
        log: "[DirectEC] phase translating\nwine: Unhandled page fault on read access to 0000000000000000 at address 0000000140012345 (thread 0024), starting debugger...\n[DirectEC] phase running",
        end: PLAYED,
        ..SESSION
    },
    Session {
        name: "Visual C++ is missing",
        log: r#"0024:err:module:import_dll Library VCRUNTIME140_1.dll (which is needed by L"G:\\bin\\game.exe") not found
0024:err:module:loader_init Importing dlls for L"G:\\bin\\game.exe" failed, status c0000135"#,
        cause: "missing-vcruntime140_1.dll",
        treatment: "vcrun2022",
        ..SESSION
    },
    Session {
        name: "D3DX is missing, through a library of the game",
        log: r#"0024:err:module:import_dll Library d3dx9_43.dll (which is needed by L"G:\\bin\\render.dll") not found
0024:err:module:import_dll Library render.dll (which is needed by L"G:\\bin\\game.exe") not found
0024:err:module:loader_init Importing dlls for L"G:\\bin\\game.exe" failed, status c0000135"#,
        is_32bit: true,
        cause: "missing-d3dx9_43.dll",
        treatment: "d3dx9",
        ..SESSION
    },
    Session {
        name: "SDL is missing",
        log: r#"0024:err:module:import_dll Library SDL2.dll (which is needed by L"G:\\bin\\game.exe") not found
0024:err:module:loader_init Importing dlls for L"G:\\bin\\game.exe" failed, status c0000135"#,
        store: "steam",
        cause: "missing-sdl2.dll",
        treatment: "sdl2",
        ..SESSION
    },
    Session {
        name: "the services of Xbox are missing",
        log: r#"0024:err:module:import_dll Library XGameRuntime.dll (which is needed by L"G:\\bin\\game.exe") not found
0024:err:module:loader_init Importing dlls for L"G:\\bin\\game.exe" failed, status c0000135"#,
        cause: "missing-xgameruntime.dll",
        treatment: "xgameruntime",
        ..SESSION
    },
    Session {
        name: "a file of the game is missing",
        log: r#"0024:err:module:import_dll Library bink2w64.dll (which is needed by L"G:\\bin\\game.exe") not found
0024:err:module:loader_init Importing dlls for L"G:\\bin\\game.exe" failed, status c0000135"#,
        cause: "missing-bink2w64.dll",
        ..SESSION
    },
    Session {
        name: "a library of the wrong size",
        log: r#"0024:err:module:import_dll Loading library steam_api.dll (which is needed by L"G:\\bin\\game.exe") failed (error c000007b)."#,
        cause: "wrong-architecture",
        ..SESSION
    },
    Session {
        name: "a program of .NET without Mono",
        log: "0024:err:mscoree:CLRRuntimeInfo_GetRuntimeHost Wine Mono is not installed",
        cause: "no-mono",
        ..SESSION
    },
    Session { name: "a crash", log: FALLEN, cause: "crash", treatment: COMPATIBLE, ..SESSION },
    Session {
        name: "a crash with a risky translation",
        log: FALLEN,
        preset: "custom",
        cause: "crash",
        treatment: STABLE,
        ..SESSION
    },
    Session {
        name: "a crash of Unity, already translated strictly",
        log: FALLEN,
        engine: "unity",
        preset: "compatible",
        cause: "crash",
        treatment: r#"engine_arguments="-force-gfx-direct""#,
        ..SESSION
    },
    Session {
        name: "a crash of Unreal, already translated strictly",
        log: FALLEN,
        engine: "unreal",
        preset: "compatible",
        cause: "crash",
        treatment: r#"engine_arguments="-nohmd -nocrashreports""#,
        ..SESSION
    },
    Session {
        name: "a crash in a game of Steam, already translated strictly",
        log: FALLEN,
        store: "steam",
        preset: "compatible",
        cause: "crash",
        treatment: "steam_safe_mode=true",
        ..SESSION
    },
    Session {
        name: "a game ended by a signal, without a word",
        end: Some((40, 0, Some(11))),
        cause: "crash",
        treatment: COMPATIBLE,
        ..SESSION
    },
    Session {
        name: "an instruction that FEX does not know",
        log: r#"wine: Unhandled illegal instruction at address 0000000140001000 in L"G:\\bin\\game.exe" (thread 00cc), starting debugger..."#,
        is_32bit: true,
        cause: "illegal-instruction",
        treatment: r#"translator32="box64""#,
        ..SESSION
    },
    Session {
        name: "a library of the game refuses to start",
        log: r#"0024:err:module:loader_init "engine.dll" failed to initialize, aborting"#,
        preset: "extreme",
        cause: "module-refused",
        treatment: STABLE,
        ..SESSION
    },
    Session {
        name: "a game that stops without a word",
        cause: "stopped",
        certainty: Certainty::Likely,
        treatment: COMPATIBLE,
        ..SESSION
    },
    Session {
        name: "the driver stopped answering",
        log: "err:   DxvkSubmissionQueue: Command submission failed: VK_ERROR_DEVICE_LOST",
        end: Some((300, 0, None)),
        cause: "device-lost",
        treatment: "gpu-driver=turnip-26.0.0-r8",
        ..SESSION
    },
    Session {
        name: "no driver for the graphics processor",
        log: "err:   DxvkAdapter: No adapters found",
        cause: "no-gpu",
        treatment: "gpu-driver=turnip-26.0.0-r8",
        ..SESSION
    },
    Session {
        name: "no memory left for the textures",
        log: "err:   DxvkMemoryAllocator: Memory allocation failed: VK_ERROR_OUT_OF_DEVICE_MEMORY",
        end: Some((900, 0, Some(6))),
        cause: "out-of-vram",
        treatment: "vram_limit_mb=2048",
        ..SESSION
    },
    Session {
        name: "Unreal and a driver without all of DirectX 12",
        log: "err:   Null descriptor in VK_EXT_robustness2 is not supported by this implementation.",
        engine: "unreal",
        cause: "driver-features",
        treatment: "gpu-driver=turnip-26.0.0-r8",
        ..SESSION
    },
    Session {
        name: "a surface that cannot be made",
        log: "err:   Presenter: Failed to create Vulkan swapchain: VK_ERROR_INITIALIZATION_FAILED",
        end: Some((90, 0, None)),
        symptom: Some("black-screen"),
        cause: "swapchain",
        treatment: "dxvk=dxvk-3.1.1-arm64ec",
        ..SESSION
    },
    Session {
        name: "a black screen with nothing in the log",
        end: Some((120, 0, None)),
        symptom: Some("black-screen"),
        store: "steam",
        cause: "black-screen",
        certainty: Certainty::Possible,
        treatment: "steam_safe_mode=true",
        ..SESSION
    },
    Session {
        name: "a game of Steam that does not start, and says nothing",
        end: Some((30, 0, None)),
        symptom: Some("no-start"),
        store: "steam",
        preset: "compatible",
        cause: "stopped",
        certainty: Certainty::Possible,
        treatment: "steam_safe_mode=true",
        ..SESSION
    },
    Session {
        name: "videos that do not play",
        end: PLAYED,
        symptom: Some("videos"),
        cause: "codec",
        certainty: Certainty::Possible,
        treatment: "media_codecs=false",
        ..SESSION
    },
    Session {
        name: "no sound",
        end: PLAYED,
        symptom: Some("no-sound"),
        cause: "no-sound",
        certainty: Certainty::Possible,
        treatment: r#"audio="direct-audio""#,
        ..SESSION
    },
    Session {
        name: "an image full of holes",
        end: PLAYED,
        symptom: Some("graphics"),
        cause: "broken-image",
        certainty: Certainty::Possible,
        treatment: r#"bcn_mode="full""#,
        ..SESSION
    },
    Session { name: "no space left", log: "write: No space left on device", cause: "disk-full", ..SESSION },
    Session {
        name: "no memory left for a program",
        log: "0024:err:virtual:try_map_free_area out of memory for allocation, base (nil) size 7fff0000",
        end: Some((200, 1, None)),
        cause: "out-of-memory",
        treatment: "pagefile_mb=4096",
        ..SESSION
    },
    Session {
        name: "Android ended everything",
        end: None,
        cause: "killed",
        certainty: Certainty::Likely,
        treatment: "vram_limit_mb=2048",
        ..SESSION
    },
    Session {
        name: "a slow game",
        end: PLAYED,
        symptom: Some("slow"),
        cause: "slow",
        certainty: Certainty::Possible,
        treatment: "height=540,width=960",
        ..SESSION
    },
    Session {
        name: "the driver of an anti-cheat",
        log: r#"0044:err:ntoskrnl:ZwLoadDriver failed to create driver L"\\Registry\\Machine\\System\\CurrentControlSet\\Services\\EasyAntiCheat_EOS": c0000142"#,
        anti_cheat: "easy-anti-cheat",
        cause: "anti-cheat",
        ..SESSION
    },
    Session {
        name: "a game with an anti-cheat that stops without a word",
        anti_cheat: "battl-eye",
        cause: "anti-cheat",
        certainty: Certainty::Likely,
        ..SESSION
    },
];

fn answer(session: &Session) -> Option<(String, Certainty, String)> {
    let folder = tempfile::tempdir().unwrap();
    let logs = folder.path().join("logs");
    fs::create_dir_all(&logs).unwrap();
    fs::write(
        logs.join("session.log"),
        format!("{NOISE}\n{}\n", session.log),
    )
    .unwrap();
    let journal = Journal {
        game: "game".into(),
        settings: Map::new(),
        started: 1,
        end: session.end.map(|(seconds, code, signal)| End {
            seconds,
            code: signal.is_none().then_some(code),
            signal,
            ..End::default()
        }),
    };
    journal.write(&logs).unwrap();
    let list = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    let patient = Patient {
        game: "game".into(),
        is_32bit: session.is_32bit,
        engine: session.engine.into(),
        store: session.store.into(),
        anti_cheats: Some(session.anti_cheat.to_owned())
            .filter(|name| !name.is_empty())
            .into_iter()
            .collect(),
        settings: json!({
            "translation_preset": session.preset,
            "gpu_turbo": false,
            "frame_gen": "off",
            "dlss": "off",
            "hdr": false,
            "steam_safe_mode": false,
        })
        .as_object()
        .unwrap()
        .clone(),
        used: BTreeMap::from([
            ("dxvk".to_owned(), "dxvk-3.2.1-direct-ec-v2".to_owned()),
            ("vkd3d".to_owned(), "vkd3d-proton-3.2-arm64ec".to_owned()),
        ]),
        offered: BTreeMap::from([
            (
                "dxvk".to_owned(),
                list(&["dxvk-3.2.1-direct-ec-v2", "dxvk-3.1.1-arm64ec"]),
            ),
            ("wowbox64".to_owned(), list(&["wowbox64-0.4.2"])),
            ("gpu-driver".to_owned(), list(&["turnip-26.0.0-r8"])),
        ]),
        ..Patient::default()
    };
    let doctor = Doctor::new(folder.path().join("doctor"), &logs);
    let found = doctor.consult(&patient, session.symptom).unwrap();
    let cause = found.causes.into_iter().next()?;
    let treatment = cause.treatments.into_iter().next().unwrap_or_default();
    let what = treatment.module.unwrap_or(treatment.key);
    Some((cause.id, cause.certainty, what))
}

#[test]
fn every_answer_is_the_right_one() {
    let mut mistakes = Vec::new();
    for session in SESSIONS {
        let expected = Some(session)
            .filter(|session| !session.cause.is_empty())
            .map(|s| (s.cause.to_owned(), s.certainty, s.treatment.to_owned()));
        let given = answer(session);
        if given != expected {
            mistakes.push(format!(
                "{}:\n  {given:?}\n  not {expected:?}",
                session.name
            ));
        }
    }
    let count = SESSIONS.len();
    let right = count - mistakes.len();
    assert!(
        mistakes.is_empty(),
        "{right}/{count}\n{}",
        mistakes.join("\n")
    );
}

#[test]
#[ignore = "needs logs that are not published"]
fn real_sessions_that_went_well_are_healthy() {
    for file in fs::read_dir(std::env::var("DIRECTEC_SESSIONS").unwrap()).unwrap() {
        let path = file.unwrap().path();
        let log: &'static str = String::from_utf8_lossy(&fs::read(&path).unwrap())
            .into_owned()
            .leak();
        let session = Session {
            log,
            end: PLAYED,
            store: "steam",
            ..SESSION
        };
        assert_eq!(answer(&session), None, "{}", path.display());
    }
}

#[test]
fn what_the_engine_is_told_is_a_setting_of_the_game() {
    let session = SESSIONS
        .iter()
        .find(|s| s.name.starts_with("a crash of Unity"))
        .unwrap();
    let (_, _, key) = answer(session).unwrap();
    let value: Value = serde_json::from_str(key.split_once('=').unwrap().1).unwrap();
    assert_eq!(value, "-force-gfx-direct");
}

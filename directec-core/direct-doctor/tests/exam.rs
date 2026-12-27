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
    Session {
        name: "a function that Wine lacks",
        log: "wine: Call from 00006FFFFFC5A5B8 to unimplemented function dxgi.dll.CreateDXGIFactory3, aborting",
        cause: "unimplemented",
        ..SESSION
    },
    Session {
        name: "a function that Wine lacks, in a game that works",
        log: "wine: Call from 00006FFFFFC5A5B8 to unimplemented function dxgi.dll.CreateDXGIFactory3, aborting",
        end: PLAYED,
        ..SESSION
    },
    Session {
        name: "a library chosen instead of the program",
        log: r#"wine: L"\\??\\G:\\bin\\engine.dll" is a dll, not an executable"#,
        cause: "bad-program",
        ..SESSION
    },
    Session {
        name: "Proton without one of its files",
        log: "wine: could not load kernel32.dll, status c0000135",
        cause: "broken-windows",
        ..SESSION
    },
    Session {
        name: "only the code of a library of the wrong size",
        end: Some((3, 0x7b, None)),
        cause: "wrong-architecture",
        certainty: Certainty::Likely,
        ..SESSION
    },
    Session {
        name: "a signal for an instruction, and nothing in the log",
        end: Some((90, 0, Some(4))),
        symptom: Some("crash"),
        cause: "illegal-instruction",
        treatment: COMPATIBLE,
        ..SESSION
    },
    Session {
        name: "a full phone and the crash that follows",
        log: "write: No space left on device",
        end: Some((70, 0, Some(6))),
        symptom: Some("crash"),
        cause: "disk-full",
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
        name: "the driver stopped answering a game of DirectX 12",
        log: "0110:err:vkd3d-proton:d3d12_device_mark_as_removed: Device 0000000001 is lost (reason 0x887a0005, \"Failed to submit\").",
        end: Some((300, 1, None)),
        cause: "device-lost",
        treatment: "gpu-driver=turnip-26.0.0-r8",
        ..SESSION
    },
    Session {
        name: "a level of DirectX 12 that the driver lacks",
        log: "0110:warn:vkd3d-proton:d3d12_device_init: Feature level 0xc200 is not supported.",
        symptom: Some("no-start"),
        cause: "driver-features",
        treatment: "gpu-driver=turnip-26.0.0-r8",
        ..SESSION
    },
    Session {
        name: "shaders that the driver refuses to VKD3D-Proton",
        log: "0110:err:vkd3d-proton:d3d12_pipeline_state_create_graphics: Failed to create Vulkan graphics pipeline, vr -13.",
        end: Some((45, 0, None)),
        symptom: Some("graphics"),
        cause: "pipeline",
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
        name: "a program that was moved or deleted",
        log: r#"wine: failed to open "G:\\bin\\game.exe": c0000135"#,
        cause: "bad-program",
        ..SESSION
    },
    Session {
        name: "a program that was cut",
        log: r#"0024:err:module:map_image_into_view Could not map L"\\??\\G:\\bin\\game.exe" section .text, file probably truncated
wine: failed to start L"G:\\bin\\game.exe"
Application could not be started, or no application associated with the specified file.
ShellExecuteEx failed: Bad EXE format for G:\bin\game.exe."#,
        cause: "bad-program",
        ..SESSION
    },
    Session {
        name: "a program that is empty",
        log: r#"Application could not be started, or no application associated with the specified file.
ShellExecuteEx failed: File not found."#,
        cause: "bad-program",
        certainty: Certainty::Likely,
        ..SESSION
    },
    Session {
        name: "a program taken for one of Windows 3",
        log: r#"0024:warn:module:load_dll Failed to load module L"game.exe16"; status=c0000135
winevdm: can't exec 'G:\bin\game.exe': error=21"#,
        cause: "bad-program",
        certainty: Certainty::Likely,
        ..SESSION
    },
    Session {
        name: "a library that is damaged",
        log: r#"0024:warn:module:load_dll Failed to load module L"wwise.dll"; status=c000012f
0024:err:module:import_dll Loading library wwise.dll (which is needed by L"G:\\bin\\game.exe") failed (error c000012f).
0024:err:module:loader_init Importing dlls for L"G:\\bin\\game.exe" failed, status c0000135"#,
        cause: "wrong-architecture",
        ..SESSION
    },
    Session {
        name: "a library of which the beginning is damaged",
        log: r#"0024:warn:module:load_dll Failed to load module L"tbb.dll"; status=c0000130
0024:err:module:import_dll Loading library tbb.dll (which is needed by L"G:\\bin\\game.exe") failed (error c0000130).
0024:err:module:loader_init Importing dlls for L"G:\\bin\\game.exe" failed, status c0000135"#,
        cause: "wrong-architecture",
        ..SESSION
    },
    Session {
        name: "a library that the game asks for by itself",
        log: r#"0024:warn:module:load_dll Failed to load module L"d3dx9_28.dll"; status=c0000135"#,
        cause: "missing-d3dx9_28.dll",
        certainty: Certainty::Likely,
        treatment: "d3dx9",
        ..SESSION
    },
    Session {
        name: "a library that many games look for without needing it",
        log: r#"0024:warn:module:load_dll Failed to load module L"nvapi64.dll"; status=c0000135"#,
        cause: "stopped",
        certainty: Certainty::Likely,
        treatment: COMPATIBLE,
        ..SESSION
    },
    Session {
        name: "a library that a game does without",
        log: r#"0024:warn:module:load_dll Failed to load module L"d3dx9_28.dll"; status=c0000135"#,
        end: PLAYED,
        ..SESSION
    },
    Session {
        name: "a stack that overflows",
        log: r#"0024:err:virtual:virtual_setup_exception stack overflow 2176 bytes addr 0x6fffffc47c10 stack 0x20780 (0x20000-0x21000-0x120000)"#,
        cause: "crash",
        treatment: COMPATIBLE,
        ..SESSION
    },
    Session {
        name: "a game that falls late, and that Wine ends without an error",
        log: r#"wine: Unhandled illegal instruction at address 0000000140001000 in L"G:\\bin\\game.exe" (thread 0024), starting debugger..."#,
        end: PLAYED,
        cause: "illegal-instruction",
        treatment: COMPATIBLE,
        ..SESSION
    },
    Session {
        name: "a function that is missing late",
        log: r#"wine: Call from 00006FFFFFC5A5B8 to unimplemented function dxgi.dll.CreateDXGIFactory3, aborting
wine: Unhandled unimplemented function dxgi.dll.CreateDXGIFactory3 called at address 0000000140001000 in L"G:\\bin\\game.exe" (thread 0024), starting debugger..."#,
        end: PLAYED,
        cause: "unimplemented",
        ..SESSION
    },
    Session {
        name: "a game of .NET that says it falls, and does",
        log: "Unhandled Exception: System.NullReferenceException: Object reference not set",
        end: Some((40, 0, Some(11))),
        cause: "crash",
        treatment: COMPATIBLE,
        ..SESSION
    },
    Session {
        name: "a level of DirectX 12 that is tried, then another",
        log: r#"0024:info:vkd3d_proton:d3d12_device_init: Feature level 12_2 is requested."#,
        end: PLAYED,
        ..SESSION
    },
    Session {
        name: "a graphics processor that is lost, by its number",
        log: r#"0024:err:vkd3d_proton:dxgi_vk_swap_chain_present: Failed to submit swapchain blit, vr -4."#,
        cause: "device-lost",
        treatment: "gpu-driver=turnip-26.0.0-r8",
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
    Session {
        name: "a game with an anti-cheat that the player cannot start",
        anti_cheat: "battl-eye",
        symptom: Some("no-start"),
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

#[test]
#[ignore = "needs an exam that is not published"]
fn a_blind_exam() {
    let text = fs::read_to_string(std::env::var("DIRECTEC_EXAM").unwrap()).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap_or_else(|_| {
        text.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    });
    let mut mistakes = Vec::new();
    let mut kinds: BTreeMap<String, (usize, usize, BTreeMap<String, usize>)> = BTreeMap::new();
    for case in &cases {
        let text = |key: &str| case[key].as_str().unwrap_or_default().to_owned();
        let folder = tempfile::tempdir().unwrap();
        let logs = folder.path().join("logs");
        fs::create_dir_all(&logs).unwrap();
        fs::write(logs.join("session.log"), text("log")).unwrap();
        let journal = Journal {
            game: "game".into(),
            started: 1,
            end: Some(End {
                seconds: case["seconds"].as_u64().unwrap_or_default(),
                code: case["code"].as_i64().map(|code| code as i32),
                signal: case["signal"].as_i64().map(|signal| signal as i32),
                has_shown: case["has_shown"].as_bool(),
                is_closed: case["is_closed"] == true,
                ..End::default()
            })
            .filter(|end| end.code.is_some() || end.signal.is_some()),
            ..Journal::default()
        };
        journal.write(&logs).unwrap();
        let name = case["root"].as_str().unwrap_or("Game");
        assert!(!name.contains(['/', '\\', ':']) && name != "..", "{name}");
        let root = folder.path().join(name);
        for file in case["folder"].as_array().into_iter().flatten() {
            let name = file.as_str().unwrap().replace('\\', "/");
            let is_inside = |part| matches!(part, std::path::Component::Normal(_));
            assert!(
                std::path::Path::new(&name).components().all(is_inside),
                "{name}"
            );
            let file = root.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "file").unwrap();
        }
        let patient = Patient {
            game: "game".into(),
            folder: Some(root),
            executable: text("executable"),
            is_32bit: case["is_32bit"] == true,
            engine: text("engine"),
            store: text("store"),
            anti_cheats: Some(text("anti_cheat"))
                .filter(|name| !name.is_empty())
                .into_iter()
                .collect(),
            ..Patient::default()
        };
        let doctor = Doctor::new(folder.path().join("doctor"), &logs);
        let found = doctor.consult(&patient, case["symptom"].as_str()).unwrap();
        let given = (found.causes.first()).map_or("healthy".to_owned(), |cause| cause.id.clone());
        let expected = case["expected"].as_array().unwrap();
        let kind = kinds.entry(text("kind")).or_default();
        kind.0 += 1;
        kind.1 += usize::from(expected.iter().any(|id| *id == given));
        *kind.2.entry(given.clone()).or_default() += 1;
        if !expected.iter().any(|id| *id == given) {
            let others: Vec<_> = found.causes.iter().skip(1).map(|c| c.id.as_str()).collect();
            mistakes.push(format!(
                "{}\n    said {given} then {others:?}, not {expected:?}: {}",
                text("name"),
                text("why")
            ));
        }
    }
    let right = cases.len() - mistakes.len();
    for (kind, (count, right, given)) in kinds.iter().filter(|(kind, _)| !kind.is_empty()) {
        let mut given: Vec<_> = given.iter().map(|(id, n)| (n, id)).collect();
        given.sort_by(|a, b| b.cmp(a));
        given.truncate(6);
        println!("{kind}: {right}/{count} {given:?}");
    }
    let shown = std::env::var("DIRECTEC_EXAM_SHOWN").map_or(usize::MAX, |n| n.parse().unwrap());
    mistakes.truncate(shown);
    println!("{right}/{}\n{}", cases.len(), mistakes.join("\n"));
    assert!(!cases.is_empty() && right * 10 >= cases.len() * 7);
}

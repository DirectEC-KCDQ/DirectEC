// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use directec_auto_profiler::{
    AudioBackend, BcnMode, FrameGen, PowerMode, Settings, TranslationPreset, Tristate,
};
use directec_cores::Power;
use serde::Serialize;
use std::collections::BTreeMap;

pub(crate) type Env = BTreeMap<String, String>;

fn put(env: &mut Env, pairs: &[(&str, &str)]) {
    for (key, value) in pairs {
        env.insert((*key).to_owned(), (*value).to_owned());
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Tuning {
    pub fex: Env,
    pub box64: Env,
}

impl Tuning {
    pub fn of(preset: TranslationPreset) -> Self {
        let mut tuning = Self::default();
        tune_fex(preset, &mut tuning.fex);
        tune_box64(preset, &mut tuning.box64);
        tuning
    }
}

pub(crate) fn fex(preset: TranslationPreset, cache: &str, env: &mut Env) {
    tune_fex(preset, env);
    env.insert("FEX_DISKCACHEPATH".into(), format!("{cache}/"));
}

fn tune_fex(preset: TranslationPreset, env: &mut Env) {
    let ordering: &[(&str, &str)] = match preset {
        TranslationPreset::Extreme => &[
            ("FEX_TSOENABLED", "0"),
            ("FEX_X87REDUCEDPRECISION", "1"),
            ("FEX_MULTIBLOCK", "1"),
        ],
        TranslationPreset::Performance => &[
            ("FEX_TSOENABLED", "1"),
            ("FEX_VECTORTSOENABLED", "0"),
            ("FEX_MEMCPYSETTSOENABLED", "0"),
            ("FEX_HALFBARRIERTSOENABLED", "1"),
            ("FEX_X87REDUCEDPRECISION", "1"),
            ("FEX_MULTIBLOCK", "1"),
        ],
        TranslationPreset::Stable => &[
            ("FEX_TSOENABLED", "1"),
            ("FEX_VECTORTSOENABLED", "0"),
            ("FEX_MEMCPYSETTSOENABLED", "0"),
            ("FEX_HALFBARRIERTSOENABLED", "1"),
            ("FEX_X87REDUCEDPRECISION", "0"),
            ("FEX_MULTIBLOCK", "1"),
        ],
        TranslationPreset::Compatible => &[
            ("FEX_TSOENABLED", "1"),
            ("FEX_VECTORTSOENABLED", "1"),
            ("FEX_MEMCPYSETTSOENABLED", "1"),
            ("FEX_HALFBARRIERTSOENABLED", "0"),
            ("FEX_STRICTINPROCESSSPLITLOCKS", "1"),
            ("FEX_X87REDUCEDPRECISION", "0"),
            ("FEX_MULTIBLOCK", "0"),
            ("FEX_SMCCHECKS", "full"),
        ],
        TranslationPreset::Custom => &[],
    };
    put(env, ordering);
    let disk_cache = if preset == TranslationPreset::Compatible {
        "0"
    } else {
        "1"
    };
    put(env, &[("FEX_DISKCACHE", disk_cache)]);
}

pub(crate) fn box64(preset: TranslationPreset, cache: &str, env: &mut Env) {
    tune_box64(preset, env);
    let mode = if preset == TranslationPreset::Compatible {
        "0"
    } else {
        "1"
    };
    put(
        env,
        &[
            ("BOX64_LOG", "0"),
            ("BOX64_NOBANNER", "1"),
            ("BOX64_DYNACACHE", mode),
            ("BOX64_DYNACACHE_FOLDER", cache),
        ],
    );
}

fn tune_box64(preset: TranslationPreset, env: &mut Env) {
    let tuning: &[(&str, &str)] = match preset {
        TranslationPreset::Extreme => &[
            ("BOX64_DYNAREC_STRONGMEM", "0"),
            ("BOX64_DYNAREC_BIGBLOCK", "3"),
            ("BOX64_DYNAREC_FORWARD", "1024"),
            ("BOX64_DYNAREC_CALLRET", "1"),
            ("BOX64_DYNAREC_SAFEFLAGS", "0"),
            ("BOX64_DYNAREC_DIRTY", "1"),
        ],
        TranslationPreset::Performance => &[
            ("BOX64_DYNAREC_STRONGMEM", "1"),
            ("BOX64_DYNAREC_BIGBLOCK", "3"),
            ("BOX64_DYNAREC_FORWARD", "512"),
            ("BOX64_DYNAREC_CALLRET", "1"),
        ],
        TranslationPreset::Stable => &[
            ("BOX64_DYNAREC_STRONGMEM", "1"),
            ("BOX64_DYNAREC_BIGBLOCK", "1"),
            ("BOX64_DYNAREC_X87DOUBLE", "1"),
            ("BOX64_DYNAREC_CALLRET", "0"),
        ],
        TranslationPreset::Compatible => &[
            ("BOX64_DYNAREC_STRONGMEM", "3"),
            ("BOX64_DYNAREC_BIGBLOCK", "0"),
            ("BOX64_DYNAREC_FORWARD", "0"),
            ("BOX64_DYNAREC_SAFEFLAGS", "2"),
            ("BOX64_DYNAREC_FASTNAN", "0"),
            ("BOX64_DYNAREC_FASTROUND", "0"),
            ("BOX64_DYNAREC_X87DOUBLE", "1"),
            ("BOX64_DYNAREC_CALLRET", "0"),
            ("BOX64_DYNAREC_DIV0", "1"),
        ],
        TranslationPreset::Custom => &[],
    };
    put(env, tuning);
}

pub(crate) fn mesa_size(mb: u32) -> String {
    if mb % 1024 == 0 {
        format!("{}G", mb / 1024)
    } else {
        format!("{mb}M")
    }
}

pub(crate) fn tell_dxvk(options: &str, env: &mut Env) {
    let all = env.entry("DXVK_CONFIG".into()).or_default();
    if !all.is_empty() {
        all.push(';');
    }
    all.push_str(options);
}

pub(crate) fn graphics(settings: &Settings, cache: &str, env: &mut Env) {
    let level = if settings.direct_debug {
        "info"
    } else {
        "error"
    };
    put(
        env,
        &[
            ("DXVK_LOG_PATH", "none"),
            ("DXVK_LOG_LEVEL", level),
            ("D7VK_LOG_PATH", "none"),
            ("D7VK_LOG_LEVEL", level),
            ("DXVK_SHADER_CACHE_PATH", cache),
            ("DXVK_SHADER_CACHE", "1"),
            ("DXVK_STATE_CACHE_PATH", cache),
            ("VKD3D_SHADER_CACHE_PATH", cache),
            ("MESA_SHADER_CACHE_DIR", cache),
            (
                "VKD3D_DEBUG",
                if settings.direct_debug { "warn" } else { "err" },
            ),
            ("VKD3D_SHADER_DEBUG", "none"),
        ],
    );
    env.insert(
        "DIRECTEC_PIPELINE_CACHE".into(),
        format!("{cache}/pipelines"),
    );
    let images = match settings.frame_gen {
        FrameGen::Off => 1,
        FrameGen::X2 => 2,
        FrameGen::X3 => 3,
    };
    if images != 1 {
        env.insert("DIRECTEC_FRAMEGEN".into(), images.to_string());
    }
    let flow = settings.frame_preset.flow();
    env.insert("DIRECTEC_FLOW".into(), flow.to_string());
    let mut dxvk: Vec<String> = env.remove("DXVK_CONFIG").into_iter().collect();
    if settings.fps_cap > 0 {
        env.insert("DIRECTEC_FPS_CAP".into(), settings.fps_cap.to_string());
    }
    if settings.vram_limit_mb > 0 {
        env.insert(
            "DIRECTEC_VRAM_MB".into(),
            settings.vram_limit_mb.to_string(),
        );
        dxvk.push(format!("dxgi.maxDeviceMemory={}", settings.vram_limit_mb));
        dxvk.push(format!(
            "d3d9.maxAvailableMemory={}",
            settings.vram_limit_mb.min(4096)
        ));
    }
    if !dxvk.is_empty() {
        env.insert("DXVK_CONFIG".into(), dxvk.join(";"));
    }
    if settings.async_cache {
        put(env, &[("DXVK_ASYNC", "1")]);
    }
    put(env, &[(Power::VARIABLE, power(settings.power_mode).name())]);
    if settings.gpu_turbo {
        put(env, &[("DIRECTEC_GPU_TURBO", "1")]);
    }
    if settings.hdr {
        put(env, &[("DXVK_HDR", "1"), ("DIRECTEC_HDR", "1")]);
    }
    if settings.ubwc == Tristate::Off {
        put(env, &[("TU_DEBUG", "noubwc")]);
    }

    let bcn = match settings.bcn_mode {
        BcnMode::Auto => "auto",
        BcnMode::Full => "full",
        BcnMode::Partial => "partial",
        BcnMode::None => "none",
    };
    put(env, &[("DIRECTEC_BCN", bcn)]);
}

pub fn power(mode: PowerMode) -> Power {
    match mode {
        PowerMode::Battery => Power::Battery,
        PowerMode::Balanced => Power::Balanced,
        PowerMode::Performance => Power::Performance,
    }
}

pub(crate) fn audio(settings: &Settings, env: &mut Env) {
    let backend = match settings.audio {
        AudioBackend::OpenSl => "opensl",
        _ => "aaudio",
    };
    put(env, &[("DIRECTEC_AUDIO", backend)]);
    if settings.audio_buffer_ms > 0 {
        env.insert(
            "DIRECTEC_AUDIO_BUFFER_MS".into(),
            settings.audio_buffer_ms.to_string(),
        );
    }
}

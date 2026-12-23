// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Translation of settings into the variables each component documents.

use directec_auto_profiler::{
    AudioBackend, BcnMode, BcnType, FrameGen, ResourceType, Settings, TranslationPreset, Tristate,
    Upscaler,
};
use std::collections::BTreeMap;

pub(crate) type Env = BTreeMap<String, String>;

fn put(env: &mut Env, pairs: &[(&str, &str)]) {
    for (key, value) in pairs {
        env.insert((*key).to_owned(), (*value).to_owned());
    }
}

/// FEX, documented in `FEXCore/Source/Interface/Config/Config.json.in`.
pub(crate) fn fex(preset: TranslationPreset, cache: &str, env: &mut Env) {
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
    // Self-checking programs must not run code cached from another session.
    let disk_cache = if preset == TranslationPreset::Compatible {
        "0"
    } else {
        "1"
    };
    put(env, &[("FEX_DISKCACHE", disk_cache)]);
    // FEX puts the names of its files right after this.
    env.insert("FEX_DISKCACHEPATH".into(), format!("{cache}/"));
}

/// Box64, documented in `docs/USAGE.md`.
pub(crate) fn box64(preset: TranslationPreset, cache: &str, env: &mut Env) {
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
    let cache_mode = if preset == TranslationPreset::Compatible {
        "0"
    } else {
        "1"
    };
    put(
        env,
        &[
            ("BOX64_LOG", "0"),
            ("BOX64_NOBANNER", "1"),
            ("BOX64_DYNACACHE", cache_mode),
            ("BOX64_DYNACACHE_FOLDER", cache),
        ],
    );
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
            // The same, before DXVK 2.7.
            ("DXVK_STATE_CACHE_PATH", cache),
            ("VKD3D_SHADER_CACHE_PATH", cache),
            // The drivers of Mesa keep nothing on Android unless told to.
            ("MESA_SHADER_CACHE_DISABLE", "false"),
            ("MESA_SHADER_CACHE_DIR", cache),
            (
                "VKD3D_DEBUG",
                if settings.direct_debug {
                    "warn"
                } else {
                    "none"
                },
            ),
            ("VKD3D_SHADER_DEBUG", "none"),
        ],
    );
    // The drivers of phones keep nothing at all: our Vulkan loader does it.
    env.insert(
        "DIRECTEC_PIPELINE_CACHE".into(),
        format!("{cache}/pipelines"),
    );
    let images = match settings.frame_gen {
        FrameGen::Off => 1,
        FrameGen::X2 => 2,
        FrameGen::X3 => 3,
        FrameGen::X4 => 4,
    };
    if images > 1 {
        env.insert("DIRECTEC_FRAMEGEN".into(), images.to_string());
    }
    let mut dxvk = Vec::new();
    if settings.fps_cap > 0 {
        // Each library delays the game itself, which is the most responsive. The
        // loader then gives whole refresh periods to the frames, and also limits
        // the games that use none of them.
        env.insert("DIRECTEC_FPS_CAP".into(), settings.fps_cap.to_string());
        // Generated images count: the game only draws its share.
        let rate = settings.fps_cap.div_ceil(images);
        env.insert("VKD3D_FRAME_RATE".into(), rate.to_string());
        // The first name since DXVK 3, the others before.
        for option in ["dxvk", "dxgi", "d3d9"] {
            dxvk.push(format!("{option}.maxFrameRate={rate}"));
        }
    }
    if settings.vram_limit_mb > 0 {
        // The loader clamps the Vulkan heaps, which covers D3D12 and OpenGL.
        // DXVK also wants its own figure for the adapter description.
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
        // Read by GPLAsync builds, ignored by vanilla DXVK.
        put(env, &[("DXVK_ASYNC", "1")]);
    }
    if settings.gpu_turbo {
        put(env, &[("DIRECTEC_GPU_TURBO", "1")]);
    }
    if settings.hdr {
        put(env, &[("DXVK_HDR", "1"), ("DIRECTEC_HDR", "1")]);
    }
    if settings.ubwc == Tristate::Off {
        put(env, &[("TU_DEBUG", "noubwc"), ("DIRECTEC_UBWC", "0")]);
    }
    let resource = match settings.resource_type {
        ResourceType::Auto => "auto",
        ResourceType::Ahb => "ahb",
        ResourceType::Dmabuf => "dmabuf",
        ResourceType::Opaque => "opaque",
    };
    put(env, &[("DIRECTEC_RESOURCE", resource)]);

    let bcn = match settings.bcn_mode {
        BcnMode::Auto => "auto",
        BcnMode::Full => "full",
        BcnMode::Partial => "partial",
        BcnMode::None => "none",
    };
    let decoder = match settings.bcn_type {
        BcnType::Auto => "auto",
        BcnType::Software => "software",
        BcnType::Compute => "compute",
    };
    put(
        env,
        &[("DIRECTEC_BCN", bcn), ("DIRECTEC_BCN_TYPE", decoder)],
    );
    if settings.bcn_cache {
        env.insert("DIRECTEC_BCN_CACHE".into(), format!("{cache}/bcn"));
    }

    if settings.upscaler == Upscaler::Spatial {
        put(env, &[("DIRECTEC_UPSCALER", "spatial")]);
        env.insert("DIRECTEC_SHARPNESS".into(), settings.sharpness.to_string());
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

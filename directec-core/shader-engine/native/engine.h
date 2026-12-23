// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
#pragma once

#include <stddef.h>
#include <stdint.h>

extern "C" {
struct DirectecRecorder;

enum DirectecObject : uint32_t {
    DIRECTEC_SAMPLER = 0,
    DIRECTEC_YCBCR_CONVERSION = 1,
    DIRECTEC_SET_LAYOUT = 2,
    DIRECTEC_PIPELINE_LAYOUT = 3,
    DIRECTEC_SHADER_MODULE = 4,
    DIRECTEC_RENDER_PASS = 5,
    DIRECTEC_RENDER_PASS_2 = 6,
};

enum DirectecPipelines : uint32_t {
    DIRECTEC_GRAPHICS = 6,
    DIRECTEC_COMPUTE = 7,
    DIRECTEC_RAY_TRACING = 9,
};

DirectecRecorder *directec_recorder_new(const char *path, const char *used, const char *const *known, size_t known_count,
                                        const void *application, const void *features,
                                        const void *enabled_features);
void directec_recorder_free(DirectecRecorder *recorder);
bool directec_record(DirectecRecorder *recorder, DirectecObject kind, uint64_t handle, const void *info);
bool directec_record_pipelines(DirectecRecorder *recorder, DirectecPipelines kind, uint32_t count,
                               const void *infos, const uint64_t *pipelines, void *device,
                               void *identify);

struct DirectecPipeline {
    uint32_t tag;
    uint32_t reserved;
    uint64_t hash;
};

enum DirectecOutcome : uint32_t {
    DIRECTEC_COMPILED = 0,
    DIRECTEC_UNSUPPORTED = 1,
    DIRECTEC_FAILED = 2,
};

struct DirectecReplay {
    const char *const *archives;
    size_t archive_count;
    uint64_t application;
    const DirectecPipeline *pipelines;
    size_t pipeline_count;
    uint32_t threads;
    void *user;
    void (*begin)(void *user, uint32_t thread, size_t index);
    void (*end)(void *user, uint32_t thread, size_t index, DirectecOutcome outcome);
    bool (*is_cancelled)(void *user);
};

bool directec_replay(const DirectecReplay *replay);
}

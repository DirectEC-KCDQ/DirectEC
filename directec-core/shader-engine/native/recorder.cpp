// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Keeps the description of the pipelines a program creates, with Fossilize.

#include "engine.h"
#include "volk.h"
#include "fossilize.hpp"
#include "fossilize_db.hpp"

#include <memory>

using namespace Fossilize;

struct DirectecRecorder {
    // Used by the recorder until it is destroyed.
    std::unique_ptr<DatabaseInterface> database;
    std::unique_ptr<DatabaseInterface> used;
    std::unique_ptr<StateRecorder> state;
};

template <typename T> static T handle(uint64_t value) {
    return reinterpret_cast<T>(static_cast<uintptr_t>(value));
}

template <typename T> static const T &as(const void *info) {
    return *static_cast<const T *>(info);
}

DirectecRecorder *directec_recorder_new(const char *path, const char *used, const char *const *known, size_t known_count,
                                        const void *application, const void *features,
                                        const void *enabled_features) {
    std::unique_ptr<DirectecRecorder> recorder(new DirectecRecorder);
    recorder->database.reset(create_concurrent_database(path, DatabaseMode::Append, known, known_count));
    recorder->used.reset(create_concurrent_database(used, DatabaseMode::Append, nullptr, 0));
    recorder->state.reset(new StateRecorder);
    if (!recorder->database)
        return nullptr;
    StateRecorder &state = *recorder->state;
    state.set_database_enable_compression(true);
    state.set_database_enable_checksum(true);
    // Fossilize does not know the extensions of this structure, which are never needed to
    // compile.
    auto *program = static_cast<const VkApplicationInfo *>(application);
    if (program && !program->pNext && !state.record_application_info(*program))
        return nullptr;

    // Older programs give their features apart from the chain.
    VkPhysicalDeviceFeatures2 whole = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2};
    if (enabled_features) {
        whole.pNext = const_cast<void *>(features);
        whole.features = as<VkPhysicalDeviceFeatures>(enabled_features);
        features = &whole;
    }
    if (features && !state.record_physical_device_features(features))
        return nullptr;
    state.set_pipeline_use_database_interface(recorder->used.get());
    state.init_recording_thread(recorder->database.get());
    return recorder.release();
}

void directec_recorder_free(DirectecRecorder *recorder) {
    if (!recorder)
        return;
    recorder->state.reset();
    delete recorder;
}

bool directec_record(DirectecRecorder *recorder, DirectecObject kind, uint64_t object, const void *info) {
    StateRecorder &state = *recorder->state;
    switch (kind) {
    case DIRECTEC_SAMPLER:
        return state.record_sampler(handle<VkSampler>(object), as<VkSamplerCreateInfo>(info));
    case DIRECTEC_YCBCR_CONVERSION:
        return state.record_ycbcr_conversion(handle<VkSamplerYcbcrConversion>(object),
                                             as<VkSamplerYcbcrConversionCreateInfo>(info));
    case DIRECTEC_SET_LAYOUT: {
        auto &layout = as<VkDescriptorSetLayoutCreateInfo>(info);
        // Such a layout is never part of a pipeline.
        if (layout.flags & VK_DESCRIPTOR_SET_LAYOUT_CREATE_HOST_ONLY_POOL_BIT_EXT)
            return true;
        return state.record_descriptor_set_layout(handle<VkDescriptorSetLayout>(object), layout);
    }
    case DIRECTEC_PIPELINE_LAYOUT:
        return state.record_pipeline_layout(handle<VkPipelineLayout>(object),
                                            as<VkPipelineLayoutCreateInfo>(info));
    case DIRECTEC_SHADER_MODULE:
        return state.record_shader_module(handle<VkShaderModule>(object), as<VkShaderModuleCreateInfo>(info));
    case DIRECTEC_RENDER_PASS:
        return state.record_render_pass(handle<VkRenderPass>(object), as<VkRenderPassCreateInfo>(info));
    case DIRECTEC_RENDER_PASS_2:
        return state.record_render_pass2(handle<VkRenderPass>(object), as<VkRenderPassCreateInfo2>(info));
    }
    return false;
}

static VkPipelineBindPoint bind_point(DirectecPipelines kind) {
    switch (kind) {
    case DIRECTEC_COMPUTE:
        return VK_PIPELINE_BIND_POINT_COMPUTE;
    case DIRECTEC_RAY_TRACING:
        return VK_PIPELINE_BIND_POINT_RAY_TRACING_KHR;
    default:
        return VK_PIPELINE_BIND_POINT_GRAPHICS;
    }
}

bool directec_record_pipelines(DirectecRecorder *recorder, DirectecPipelines kind, uint32_t count,
                               const void *infos, const uint64_t *handles, void *device,
                               void *identify) {
    static_assert(sizeof(VkPipeline) == sizeof(uint64_t), "handles are 64-bit");
    StateRecorder &state = *recorder->state;
    auto *pipelines = reinterpret_cast<const VkPipeline *>(handles);
    auto owner = static_cast<VkDevice>(device);
    auto identifier = reinterpret_cast<PFN_vkGetShaderModuleCreateInfoIdentifierEXT>(identify);
    bool is_complete = true;
    for (uint32_t i = 0; i < count; i++) {
        bool is_recorded = false;
        switch (kind) {
        case DIRECTEC_GRAPHICS:
            is_recorded = state.record_graphics_pipeline(
                pipelines[i], static_cast<const VkGraphicsPipelineCreateInfo *>(infos)[i], pipelines, count, 0,
                owner, identifier);
            break;
        case DIRECTEC_COMPUTE:
            is_recorded = state.record_compute_pipeline(
                pipelines[i], static_cast<const VkComputePipelineCreateInfo *>(infos)[i], pipelines, count, 0,
                owner, identifier);
            break;
        case DIRECTEC_RAY_TRACING:
            is_recorded = state.record_raytracing_pipeline(
                pipelines[i], static_cast<const VkRayTracingPipelineCreateInfoKHR *>(infos)[i], pipelines, count, 0,
                owner, identifier);
            break;
        }
        // Creating it is using it: the driver compiles it, or finds it ready.
        if (is_recorded && pipelines[i] != VK_NULL_HANDLE)
            is_recorded = state.record_pipeline_use(pipelines[i], bind_point(kind));
        is_complete &= is_recorded;
    }
    return is_complete;
}

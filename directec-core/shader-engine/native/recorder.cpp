// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#include "engine.h"
#include "volk.h"
#include "fossilize.hpp"
#include "fossilize_db.hpp"

#include <memory>

using namespace Fossilize;

namespace {
struct Forgetful : DatabaseInterface {
    Forgetful() : DatabaseInterface(DatabaseMode::OverWrite) {}
    bool prepare() override { return true; }
    bool read_entry(ResourceTag, Hash, size_t *, void *, PayloadReadFlags) override { return false; }
    bool write_entry(ResourceTag, Hash, const void *, size_t, PayloadWriteFlags) override { return true; }
    bool has_entry(ResourceTag, Hash) override { return false; }
    bool get_hash_list_for_resource_tag(ResourceTag, size_t *count, Hash *) override {
        *count = 0;
        return true;
    }
    void flush() override {}
    const char *get_db_path_for_hash(ResourceTag, Hash) override { return nullptr; }
};
}

struct DirectecRecorder {
    Forgetful names;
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
    auto *program = static_cast<const VkApplicationInfo *>(application);
    if (program && !program->pNext && !state.record_application_info(*program))
        return nullptr;

    VkPhysicalDeviceFeatures2 whole = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2};
    if (enabled_features) {
        whole.pNext = const_cast<void *>(features);
        whole.features = as<VkPhysicalDeviceFeatures>(enabled_features);
        features = &whole;
    }
    if (features && !state.record_physical_device_features(features))
        return nullptr;
    state.set_pipeline_use_database_interface(recorder->used.get());
    state.set_module_identifier_database_interface(&recorder->names);
    state.set_on_use_database_interface(&recorder->names);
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

template <typename Info> static bool is_made_of_binaries(const Info &info) {
    for (auto *next = static_cast<const VkBaseInStructure *>(info.pNext); next; next = next->pNext)
        if (next->sType == VK_STRUCTURE_TYPE_PIPELINE_BINARY_INFO_KHR)
            return as<VkPipelineBinaryInfoKHR>(next).binaryCount != 0;
    return false;
}

static bool forget(StateRecorder &state, DirectecPipelines kind, VkPipeline pipeline) {
    const auto nowhere = handle<VkPipelineLayout>(UINT64_MAX);
    switch (kind) {
    case DIRECTEC_GRAPHICS: {
        VkGraphicsPipelineCreateInfo info = {VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO};
        info.layout = nowhere;
        return state.record_graphics_pipeline(pipeline, info, nullptr, 0);
    }
    case DIRECTEC_COMPUTE: {
        VkShaderModuleCreateInfo code = {VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO};
        VkComputePipelineCreateInfo info = {VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO};
        info.stage = {VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, &code};
        info.stage.stage = VK_SHADER_STAGE_COMPUTE_BIT;
        info.stage.pName = "main";
        info.layout = nowhere;
        return state.record_compute_pipeline(pipeline, info, nullptr, 0);
    }
    case DIRECTEC_RAY_TRACING: {
        VkRayTracingPipelineCreateInfoKHR info = {VK_STRUCTURE_TYPE_RAY_TRACING_PIPELINE_CREATE_INFO_KHR};
        info.layout = nowhere;
        return state.record_raytracing_pipeline(pipeline, info, nullptr, 0);
    }
    }
    return false;
}

template <typename Info> static const Info &nth(const void *infos, uint32_t index) {
    return static_cast<const Info *>(infos)[index];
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
        bool is_recorded = false, has_binaries = false;
        switch (kind) {
        case DIRECTEC_GRAPHICS:
            has_binaries = is_made_of_binaries(nth<VkGraphicsPipelineCreateInfo>(infos, i));
            is_recorded = !has_binaries && state.record_graphics_pipeline(pipelines[i], nth<VkGraphicsPipelineCreateInfo>(infos, i),
                                                                    pipelines, count, 0, owner, identifier);
            break;
        case DIRECTEC_COMPUTE:
            has_binaries = is_made_of_binaries(nth<VkComputePipelineCreateInfo>(infos, i));
            is_recorded = !has_binaries && state.record_compute_pipeline(pipelines[i], nth<VkComputePipelineCreateInfo>(infos, i),
                                                                    pipelines, count, 0, owner, identifier);
            break;
        case DIRECTEC_RAY_TRACING:
            has_binaries = is_made_of_binaries(nth<VkRayTracingPipelineCreateInfoKHR>(infos, i));
            is_recorded = !has_binaries && state.record_raytracing_pipeline(pipelines[i], nth<VkRayTracingPipelineCreateInfoKHR>(infos, i),
                                                                    pipelines, count, 0, owner, identifier);
            break;
        }
        if (pipelines[i] != VK_NULL_HANDLE) {
            if (is_recorded)
                is_recorded = state.record_pipeline_use(pipelines[i], bind_point(kind));
            else
                forget(state, kind, pipelines[i]);
        }
        is_complete &= is_recorded;
    }
    return is_complete;
}

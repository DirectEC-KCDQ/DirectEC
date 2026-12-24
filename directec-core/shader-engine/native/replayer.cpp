// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

#include "engine.h"
#include "device.hpp"
#include "fossilize.hpp"
#include "fossilize_db.hpp"
#include "fossilize_feature_filter.hpp"
#include "layer/utils.hpp"
#include "rapidjson/document.h"

#include <atomic>
#include <memory>
#include <mutex>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <pthread.h>
#include <vector>

using namespace Fossilize;

namespace {
const size_t BATCH = 256;
const size_t STACK = 8 << 20;
const uint32_t DEEPEST = 16;

struct Application : StateCreatorInterface {
    const VkApplicationInfo *info = nullptr;
    const VkPhysicalDeviceFeatures2 *features = nullptr;

    void set_application_info(Hash, const VkApplicationInfo *app,
                              const VkPhysicalDeviceFeatures2 *enabled) override {
        info = app;
        features = enabled;
    }
    bool enqueue_create_sampler(Hash, const VkSamplerCreateInfo *, VkSampler *) override { return false; }
    bool enqueue_create_descriptor_set_layout(Hash, const VkDescriptorSetLayoutCreateInfo *,
                                              VkDescriptorSetLayout *) override { return false; }
    bool enqueue_create_pipeline_layout(Hash, const VkPipelineLayoutCreateInfo *, VkPipelineLayout *) override {
        return false;
    }
    bool enqueue_create_shader_module(Hash, const VkShaderModuleCreateInfo *, VkShaderModule *) override {
        return false;
    }
    bool enqueue_create_render_pass(Hash, const VkRenderPassCreateInfo *, VkRenderPass *) override { return false; }
    bool enqueue_create_render_pass2(Hash, const VkRenderPassCreateInfo2 *, VkRenderPass *) override {
        return false;
    }
    bool enqueue_create_compute_pipeline(Hash, const VkComputePipelineCreateInfo *, VkPipeline *) override {
        return false;
    }
    bool enqueue_create_graphics_pipeline(Hash, const VkGraphicsPipelineCreateInfo *, VkPipeline *) override {
        return false;
    }
    bool enqueue_create_raytracing_pipeline(Hash, const VkRayTracingPipelineCreateInfoKHR *,
                                            VkPipeline *) override { return false; }
};

bool read_blob(DatabaseInterface &database, ResourceTag tag, Hash hash, std::vector<uint8_t> &blob) {
    size_t size = 0;
    if (!database.read_entry(tag, hash, &size, nullptr, PAYLOAD_READ_NO_FLAGS))
        return false;
    blob.resize(size);
    return database.read_entry(tag, hash, &size, blob.data(), PAYLOAD_READ_NO_FLAGS);
}

template <typename Info> void force_compilation(const Info *info) {
    auto *create = const_cast<Info *>(info);
    create->flags &= ~VkPipelineCreateFlags(VK_PIPELINE_CREATE_FAIL_ON_PIPELINE_COMPILE_REQUIRED_BIT |
                                            VK_PIPELINE_CREATE_EARLY_RETURN_ON_FAILURE_BIT);
    auto *flags = const_cast<VkPipelineCreateFlags2CreateInfoKHR *>(find_pnext<VkPipelineCreateFlags2CreateInfoKHR>(
        VK_STRUCTURE_TYPE_PIPELINE_CREATE_FLAGS_2_CREATE_INFO_KHR, create->pNext));
    if (flags)
        flags->flags &= ~VkPipelineCreateFlags2KHR(VK_PIPELINE_CREATE_2_FAIL_ON_PIPELINE_COMPILE_REQUIRED_BIT_KHR |
                                                   VK_PIPELINE_CREATE_2_EARLY_RETURN_ON_FAILURE_BIT_KHR);
}

class Worker : public StateCreatorInterface {
public:
    Worker(const DirectecReplay &replay, VulkanDevice &device, std::unique_ptr<DatabaseInterface> database)
        : replay_(replay), device_(device), database_(std::move(database)), replayer_(new StateReplayer) {}
    ~Worker() { clear(); }

    void run(uint32_t thread, std::atomic<size_t> &next) {
        std::vector<uint8_t> blob;
        size_t done = 0;
        while (!replay_.is_cancelled(replay_.user)) {
            size_t index = next.fetch_add(1, std::memory_order_relaxed);
            if (index >= replay_.pipeline_count)
                break;
            const DirectecPipeline &wanted = replay_.pipelines[index];
            outcome_ = DIRECTEC_FAILED;
            is_unsupported_ = false;
            replay_.begin(replay_.user, thread, index);
            bool is_read = prepare(ResourceTag(wanted.tag), wanted.hash, 0) &&
                           read_blob(*database_, ResourceTag(wanted.tag), wanted.hash, blob) &&
                           replayer_->parse(*this, database_.get(), blob.data(), blob.size());
            if (!is_read)
                outcome_ = is_unsupported_ ? DIRECTEC_UNSUPPORTED : DIRECTEC_FAILED;
            replay_.end(replay_.user, thread, index, outcome_);
            if (++done % BATCH == 0)
                clear();
        }
    }

    bool enqueue_create_sampler(Hash, const VkSamplerCreateInfo *info, VkSampler *sampler) override {
        if (!device_.get_feature_filter().sampler_is_supported(info))
            return refuse();
        static std::mutex conversions;
        std::lock_guard<std::mutex> lock(conversions);
        return keep(device_.create_sampler_with_ycbcr_remap(info, sampler), *sampler, samplers_);
    }

    bool enqueue_create_descriptor_set_layout(Hash, const VkDescriptorSetLayoutCreateInfo *info,
                                              VkDescriptorSetLayout *layout) override {
        if (!device_.get_feature_filter().descriptor_set_layout_is_supported(info))
            return refuse();
        return keep(vkCreateDescriptorSetLayout(device_.get_device(), info, nullptr, layout), *layout, set_layouts_);
    }

    bool enqueue_create_pipeline_layout(Hash, const VkPipelineLayoutCreateInfo *info,
                                        VkPipelineLayout *layout) override {
        if (!device_.get_feature_filter().pipeline_layout_is_supported(info))
            return refuse();
        return keep(vkCreatePipelineLayout(device_.get_device(), info, nullptr, layout), *layout, layouts_);
    }

    bool enqueue_create_shader_module(Hash, const VkShaderModuleCreateInfo *info, VkShaderModule *module) override {
        FeatureFilter &filter = device_.get_feature_filter();
        if (!filter.shader_module_is_supported(info))
            return refuse();
        if (!keep(vkCreateShaderModule(device_.get_device(), info, nullptr, module), *module, modules_))
            return false;
        return filter.register_shader_module_info(*module, info);
    }

    bool enqueue_create_render_pass(Hash, const VkRenderPassCreateInfo *info, VkRenderPass *pass) override {
        if (!device_.get_feature_filter().render_pass_is_supported(info))
            return refuse();
        return keep(vkCreateRenderPass(device_.get_device(), info, nullptr, pass), *pass, passes_);
    }

    bool enqueue_create_render_pass2(Hash, const VkRenderPassCreateInfo2 *info, VkRenderPass *pass) override {
        auto create = vkCreateRenderPass2 ? vkCreateRenderPass2 : vkCreateRenderPass2KHR;
        if (!create || !device_.get_feature_filter().render_pass2_is_supported(info))
            return refuse();
        return keep(create(device_.get_device(), info, nullptr, pass), *pass, passes_);
    }

    bool enqueue_create_graphics_pipeline(Hash, const VkGraphicsPipelineCreateInfo *info,
                                          VkPipeline *pipeline) override {
        if (!device_.get_feature_filter().graphics_pipeline_is_supported(info))
            return refuse();
        VkGraphicsPipelineLibraryFlagsEXT parts = 0;
        if (!is_coherent(info, parts))
            return refuse();
        force_compilation(info);
        if (!finish(vkCreateGraphicsPipelines(device_.get_device(), VK_NULL_HANDLE, 1, info, nullptr, pipeline),
                    *pipeline))
            return false;
        parts_[*pipeline] = parts;
        return true;
    }

    bool enqueue_create_compute_pipeline(Hash, const VkComputePipelineCreateInfo *info,
                                         VkPipeline *pipeline) override {
        if (!device_.get_feature_filter().compute_pipeline_is_supported(info))
            return refuse();
        force_compilation(info);
        return finish(vkCreateComputePipelines(device_.get_device(), VK_NULL_HANDLE, 1, info, nullptr, pipeline),
                      *pipeline);
    }

    bool enqueue_create_raytracing_pipeline(Hash, const VkRayTracingPipelineCreateInfoKHR *info,
                                            VkPipeline *pipeline) override {
        if (!vkCreateRayTracingPipelinesKHR ||
            !device_.get_feature_filter().raytracing_pipeline_is_supported(info))
            return refuse();
        force_compilation(info);
        return finish(vkCreateRayTracingPipelinesKHR(device_.get_device(), VK_NULL_HANDLE, VK_NULL_HANDLE, 1, info,
                                                     nullptr, pipeline),
                      *pipeline);
    }

private:
    bool is_coherent(const VkGraphicsPipelineCreateInfo *info, VkGraphicsPipelineLibraryFlagsEXT &parts) const {
        auto *own = find_pnext<VkGraphicsPipelineLibraryCreateInfoEXT>(
            VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_LIBRARY_CREATE_INFO_EXT, info->pNext);
        auto *made_of = find_pnext<VkPipelineLibraryCreateInfoKHR>(
            VK_STRUCTURE_TYPE_PIPELINE_LIBRARY_CREATE_INFO_KHR, info->pNext);
        parts = own ? own->flags : 0;
        if (!made_of || !made_of->libraryCount)
            return true;
        for (uint32_t i = 0; i < made_of->libraryCount; i++) {
            auto library = parts_.find(made_of->pLibraries[i]);
            if (library == parts_.end() || (library->second & parts))
                return false;
            parts |= library->second;
        }
        auto *newer = find_pnext<VkPipelineCreateFlags2CreateInfoKHR>(
            VK_STRUCTURE_TYPE_PIPELINE_CREATE_FLAGS_2_CREATE_INFO_KHR, info->pNext);
        VkPipelineCreateFlags2KHR flags = newer ? newer->flags : info->flags;
        return (flags & VK_PIPELINE_CREATE_2_LIBRARY_BIT_KHR) ||
               (parts & VK_GRAPHICS_PIPELINE_LIBRARY_PRE_RASTERIZATION_SHADERS_BIT_EXT);
    }

    bool prepare(ResourceTag tag, Hash hash, uint32_t depth) {
        if (depth > DEEPEST || !prepared_[tag].insert(hash).second)
            return depth <= DEEPEST;
        std::vector<uint8_t> blob;
        if (!read_blob(*database_, tag, hash, blob))
            return false;
        rapidjson::Document document;
        document.Parse(reinterpret_cast<const char *>(blob.data()),
                       strnlen(reinterpret_cast<const char *>(blob.data()), blob.size()));
        if (document.HasParseError() || !document.IsObject())
            return false;
        bool is_pipeline = tag == RESOURCE_GRAPHICS_PIPELINE || tag == RESOURCE_COMPUTE_PIPELINE ||
                           tag == RESOURCE_RAYTRACING_PIPELINE;
        if (!visit(document, tag, depth))
            return false;
        return is_pipeline || replayer_->parse(*this, database_.get(), blob.data(), blob.size());
    }

    bool prepare_named(ResourceTag tag, const rapidjson::Value &name, uint32_t depth) {
        if (!name.IsString())
            return false;
        Hash hash = strtoull(name.GetString(), nullptr, 16);
        return !hash || prepare(tag, hash, depth + 1);
    }

    bool prepare_all(ResourceTag tag, const rapidjson::Value &names, uint32_t depth) {
        if (!names.IsArray())
            return false;
        for (const rapidjson::Value &name : names.GetArray())
            if (!prepare_named(tag, name, depth))
                return false;
        return true;
    }

    bool visit(const rapidjson::Value &value, ResourceTag tag, uint32_t depth) {
        if (value.IsArray()) {
            for (const rapidjson::Value &item : value.GetArray())
                if (!visit(item, tag, depth))
                    return false;
        }
        if (!value.IsObject())
            return true;
        for (const auto &member : value.GetObject()) {
            std::string name(member.name.GetString(), member.name.GetStringLength());
            bool is_ready;
            if (name == "layout")
                is_ready = prepare_named(RESOURCE_PIPELINE_LAYOUT, member.value, depth);
            else if (name == "renderPass")
                is_ready = prepare_named(RESOURCE_RENDER_PASS, member.value, depth);
            else if (name == "setLayouts" && member.value.IsArray())
                is_ready = prepare_all(RESOURCE_DESCRIPTOR_SET_LAYOUT, member.value, depth);
            else if (name == "libraries")
                is_ready = prepare_all(tag, member.value, depth);
            else if (name == "basePipelineHandle")
                is_ready = prepare_named(tag, member.value, depth);
            else
                is_ready = visit(member.value, tag, depth);
            if (!is_ready)
                return false;
        }
        return true;
    }

    bool refuse() {
        is_unsupported_ = true;
        return false;
    }

    template <typename T> static bool keep(VkResult result, T object, std::vector<T> &objects) {
        if (result != VK_SUCCESS) {
            LOGE("The driver answers %d.\n", int(result));
            return false;
        }
        objects.push_back(object);
        return true;
    }

    bool finish(VkResult result, VkPipeline pipeline) {
        outcome_ = result == VK_SUCCESS ? DIRECTEC_COMPILED : DIRECTEC_FAILED;
        return keep(result, pipeline, pipelines_);
    }

    void clear() {
        VkDevice device = device_.get_device();
        for (VkPipeline pipeline : pipelines_)
            vkDestroyPipeline(device, pipeline, nullptr);
        for (VkShaderModule module : modules_) {
            device_.get_feature_filter().unregister_shader_module_info(module);
            vkDestroyShaderModule(device, module, nullptr);
        }
        for (VkRenderPass pass : passes_)
            vkDestroyRenderPass(device, pass, nullptr);
        for (VkPipelineLayout layout : layouts_)
            vkDestroyPipelineLayout(device, layout, nullptr);
        for (VkDescriptorSetLayout layout : set_layouts_)
            vkDestroyDescriptorSetLayout(device, layout, nullptr);
        for (VkSampler sampler : samplers_)
            vkDestroySampler(device, sampler, nullptr);
        pipelines_.clear();
        parts_.clear();
        modules_.clear();
        passes_.clear();
        layouts_.clear();
        set_layouts_.clear();
        samplers_.clear();
        for (auto &prepared : prepared_)
            prepared.clear();
        replayer_.reset(new StateReplayer);
    }

    const DirectecReplay &replay_;
    VulkanDevice &device_;
    std::unique_ptr<DatabaseInterface> database_;
    std::unique_ptr<StateReplayer> replayer_;
    DirectecOutcome outcome_ = DIRECTEC_FAILED;
    bool is_unsupported_ = false;
    std::unordered_set<Hash> prepared_[RESOURCE_COUNT];
    std::vector<VkPipeline> pipelines_;
    std::unordered_map<VkPipeline, VkGraphicsPipelineLibraryFlagsEXT> parts_;
    std::vector<VkShaderModule> modules_;
    std::vector<VkRenderPass> passes_;
    std::vector<VkPipelineLayout> layouts_;
    std::vector<VkDescriptorSetLayout> set_layouts_;
    std::vector<VkSampler> samplers_;
};

struct Task {
    const DirectecReplay &replay;
    VulkanDevice &device;
    std::atomic<size_t> &next;
    std::unique_ptr<DatabaseInterface> database;
    uint32_t index;
};

void *run_task(void *data) {
    std::unique_ptr<Task> task(static_cast<Task *>(data));
    Worker(task->replay, task->device, std::move(task->database)).run(task->index, task->next);
    return nullptr;
}

std::unique_ptr<DatabaseInterface> open_archives(const DirectecReplay &replay) {
    std::unique_ptr<DatabaseInterface> database(
        create_concurrent_database(nullptr, DatabaseMode::ReadOnly, replay.archives, replay.archive_count));
    if (database && !database->prepare())
        database.reset();
    return database;
}
}

bool directec_replay(const DirectecReplay *replay) {
    std::unique_ptr<DatabaseInterface> database = open_archives(*replay);
    if (!database)
        return false;

    Application application;
    StateReplayer replayer;
    if (replay->application) {
        std::vector<uint8_t> blob;
        if (!read_blob(*database, RESOURCE_APPLICATION_INFO, replay->application, blob) ||
            !replayer.parse(application, database.get(), blob.data(), blob.size()))
            return false;
    }
    VulkanDevice::Options options;
    options.application_info = application.info;
    options.features = application.features;
    VulkanDevice device;
    if (!device.init_device(options))
        return false;

    std::atomic<size_t> next(0);
    std::vector<pthread_t> threads;
    pthread_attr_t attributes;
    pthread_attr_init(&attributes);
    pthread_attr_setstacksize(&attributes, STACK);
    for (uint32_t i = 1; i < replay->threads; i++) {
        std::unique_ptr<DatabaseInterface> own = open_archives(*replay);
        if (!own)
            break;
        std::unique_ptr<Task> task(new Task{*replay, device, next, std::move(own), i});
        pthread_t thread;
        if (pthread_create(&thread, &attributes, run_task, task.get()) != 0)
            break;
        task.release();
        threads.push_back(thread);
    }
    pthread_attr_destroy(&attributes);
    Worker(*replay, device, std::move(database)).run(0, next);
    for (pthread_t thread : threads)
        pthread_join(thread, nullptr);
    return true;
}

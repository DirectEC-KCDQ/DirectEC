// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! What the Vulkan driver of the system says of itself.

use crate::direct3d::{self, Abilities, Support};
use ash::vk;
use serde::Serialize;
use std::ffi::CStr;

#[derive(Debug, Default, Serialize)]
pub struct Graphics {
    /// Vulkan device, empty without a driver.
    pub gpu: String,
    pub vulkan: String,
    /// Name and version of the driver.
    pub driver: String,
    pub bc_textures: bool,
    pub direct3d: Vec<Support>,
}

/// Names the members that are true.
macro_rules! collect {
    ($names:ident, $from:expr, $($member:ident => $name:literal,)*) => {
        $(if $from.$member == vk::TRUE {
            $names.insert($name.to_owned());
        })*
    };
}

fn text(name: Result<&CStr, std::ffi::FromBytesUntilNulError>) -> String {
    name.map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn version_of(version: u32) -> String {
    let (major, minor, patch) = (
        vk::api_version_major(version),
        vk::api_version_minor(version),
        vk::api_version_patch(version),
    );
    format!("{major}.{minor}.{patch}")
}

const QUALCOMM: u32 = 0x5143;

/// `None` without a driver.
pub fn read() -> Option<Graphics> {
    // SAFETY: the library comes with the system, whose driver is trusted to follow the
    // specification, and the instance is not used after its destruction.
    unsafe {
        let entry = ash::Entry::load().ok()?;
        let application = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let info = vk::InstanceCreateInfo::default().application_info(&application);
        let instance = entry.create_instance(&info, None).ok()?;
        let devices = instance.enumerate_physical_devices().unwrap_or_default();
        let graphics = devices.first().map(|&device| describe(&instance, device));
        instance.destroy_instance(None);
        graphics
    }
}

/// # Safety
/// `device` must be one of `instance`.
unsafe fn describe(instance: &ash::Instance, device: vk::PhysicalDevice) -> Graphics {
    let mut driver = vk::PhysicalDeviceDriverProperties::default();
    // SAFETY: according to the caller, with valid structures.
    let (abilities, properties) = unsafe {
        let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut driver);
        instance.get_physical_device_properties2(device, &mut properties);
        let properties = properties.properties;
        (abilities(instance, device, &properties), properties)
    };
    let name = text(driver.driver_name_as_c_str());
    let details = text(driver.driver_info_as_c_str());
    let details = details.lines().next().unwrap_or_default();
    // Qualcomm writes a whole report there, but numbers its versions like Vulkan.
    let version = if properties.vendor_id == QUALCOMM {
        version_of(properties.driver_version & 0x1fff_ffff)
    } else {
        details.to_owned()
    };
    Graphics {
        gpu: text(properties.device_name_as_c_str()),
        vulkan: version_of(properties.api_version),
        driver: format!("{name} {version}").trim().to_owned(),
        bc_textures: abilities.names.contains("textureCompressionBC"),
        direct3d: abilities.support().into(),
    }
}

/// # Safety
/// `device` must be one of `instance`.
unsafe fn abilities(
    instance: &ash::Instance,
    device: vk::PhysicalDevice,
    properties: &vk::PhysicalDeviceProperties,
) -> Abilities {
    let version = properties.api_version;
    let mut found = Abilities {
        vulkan: (
            vk::api_version_major(version),
            vk::api_version_minor(version),
        ),
        ..Abilities::default()
    };
    // Structures of a later version may not be given to the driver.
    if found.vulkan < (1, 3) {
        return found;
    }
    // SAFETY: according to the caller, with valid structures. Drivers leave those of
    // extensions they do not know as they are: false.
    unsafe {
        features(instance, device, &mut found);
        limits(instance, device, properties, &mut found);
        if reads_all_formats(instance, device) {
            found.names.insert(direct3d::TYPED_LOADS.to_owned());
        }
        for family in instance.get_physical_device_queue_family_properties(device) {
            let flags = family.queue_flags;
            if flags.contains(vk::QueueFlags::SPARSE_BINDING) {
                found.names.insert(direct3d::SPARSE_QUEUE.to_owned());
            }
            if flags.contains(vk::QueueFlags::TRANSFER) && family.timestamp_valid_bits > 0 {
                found.names.insert(direct3d::COPY_TIMES.to_owned());
            }
        }
        let extensions = instance.enumerate_device_extension_properties(device);
        for extension in extensions.unwrap_or_default() {
            let name = text(extension.extension_name_as_c_str());
            if direct3d::EXTENSIONS.contains(&name.as_str()) {
                found.names.insert(name);
            }
        }
    }
    found
}

/// # Safety
/// `device` must be one of `instance`, for Vulkan 1.3.
unsafe fn features(instance: &ash::Instance, device: vk::PhysicalDevice, found: &mut Abilities) {
    let mut vulkan_11 = vk::PhysicalDeviceVulkan11Features::default();
    let mut vulkan_12 = vk::PhysicalDeviceVulkan12Features::default();
    let mut vulkan_13 = vk::PhysicalDeviceVulkan13Features::default();
    let mut clip = vk::PhysicalDeviceDepthClipEnableFeaturesEXT::default();
    let mut robust = vk::PhysicalDeviceRobustness2FeaturesEXT::default();
    let mut fifth = vk::PhysicalDeviceMaintenance5FeaturesKHR::default();
    let mut sixth = vk::PhysicalDeviceMaintenance6FeaturesKHR::default();
    let mut divisor = vk::PhysicalDeviceVertexAttributeDivisorFeaturesKHR::default();
    let mut interlock = vk::PhysicalDeviceFragmentShaderInterlockFeaturesEXT::default();
    let mut rays = vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default();
    let mut structure = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default();
    let mut query = vk::PhysicalDeviceRayQueryFeaturesKHR::default();
    let mut shading = vk::PhysicalDeviceFragmentShadingRateFeaturesKHR::default();
    let mut mesh = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
    let mut atomics = vk::PhysicalDeviceShaderImageAtomicInt64FeaturesEXT::default();
    let mut all = vk::PhysicalDeviceFeatures2::default()
        .push_next(&mut vulkan_11)
        .push_next(&mut vulkan_12)
        .push_next(&mut vulkan_13)
        .push_next(&mut clip)
        .push_next(&mut robust)
        .push_next(&mut fifth)
        .push_next(&mut sixth)
        .push_next(&mut divisor)
        .push_next(&mut interlock)
        .push_next(&mut rays)
        .push_next(&mut structure)
        .push_next(&mut query)
        .push_next(&mut shading)
        .push_next(&mut mesh)
        .push_next(&mut atomics);
    // SAFETY: according to the caller.
    unsafe { instance.get_physical_device_features2(device, &mut all) };
    let core = all.features;
    let names = &mut found.names;
    collect!(names, core,
        depth_bias_clamp => "depthBiasClamp",
        depth_bounds => "depthBounds",
        depth_clamp => "depthClamp",
        draw_indirect_first_instance => "drawIndirectFirstInstance",
        dual_src_blend => "dualSrcBlend",
        fill_mode_non_solid => "fillModeNonSolid",
        fragment_stores_and_atomics => "fragmentStoresAndAtomics",
        full_draw_index_uint32 => "fullDrawIndexUint32",
        geometry_shader => "geometryShader",
        image_cube_array => "imageCubeArray",
        independent_blend => "independentBlend",
        logic_op => "logicOp",
        multi_draw_indirect => "multiDrawIndirect",
        multi_viewport => "multiViewport",
        occlusion_query_precise => "occlusionQueryPrecise",
        robust_buffer_access => "robustBufferAccess",
        sample_rate_shading => "sampleRateShading",
        sampler_anisotropy => "samplerAnisotropy",
        shader_clip_distance => "shaderClipDistance",
        shader_cull_distance => "shaderCullDistance",
        shader_image_gather_extended => "shaderImageGatherExtended",
        shader_int16 => "shaderInt16",
        shader_int64 => "shaderInt64",
        shader_resource_min_lod => "shaderResourceMinLod",
        shader_resource_residency => "shaderResourceResidency",
        shader_sampled_image_array_dynamic_indexing => "shaderSampledImageArrayDynamicIndexing",
        sparse_binding => "sparseBinding",
        sparse_residency_aliased => "sparseResidencyAliased",
        sparse_residency_buffer => "sparseResidencyBuffer",
        sparse_residency_image2_d => "sparseResidencyImage2D",
        sparse_residency_image3_d => "sparseResidencyImage3D",
        tessellation_shader => "tessellationShader",
        texture_compression_bc => "textureCompressionBC",
        vertex_pipeline_stores_and_atomics => "vertexPipelineStoresAndAtomics",
    );
    collect!(names, vulkan_11,
        shader_draw_parameters => "shaderDrawParameters",
        storage_buffer16_bit_access => "storageBuffer16BitAccess",
    );
    collect!(names, vulkan_12,
        buffer_device_address => "bufferDeviceAddress",
        descriptor_binding_partially_bound => "descriptorBindingPartiallyBound",
        descriptor_binding_sampled_image_update_after_bind => "descriptorBindingSampledImageUpdateAfterBind",
        descriptor_binding_update_unused_while_pending => "descriptorBindingUpdateUnusedWhilePending",
        descriptor_indexing => "descriptorIndexing",
        host_query_reset => "hostQueryReset",
        runtime_descriptor_array => "runtimeDescriptorArray",
        sampler_mirror_clamp_to_edge => "samplerMirrorClampToEdge",
        scalar_block_layout => "scalarBlockLayout",
        shader_int8 => "shaderInt8",
        shader_output_layer => "shaderOutputLayer",
        shader_output_viewport_index => "shaderOutputViewportIndex",
        storage_buffer8_bit_access => "storageBuffer8BitAccess",
        timeline_semaphore => "timelineSemaphore",
        uniform_buffer_standard_layout => "uniformBufferStandardLayout",
        vulkan_memory_model => "vulkanMemoryModel",
    );
    collect!(names, vulkan_13,
        compute_full_subgroups => "computeFullSubgroups",
        dynamic_rendering => "dynamicRendering",
        inline_uniform_block => "inlineUniformBlock",
        maintenance4 => "maintenance4",
        shader_demote_to_helper_invocation => "shaderDemoteToHelperInvocation",
        shader_zero_initialize_workgroup_memory => "shaderZeroInitializeWorkgroupMemory",
        subgroup_size_control => "subgroupSizeControl",
        synchronization2 => "synchronization2",
    );
    collect!(names, clip, depth_clip_enable => "depthClipEnable",);
    collect!(names, robust,
        null_descriptor => "nullDescriptor",
        robust_buffer_access2 => "robustBufferAccess2",
        robust_image_access2 => "robustImageAccess2",
    );
    collect!(names, fifth, maintenance5 => "maintenance5",);
    collect!(names, sixth, maintenance6 => "maintenance6",);
    collect!(names, divisor,
        vertex_attribute_instance_rate_divisor => "vertexAttributeInstanceRateDivisor",
        vertex_attribute_instance_rate_zero_divisor => "vertexAttributeInstanceRateZeroDivisor",
    );
    collect!(names, interlock,
        fragment_shader_pixel_interlock => "fragmentShaderPixelInterlock",
        fragment_shader_sample_interlock => "fragmentShaderSampleInterlock",
    );
    collect!(names, rays,
        ray_tracing_pipeline => "rayTracingPipeline",
        ray_traversal_primitive_culling => "rayTraversalPrimitiveCulling",
    );
    collect!(names, structure, acceleration_structure => "accelerationStructure",);
    collect!(names, query, ray_query => "rayQuery",);
    collect!(names, shading,
        attachment_fragment_shading_rate => "attachmentFragmentShadingRate",
        pipeline_fragment_shading_rate => "pipelineFragmentShadingRate",
        primitive_fragment_shading_rate => "primitiveFragmentShadingRate",
    );
    collect!(names, mesh,
        mesh_shader => "meshShader",
        task_shader => "taskShader",
    );
    collect!(names, atomics, shader_image_int64_atomics => "shaderImageInt64Atomics",);
}

/// # Safety
/// `device` must be one of `instance`, for Vulkan 1.3.
unsafe fn limits(
    instance: &ash::Instance,
    device: vk::PhysicalDevice,
    properties: &vk::PhysicalDeviceProperties,
    found: &mut Abilities,
) {
    let mut vulkan_11 = vk::PhysicalDeviceVulkan11Properties::default();
    let mut vulkan_12 = vk::PhysicalDeviceVulkan12Properties::default();
    let mut vulkan_13 = vk::PhysicalDeviceVulkan13Properties::default();
    let mut feedback = vk::PhysicalDeviceTransformFeedbackPropertiesEXT::default();
    let mut raster = vk::PhysicalDeviceConservativeRasterizationPropertiesEXT::default();
    let mut shading = vk::PhysicalDeviceFragmentShadingRatePropertiesKHR::default();
    let mut all = vk::PhysicalDeviceProperties2::default()
        .push_next(&mut vulkan_11)
        .push_next(&mut vulkan_12)
        .push_next(&mut vulkan_13)
        .push_next(&mut feedback)
        .push_next(&mut raster)
        .push_next(&mut shading);
    // SAFETY: according to the caller.
    unsafe { instance.get_physical_device_properties2(device, &mut all) };

    let (sparse, limits) = (&properties.sparse_properties, &properties.limits);
    let names = &mut found.names;
    collect!(names, sparse,
        residency_non_resident_strict => "residencyNonResidentStrict",
        residency_standard2_d_block_shape => "residencyStandard2DBlockShape",
        residency_standard3_d_block_shape => "residencyStandard3DBlockShape",
    );
    collect!(names, vulkan_12, filter_minmax_single_component_formats => "filterMinmaxSingleComponentFormats",);
    collect!(names, feedback, transform_feedback_queries => "transformFeedbackQueries",);
    collect!(names, raster,
        degenerate_triangles_rasterized => "degenerateTrianglesRasterized",
        fully_covered_fragment_shader_input_variable => "fullyCoveredFragmentShaderInputVariable",
    );
    collect!(names, shading,
        fragment_shading_rate_non_trivial_combiner_ops => "fragmentShadingRateNonTrivialCombinerOps",
    );

    let is_one = |is_single: vk::Bool32, bytes: u64| is_single == vk::TRUE || bytes == 1;
    let operations = vk::SubgroupFeatureFlags::BASIC
        | vk::SubgroupFeatureFlags::VOTE
        | vk::SubgroupFeatureFlags::ARITHMETIC
        | vk::SubgroupFeatureFlags::BALLOT
        | vk::SubgroupFeatureFlags::SHUFFLE
        | vk::SubgroupFeatureFlags::QUAD;
    let stages = vk::ShaderStageFlags::COMPUTE | vk::ShaderStageFlags::FRAGMENT;
    let facts = [
        (
            "!residencyAlignedMipSize",
            sparse.residency_aligned_mip_size == vk::FALSE,
        ),
        (
            direct3d::MANY_WRITES,
            limits.max_per_stage_descriptor_storage_buffers >= 64
                && limits.max_per_stage_descriptor_storage_images >= 64,
        ),
        (
            direct3d::ONE_TEXEL,
            is_one(
                vulkan_13.storage_texel_buffer_offset_single_texel_alignment,
                vulkan_13.storage_texel_buffer_offset_alignment_bytes,
            ) && is_one(
                vulkan_13.uniform_texel_buffer_offset_single_texel_alignment,
                vulkan_13.uniform_texel_buffer_offset_alignment_bytes,
            ),
        ),
        (
            direct3d::WAVES,
            vulkan_11.subgroup_size >= 4
                && vulkan_11.subgroup_supported_operations.contains(operations)
                && vulkan_11.subgroup_supported_stages.contains(stages),
        ),
        (
            direct3d::DENORMALS,
            vulkan_12.denorm_behavior_independence != vk::ShaderFloatControlsIndependence::NONE
                && (vulkan_12.driver_id == vk::DriverId::NVIDIA_PROPRIETARY
                    || (vulkan_12.shader_denorm_flush_to_zero_float32 == vk::TRUE
                        && vulkan_12.shader_denorm_preserve_float32 == vk::TRUE)),
        ),
    ];
    let present = facts.into_iter().filter(|&(_, is_true)| is_true);
    names.extend(present.map(|(name, _)| name.to_owned()));
}

/// # Safety
/// `device` must be one of `instance`, for Vulkan 1.3.
unsafe fn reads_all_formats(instance: &ash::Instance, device: vk::PhysicalDevice) -> bool {
    let formats = [
        vk::Format::R32_SFLOAT,
        vk::Format::R32_UINT,
        vk::Format::R32_SINT,
        vk::Format::R32G32B32A32_SFLOAT,
        vk::Format::R32G32B32A32_UINT,
        vk::Format::R32G32B32A32_SINT,
        vk::Format::R16G16B16A16_SFLOAT,
        vk::Format::R16G16B16A16_UINT,
        vk::Format::R16G16B16A16_SINT,
        vk::Format::R8G8B8A8_UNORM,
        vk::Format::R8G8B8A8_UINT,
        vk::Format::R8G8B8A8_SINT,
        vk::Format::R16_SFLOAT,
        vk::Format::R16_UINT,
        vk::Format::R16_SINT,
        vk::Format::R8_UNORM,
        vk::Format::R8_UINT,
        vk::Format::R8_SINT,
    ];
    formats.into_iter().all(|format| {
        let mut third = vk::FormatProperties3::default();
        let mut all = vk::FormatProperties2::default().push_next(&mut third);
        // SAFETY: according to the caller.
        unsafe { instance.get_physical_device_format_properties2(device, format, &mut all) };
        (third.optimal_tiling_features | third.linear_tiling_features)
            .contains(vk::FormatFeatureFlags2::STORAGE_READ_WITHOUT_FORMAT)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the driver of this computer, if it has one.
    #[test]
    fn a_real_driver_is_described() {
        let Some(graphics) = read() else { return };
        eprintln!("{}", serde_json::to_string_pretty(&graphics).unwrap());
        assert!(!graphics.gpu.is_empty() && graphics.vulkan.starts_with("1."));
        assert_eq!(graphics.direct3d.len(), 4);
        for support in &graphics.direct3d {
            assert_eq!(support.works, !support.level.is_empty());
        }
    }

    #[test]
    fn versions_are_readable() {
        // Of the driver of a Redmagic 11 Pro, without its highest bits.
        assert_eq!(version_of(0x8034_a02c & 0x1fff_ffff), "0.842.44");
        assert_eq!(version_of(vk::make_api_version(0, 1, 4, 295)), "1.4.295");
    }
}

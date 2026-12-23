// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Which versions of DirectX a driver of Vulkan is enough for.
//!
//! The conditions are those of the libraries DirectEC installs, read in DXVK 3.2.1
//! (`dxvk_device_info.cpp`, `d3d11_features.cpp`) and VKD3D-Proton 3.2 (`device.c`):
//! they decide, not the name of the chip.

use serde::Serialize;
use std::collections::BTreeSet;

/// What a driver has: features and extensions by the names of Vulkan, and the few facts
/// below that Vulkan has no name for.
#[derive(Debug, Default)]
pub struct Abilities {
    /// Major and minor version.
    pub vulkan: (u32, u32),
    pub names: BTreeSet<String>,
}

/// Every format Direct3D wants to read from a shader without its name.
pub const TYPED_LOADS: &str = "storageImageReadWithoutFormat, tous formats";
/// 64 images and 64 buffers to write to in a stage.
pub const MANY_WRITES: &str = "maxPerStageDescriptorStorage ≥ 64";
/// What shaders of Direct3D 12 do between neighbours.
pub const WAVES: &str = "subgroups";
/// Very small numbers kept or not, as the shader wants.
pub const DENORMALS: &str = "denormBehavior";
/// A queue that moves the memory of images.
pub const SPARSE_QUEUE: &str = "queue sparseBinding";
/// Texel buffers that start anywhere.
pub const ONE_TEXEL: &str = "texelBufferOffsetSingleTexelAlignment";
/// The timestamps of the queue that copies.
pub const COPY_TIMES: &str = "timestamps de la queue de copie";
/// Extensions that matter by themselves.
pub const EXTENSIONS: [&str; 3] = [
    "VK_KHR_push_descriptor",
    "VK_KHR_load_store_op_none",
    "VK_EXT_conservative_rasterization",
];

/// Without one of them, DXVK does not start.
const DXVK: [&str; 53] = [
    "depthBiasClamp",
    "depthClamp",
    "dualSrcBlend",
    "fillModeNonSolid",
    "fragmentStoresAndAtomics",
    "fullDrawIndexUint32",
    "geometryShader",
    "imageCubeArray",
    "independentBlend",
    "multiDrawIndirect",
    "multiViewport",
    "occlusionQueryPrecise",
    "robustBufferAccess",
    "sampleRateShading",
    "samplerAnisotropy",
    "shaderClipDistance",
    "shaderCullDistance",
    "shaderImageGatherExtended",
    "shaderInt16",
    "shaderInt64",
    "shaderSampledImageArrayDynamicIndexing",
    "textureCompressionBC",
    "shaderDrawParameters",
    "storageBuffer16BitAccess",
    "bufferDeviceAddress",
    "descriptorIndexing",
    "storageBuffer8BitAccess",
    "descriptorBindingSampledImageUpdateAfterBind",
    "descriptorBindingUpdateUnusedWhilePending",
    "descriptorBindingPartiallyBound",
    "hostQueryReset",
    "runtimeDescriptorArray",
    "samplerMirrorClampToEdge",
    "scalarBlockLayout",
    "shaderInt8",
    "timelineSemaphore",
    "uniformBufferStandardLayout",
    "vulkanMemoryModel",
    "inlineUniformBlock",
    "computeFullSubgroups",
    "dynamicRendering",
    "maintenance4",
    "shaderDemoteToHelperInvocation",
    "shaderZeroInitializeWorkgroupMemory",
    "subgroupSizeControl",
    "synchronization2",
    "depthClipEnable",
    "robustBufferAccess2",
    "nullDescriptor",
    "VK_KHR_load_store_op_none",
    "maintenance5",
    "maintenance6",
    "vulkan 1.3",
];

const D3D11_0: [&str; 4] = [
    "drawIndirectFirstInstance",
    "fragmentStoresAndAtomics",
    "multiDrawIndirect",
    "tessellationShader",
];
const D3D11_1: [&str; 2] = ["logicOp", "vertexPipelineStoresAndAtomics"];
/// The second tier of tiled resources, and typed loads.
const D3D12_0: [&str; 12] = [
    "sparseBinding",
    "sparseResidencyBuffer",
    "sparseResidencyImage2D",
    "sparseResidencyAliased",
    "residencyStandard2DBlockShape",
    "shaderResourceResidency",
    "shaderResourceMinLod",
    "filterMinmaxSingleComponentFormats",
    "residencyNonResidentStrict",
    "!residencyAlignedMipSize",
    SPARSE_QUEUE,
    TYPED_LOADS,
];
const D3D12_1: [&str; 3] = [
    "fragmentShaderPixelInterlock",
    "fragmentShaderSampleInterlock",
    "VK_EXT_conservative_rasterization",
];
const D3D12_2: [&str; 22] = [
    WAVES,
    DENORMALS,
    "shaderOutputViewportIndex",
    "shaderOutputLayer",
    "shaderInt64",
    "depthBounds",
    COPY_TIMES,
    "degenerateTrianglesRasterized",
    "fullyCoveredFragmentShaderInputVariable",
    "sparseResidencyImage3D",
    "residencyStandard3DBlockShape",
    "rayTracingPipeline",
    "accelerationStructure",
    "rayQuery",
    "rayTraversalPrimitiveCulling",
    "pipelineFragmentShadingRate",
    "attachmentFragmentShadingRate",
    "primitiveFragmentShadingRate",
    "fragmentShadingRateNonTrivialCombinerOps",
    "meshShader",
    "taskShader",
    "shaderImageInt64Atomics",
];

/// Without one of them, VKD3D-Proton does not start. It does not look at the last one, but
/// Direct3D 12 promises it, and games rely on it.
const VKD3D: [&str; 14] = [
    "vulkan 1.3",
    "samplerMirrorClampToEdge",
    "robustBufferAccess2",
    "robustImageAccess2",
    "nullDescriptor",
    "shaderDrawParameters",
    "VK_KHR_push_descriptor",
    "maintenance5",
    "maintenance6",
    "vertexAttributeInstanceRateDivisor",
    "vertexAttributeInstanceRateZeroDivisor",
    "transformFeedbackQueries",
    ONE_TEXEL,
    "textureCompressionBC",
];

/// A version of DirectX, on this phone.
#[derive(Debug, PartialEq, Serialize)]
pub struct Support {
    /// As players name it.
    pub version: &'static str,
    /// Whether its games can start.
    pub works: bool,
    /// Highest feature level a game is given, empty if nothing works.
    pub level: &'static str,
    /// What the driver lacks: to start, or to reach the level of that version.
    pub missing: Vec<&'static str>,
}

impl Abilities {
    fn has(&self, name: &str) -> bool {
        match name {
            "vulkan 1.3" => self.vulkan >= (1, 3),
            // Our Vulkan loader decodes these textures if it is given addresses.
            "textureCompressionBC" => {
                self.names.contains(name) || self.names.contains("bufferDeviceAddress")
            }
            name => self.names.contains(name),
        }
    }

    /// Each name once, in the order of the lists.
    fn missing(&self, lists: &[&[&'static str]]) -> Vec<&'static str> {
        let mut missing = Vec::new();
        for &name in lists.iter().copied().flatten() {
            if !self.has(name) && !missing.contains(&name) {
                missing.push(name);
            }
        }
        missing
    }

    /// Climbs the levels until something is missing.
    fn climb(&self, first: &'static str, levels: &[Step]) -> &'static str {
        (levels.iter())
            .take_while(|(_, wanted)| wanted.iter().all(|name| self.has(name)))
            .last()
            .map_or(first, |&(level, _)| level)
    }

    pub fn support(&self) -> [Support; 4] {
        let (dxvk, vkd3d) = (self.missing(&[&DXVK]), self.missing(&[&VKD3D]));
        let starts = |missing: &Vec<_>| missing.is_empty();
        let in_11 = self.climb("10_1", &D3D11_LEVELS);
        let in_12 = self.climb("11_0", &D3D12_LEVELS);
        let level = |works: bool, level| if works { level } else { "" };

        let for_11 = self.missing(&[&DXVK, &D3D11_0]);
        let for_12 = [&VKD3D[..], &D3D11_1, &[MANY_WRITES], &D3D12_0];
        let for_12_2 = [&for_12[..], &[&D3D12_1, &D3D12_2]].concat();
        let is_ultimate = starts(&vkd3d) && in_12 == "12_2";
        [
            Support {
                version: "10",
                works: starts(&dxvk),
                level: level(starts(&dxvk), "10_1"),
                missing: dxvk,
            },
            Support {
                version: "11",
                works: starts(&for_11),
                level: level(starts(&for_11), in_11),
                missing: for_11,
            },
            Support {
                version: "12",
                works: starts(&vkd3d),
                level: level(starts(&vkd3d), in_12),
                missing: self.missing(&for_12),
            },
            Support {
                version: "12.2",
                works: is_ultimate,
                level: level(is_ultimate, "12_2"),
                missing: self.missing(&for_12_2),
            },
        ]
    }
}

/// A feature level, and what it wants besides those before it.
type Step = (&'static str, &'static [&'static str]);

/// DXVK goes up to 12_1, which hardly any game of Direct3D 11 asks for.
const D3D11_LEVELS: [Step; 4] = [
    ("11_0", &D3D11_0),
    ("11_1", &D3D11_1),
    ("12_0", &D3D12_0),
    ("12_1", &D3D12_1),
];
const D3D12_LEVELS: [Step; 5] = [
    ("11_1", &D3D11_1),
    // The rest of 11_1, which has two parts.
    ("11_1", &[MANY_WRITES]),
    ("12_0", &D3D12_0),
    ("12_1", &D3D12_1),
    ("12_2", &D3D12_2),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The driver of Qualcomm for the Adreno 840 of a Redmagic 11 Pro, from the report of
    /// its owner. What the report does not tell is taken as present.
    fn adreno_840() -> Abilities {
        let lacks = [
            "shaderResourceResidency",
            "shaderResourceMinLod",
            "sparseResidencyImage3D",
            "sparseResidencyAliased",
            "fragmentShaderPixelInterlock",
            "fragmentShaderSampleInterlock",
        ];
        let all = [&DXVK[..], &VKD3D, &D3D11_0, &D3D11_1, &[MANY_WRITES]];
        let more = [&D3D12_0[..], &D3D12_1, &D3D12_2];
        let names = (all.iter().chain(&more).copied().flatten())
            .filter(|name| !lacks.contains(name))
            .map(|&name| name.to_owned());
        Abilities {
            vulkan: (1, 4),
            names: names.collect(),
        }
    }

    fn levels(abilities: &Abilities) -> Vec<(&'static str, bool, &'static str)> {
        (abilities.support().iter())
            .map(|support| (support.version, support.works, support.level))
            .collect()
    }

    #[test]
    fn an_adreno_840_runs_direct3d_12_at_level_11_1() {
        let abilities = adreno_840();
        let expected = [
            ("10", true, "10_1"),
            ("11", true, "11_1"),
            ("12", true, "11_1"),
            ("12.2", false, ""),
        ];
        assert_eq!(levels(&abilities), expected);
        let [_, _, twelve, ultimate] = abilities.support();
        let sparse = [
            "sparseResidencyAliased",
            "shaderResourceResidency",
            "shaderResourceMinLod",
        ];
        assert_eq!(twelve.missing, sparse);
        assert!(ultimate.missing.contains(&"fragmentShaderPixelInterlock"));
        assert!(!ultimate.missing.contains(&"rayQuery"));
    }

    #[test]
    fn a_driver_with_everything_reaches_the_last_level() {
        let mut abilities = adreno_840();
        for name in D3D12_0.iter().chain(&D3D12_1).chain(&D3D12_2) {
            abilities.names.insert((*name).to_owned());
        }
        let expected = [
            ("10", true, "10_1"),
            ("11", true, "12_1"),
            ("12", true, "12_2"),
            ("12.2", true, "12_2"),
        ];
        assert_eq!(levels(&abilities), expected);
        assert!(abilities.support().iter().all(|s| s.missing.is_empty()));
    }

    #[test]
    fn textures_are_decoded_for_a_driver_that_cannot() {
        // As with the driver of Mali.
        let mut abilities = adreno_840();
        abilities.names.remove("textureCompressionBC");
        assert_eq!(levels(&abilities), levels(&adreno_840()));
    }

    #[test]
    fn a_missing_part_is_named() {
        let mut abilities = adreno_840();
        abilities.names.remove("bufferDeviceAddress");
        abilities.names.remove("textureCompressionBC");
        for support in &abilities.support()[..3] {
            assert!(!support.works);
            assert_eq!(support.level, "");
            assert_eq!(support.missing[0], "textureCompressionBC");
        }
        let mut abilities = adreno_840();
        abilities.names.remove("tessellationShader");
        let [ten, eleven, ..] = abilities.support();
        assert!(ten.works && !eleven.works);
        assert_eq!(eleven.missing, ["tessellationShader"]);
        assert!(Abilities::default().support().iter().all(|s| !s.works));
    }
}

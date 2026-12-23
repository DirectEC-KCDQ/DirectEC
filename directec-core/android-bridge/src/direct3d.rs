// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Default)]
pub struct Abilities {
    pub vulkan: (u32, u32),
    pub names: BTreeSet<String>,
}

pub const TYPED_LOADS: &str = "storageImageReadWithoutFormat, tous formats";
pub const MANY_WRITES: &str = "maxPerStageDescriptorStorage ≥ 64";
pub const WAVES: &str = "subgroups";
pub const DENORMALS: &str = "denormBehavior";
pub const SPARSE_QUEUE: &str = "queue sparseBinding";
pub const ONE_TEXEL: &str = "texelBufferOffsetSingleTexelAlignment";
pub const COPY_TIMES: &str = "timestamps de la queue de copie";
pub const EXTENSIONS: [&str; 3] = [
    "VK_KHR_push_descriptor",
    "VK_KHR_load_store_op_none",
    "VK_EXT_conservative_rasterization",
];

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

#[derive(Debug, PartialEq, Serialize)]
pub struct Support {
    pub version: &'static str,
    pub works: bool,
    pub level: &'static str,
    pub missing: Vec<&'static str>,
}

impl Abilities {
    fn has(&self, name: &str) -> bool {
        match name {
            "vulkan 1.3" => self.vulkan >= (1, 3),
            "textureCompressionBC" => {
                self.names.contains(name) || self.names.contains("bufferDeviceAddress")
            }
            name => self.names.contains(name),
        }
    }

    fn missing(&self, lists: &[&[&'static str]]) -> Vec<&'static str> {
        let mut missing = Vec::new();
        for &name in lists.iter().copied().flatten() {
            if !self.has(name) && !missing.contains(&name) {
                missing.push(name);
            }
        }
        missing
    }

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

type Step = (&'static str, &'static [&'static str]);

const D3D11_LEVELS: [Step; 4] = [
    ("11_0", &D3D11_0),
    ("11_1", &D3D11_1),
    ("12_0", &D3D12_0),
    ("12_1", &D3D12_1),
];
const D3D12_LEVELS: [Step; 5] = [
    ("11_1", &D3D11_1),
    ("11_1", &[MANY_WRITES]),
    ("12_0", &D3D12_0),
    ("12_1", &D3D12_1),
    ("12_2", &D3D12_2),
];

#[cfg(test)]
mod tests {
    use super::*;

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

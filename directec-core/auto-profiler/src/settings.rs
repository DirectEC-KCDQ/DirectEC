// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VRAM_CHOICES_MB: [u32; 5] = [2048, 4096, 6144, 8192, 12288];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Translator {
    Auto,
    Fex,
    Box64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TranslationPreset {
    Extreme,
    Performance,
    Stable,
    Compatible,
    Custom,
}

impl TranslationPreset {
    pub const NAMED: [Self; 4] = [
        Self::Extreme,
        Self::Performance,
        Self::Stable,
        Self::Compatible,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PowerMode {
    Battery,
    Balanced,
    Performance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tristate {
    Auto,
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BcnMode {
    Auto,
    Full,
    Partial,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResourceType {
    Auto,
    Dmabuf,
    Ahb,
    Opaque,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AudioBackend {
    Auto,
    AlsaBridge,
    DirectAudio,
    OpenSl,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FrameGen {
    Off,
    Adaptive,
    X2,
    X3,
    X4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Upscaler {
    Off,
    Spatial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dlss {
    Off,
    Fsr31,
    Fsr4,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub power_mode: PowerMode,
    pub fps_cap: u32,
    pub width: u32,
    pub height: u32,

    pub translator32: Translator,
    pub translator64: Translator,
    pub translation_preset: TranslationPreset,
    pub translation_base: TranslationPreset,
    pub translation_env: BTreeMap<String, String>,
    pub force_ssbs: Tristate,
    pub exclusive_screen: bool,

    pub wine: String,
    pub dxvk: String,
    pub vkd3d: String,
    pub d7vk: String,
    pub fex: String,
    pub wowbox64: String,
    pub box64ec: String,
    pub gpu_driver: String,
    pub use_wined3d: bool,

    pub ubwc: Tristate,
    pub async_cache: bool,
    pub shader_delivery: bool,
    pub shader_cache_mb: u32,
    pub gpu_turbo: bool,
    pub vram_limit_mb: u32,
    pub bcn_mode: BcnMode,
    pub resource_type: ResourceType,
    pub hdr: bool,

    pub frame_gen: FrameGen,
    pub upscaler: Upscaler,
    pub dlss: Dlss,
    pub render_scale: u32,
    pub sharpness: u32,

    pub audio: AudioBackend,
    pub audio_buffer_ms: u32,
    pub media_codecs: bool,

    pub pagefile_mb: u32,
    pub pagefile_folder: String,
    pub direct_debug: bool,

    pub modules: BTreeMap<String, bool>,
    pub dll_overrides: BTreeMap<String, String>,
    pub arguments: String,
    pub engine_arguments: String,
    pub exact_x87: bool,
    pub env: BTreeMap<String, String>,
    pub language: String,

    pub steam_safe_mode: bool,
    pub steam_cloud: bool,
    pub steam_offline: bool,
}

impl Settings {
    pub fn play_safe(&mut self) {
        let usual = Self::default();
        self.translation_preset = TranslationPreset::Compatible;
        self.translation_env.clear();
        self.gpu_turbo = false;
        self.frame_gen = usual.frame_gen;
        self.upscaler = usual.upscaler;
        self.dlss = usual.dlss;
        for component in [
            &mut self.wine,
            &mut self.dxvk,
            &mut self.vkd3d,
            &mut self.d7vk,
            &mut self.fex,
            &mut self.wowbox64,
            &mut self.box64ec,
            &mut self.gpu_driver,
        ] {
            component.clear();
        }
    }

    pub fn translation_start(&self) -> TranslationPreset {
        match (self.translation_preset, self.translation_base) {
            (TranslationPreset::Custom, TranslationPreset::Custom) => TranslationPreset::Stable,
            (TranslationPreset::Custom, base) => base,
            (preset, _) => preset,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            power_mode: PowerMode::Balanced,
            fps_cap: 0,
            width: 0,
            height: 0,
            translator32: Translator::Auto,
            translator64: Translator::Auto,
            translation_preset: TranslationPreset::Stable,
            translation_base: TranslationPreset::Stable,
            translation_env: BTreeMap::new(),
            force_ssbs: Tristate::Auto,
            exclusive_screen: true,
            wine: String::new(),
            dxvk: String::new(),
            vkd3d: String::new(),
            d7vk: String::new(),
            fex: String::new(),
            wowbox64: String::new(),
            box64ec: String::new(),
            gpu_driver: String::new(),
            use_wined3d: false,
            ubwc: Tristate::Auto,
            async_cache: true,
            shader_delivery: true,
            shader_cache_mb: 512,
            gpu_turbo: false,
            vram_limit_mb: 0,
            bcn_mode: BcnMode::Auto,
            resource_type: ResourceType::Auto,
            hdr: false,
            frame_gen: FrameGen::Off,
            upscaler: Upscaler::Off,
            dlss: Dlss::Off,
            render_scale: 100,
            sharpness: 30,
            audio: AudioBackend::Auto,
            audio_buffer_ms: 0,
            media_codecs: true,
            pagefile_mb: 0,
            pagefile_folder: String::new(),
            direct_debug: false,
            modules: BTreeMap::new(),
            dll_overrides: BTreeMap::new(),
            arguments: String::new(),
            engine_arguments: String::new(),
            exact_x87: false,
            env: BTreeMap::new(),
            language: String::new(),
            steam_safe_mode: false,
            steam_cloud: true,
            steam_offline: false,
        }
    }
}

impl Settings {
    pub fn sanitised(mut self) -> Self {
        self.render_scale = self.render_scale.clamp(33, 200);
        self.sharpness = self.sharpness.min(100);
        self.audio_buffer_ms = self.audio_buffer_ms.min(500);
        self.fps_cap = self.fps_cap.min(480);
        self.width = self.width.min(7680);
        self.height = self.height.min(7680);
        self.pagefile_mb = self.pagefile_mb.min(65_536);
        self.shader_cache_mb = self.shader_cache_mb.clamp(512, 2048);
        self
    }
}

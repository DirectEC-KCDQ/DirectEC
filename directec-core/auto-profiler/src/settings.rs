// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Every option a game can be launched with.
//!
//! `Settings` serialises to a flat JSON object. Rules and player overrides are
//! partial objects with the same keys, which keeps profiles readable and lets
//! an exported profile be shared as is.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Memory ceilings offered for "VRAM overdrive".
pub const VRAM_CHOICES_MB: [u32; 4] = [2048, 4096, 8192, 12288];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Translator {
    Auto,
    Fex,
    /// Box64 family: WowBox64 for 32-bit programs, Box64EC for 64-bit ones.
    Box64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TranslationPreset {
    /// Drops x86 memory ordering. Fastest, may crash multithreaded games.
    Extreme,
    Performance,
    Stable,
    /// Strict emulation, for programs that check themselves.
    Compatible,
    /// Uses `translation_env` only.
    Custom,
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
    /// Decode only the formats that the driver lacks.
    Auto,
    /// All of them, for a driver that shows them wrong.
    Full,
    /// BC6H and BC7 only.
    Partial,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResourceType {
    Auto,
    Dmabuf,
    /// `AHardwareBuffer`: the zero-copy path to SurfaceFlinger.
    Ahb,
    Opaque,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AudioBackend {
    Auto,
    /// `winealsa` on top of the DirectEC AAudio bridge.
    AlsaBridge,
    /// `winedirectaudio.drv` shipped with Proton: Wine talks to AAudio itself.
    DirectAudio,
    /// The DirectEC bridge on OpenSL ES, for devices with a broken AAudio.
    OpenSl,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FrameGen {
    Off,
    X2,
    X3,
    X4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Upscaler {
    Off,
    /// Edge-adaptive spatial upscaling followed by contrast-adaptive sharpening.
    Spatial,
}

/// What answers a game that asks for the DLSS of NVIDIA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dlss {
    Off,
    /// FSR 3.1 of AMD.
    Fsr31,
    /// The light model of FSR 4, sharper and much heavier.
    Fsr4,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub power_mode: PowerMode,
    /// Frame rate ceiling, 0 for none.
    pub fps_cap: u32,
    /// Rendering resolution. 0 means "match the panel".
    pub width: u32,
    pub height: u32,

    pub translator32: Translator,
    pub translator64: Translator,
    pub translation_preset: TranslationPreset,
    pub translation_env: BTreeMap<String, String>,
    pub force_ssbs: Tristate,

    /// Component identifiers; an empty string selects the pinned default.
    pub wine: String,
    pub dxvk: String,
    pub vkd3d: String,
    pub d7vk: String,
    pub fex: String,
    pub wowbox64: String,
    pub box64ec: String,
    /// `system` selects the driver of the phone.
    pub gpu_driver: String,
    /// Keep Wine's own Direct3D instead of DXVK.
    pub use_wined3d: bool,

    pub ubwc: Tristate,
    pub async_cache: bool,
    /// Direct Shader Delivery: keep how the game makes its shaders, and compile them again
    /// before it starts whenever the driver changed.
    pub shader_delivery: bool,
    pub gpu_turbo: bool,
    /// Reported video memory in MiB, 0 for half of the memory of the phone.
    pub vram_limit_mb: u32,
    pub bcn_mode: BcnMode,
    /// Without effect: images are always shared as an `AHardwareBuffer`, the only way Android
    /// shows them without a copy. Kept for the profiles that name it.
    pub resource_type: ResourceType,
    /// HDR10, for the games that offer it. Counts from the next start of the game.
    pub hdr: bool,

    pub frame_gen: FrameGen,
    pub upscaler: Upscaler,
    pub dlss: Dlss,
    /// Percentage of the output resolution rendered by the game.
    pub render_scale: u32,
    /// Sharpening strength, 0 to 100.
    pub sharpness: u32,

    pub audio: AudioBackend,
    /// Output buffer in milliseconds, 0 lets the bridge adapt.
    pub audio_buffer_ms: u32,
    /// Media Foundation and DirectShow decoders. Without them, most games skip their videos.
    pub media_codecs: bool,

    /// Largest size of the page file of each program in MiB, 0 to disable.
    pub pagefile_mb: u32,
    /// Where it goes on a card or on a disk, empty for the storage of the phone.
    pub pagefile_folder: String,
    pub direct_debug: bool,

    /// Libraries of Microsoft used instead of those of Wine, by the names of
    /// `windows-modules.json`. `false` refuses one that DirectEC would choose.
    pub modules: BTreeMap<String, bool>,
    /// `WINEDLLOVERRIDES` entries, for example `"d3d9": "n,b"`.
    pub dll_overrides: BTreeMap<String, String>,
    pub arguments: String,
    pub env: BTreeMap<String, String>,
    /// Name of a language of Windows, as `fr-FR`. Empty for that of the phone.
    pub language: String,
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
            translation_env: BTreeMap::new(),
            force_ssbs: Tristate::Auto,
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
            env: BTreeMap::new(),
            language: String::new(),
        }
    }
}

impl Settings {
    /// Clamps values that come from shared profiles or old versions.
    pub fn sanitised(mut self) -> Self {
        self.render_scale = self.render_scale.clamp(33, 200);
        self.sharpness = self.sharpness.min(100);
        self.audio_buffer_ms = self.audio_buffer_ms.min(500);
        self.fps_cap = self.fps_cap.min(480);
        self.width = self.width.min(7680);
        self.height = self.height.min(7680);
        self.pagefile_mb = self.pagefile_mb.min(65_536);
        self
    }
}

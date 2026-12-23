// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Keeps the recipes of the pipelines a game creates, for Direct Shader Delivery.
//!
//! They are compiled again before the next session if the driver changed, and the
//! player may share them. See docs/adr/0005.

use crate::platform;
use ash::vk::{self, Handle};
use directec_shader_engine::{Object, Pipelines, Recorder};
use std::ffi::{c_char, c_void, CStr, CString, FromBytesUntilNulError};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::LazyLock;

/// Folder of the recipes of this game, unset if they are not kept.
static FOLDER: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    std::env::var_os("DIRECTEC_SHADERS")
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
});

pub fn is_wanted() -> bool {
    FOLDER.is_some()
}

/// A copy of the `VkApplicationInfo` of a program.
pub struct Program {
    name: CString,
    version: u32,
    engine: CString,
    engine_version: u32,
    api: u32,
}

/// # Safety
/// `text` must be null or a valid string.
unsafe fn copy(text: *const c_char) -> CString {
    if text.is_null() {
        return CString::default();
    }
    // SAFETY: according to the caller.
    unsafe { CStr::from_ptr(text) }.to_owned()
}

impl Program {
    /// # Safety
    /// `info` must be null or valid.
    pub unsafe fn new(info: *const vk::ApplicationInfo<'_>) -> Option<Self> {
        // SAFETY: according to the caller.
        let info = unsafe { info.as_ref() }?;
        // SAFETY: as above.
        let (name, engine) = unsafe { (copy(info.p_application_name), copy(info.p_engine_name)) };
        Some(Self {
            name,
            version: info.application_version,
            engine,
            engine_version: info.engine_version,
            api: info.api_version,
        })
    }

    fn info(&self) -> vk::ApplicationInfo<'_> {
        vk::ApplicationInfo::default()
            .application_name(&self.name)
            .application_version(self.version)
            .engine_name(&self.engine)
            .engine_version(self.engine_version)
            .api_version(self.api)
    }

    /// Names what turned the shaders of the game into those of Vulkan, as
    /// `dxvk-3.2.1`: another version makes other ones.
    fn stack(&self) -> String {
        let engine: String = self
            .engine
            .to_string_lossy()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .take(32)
            .collect::<String>()
            .to_ascii_lowercase();
        let engine = if engine.is_empty() { "vulkan" } else { &engine };
        format!(
            "{engine}-{}.{}.{}",
            vk::api_version_major(self.engine_version),
            vk::api_version_minor(self.engine_version),
            vk::api_version_patch(self.engine_version),
        )
    }
}

/// What tells the driver from the others.
pub struct Graphics<'a> {
    pub properties: &'a vk::PhysicalDeviceProperties,
    pub driver: &'a vk::PhysicalDeviceDriverProperties<'a>,
    /// Name of the process, after which compiled shaders are kept.
    pub process: &'a str,
}

impl Graphics<'_> {
    /// One `name=value` per line.
    fn describe(&self) -> String {
        fn text(name: Result<&CStr, FromBytesUntilNulError>) -> String {
            let name = name.unwrap_or_default().to_string_lossy();
            name.chars().filter(|c| !c.is_control()).collect()
        }
        let properties = self.properties;
        let uuid = properties.pipeline_cache_uuid;
        let uuid: String = uuid.iter().map(|byte| format!("{byte:02x}")).collect();
        let mut lines = String::new();
        for (name, value) in [
            ("gpu", text(properties.device_name_as_c_str())),
            ("vendor", properties.vendor_id.to_string()),
            ("device", properties.device_id.to_string()),
            ("driver_id", self.driver.driver_id.as_raw().to_string()),
            ("driver", text(self.driver.driver_name_as_c_str())),
            ("driver_info", text(self.driver.driver_info_as_c_str())),
            ("driver_version", properties.driver_version.to_string()),
            ("cache", uuid),
            ("program", self.process.trim().into()),
        ] {
            let _ = writeln!(lines, "{name}={value}");
        }
        lines
    }
}

/// Functions of the driver that are not always there, or under several names.
#[derive(Default)]
pub struct Functions {
    pub create_render_pass2: Option<vk::PFN_vkCreateRenderPass2>,
    pub create_conversion: Option<vk::PFN_vkCreateSamplerYcbcrConversion>,
    pub create_ray_tracing: Option<vk::PFN_vkCreateRayTracingPipelinesKHR>,
    pub identify_module: Option<vk::PFN_vkGetShaderModuleIdentifierEXT>,
    pub identify_code: Option<vk::PFN_vkGetShaderModuleCreateInfoIdentifierEXT>,
}

pub struct Recording {
    recorder: Recorder,
    pub functions: Functions,
}

/// Archives of `folder`: what other players shared does not have to be kept twice.
fn shared_archives(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder.join("shared")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "foz"))
        .collect()
}

impl Recording {
    /// `None` if the recipes are not wanted, or cannot be kept.
    ///
    /// # Safety
    /// `info` must be valid.
    pub unsafe fn new(
        program: Option<&Program>,
        graphics: &Graphics<'_>,
        info: &vk::DeviceCreateInfo<'_>,
        functions: Functions,
    ) -> Option<Self> {
        let folder = FOLDER.as_ref()?;
        let stack = program.map_or_else(|| "vulkan-0.0.0".into(), Program::stack);
        let folder = folder.join(stack);
        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(folder.join("device.txt"), graphics.describe()))
            .inspect_err(|error| eprintln!("directec-vulkan: recipes not kept: {error}"))
            .ok()?;
        let shared = shared_archives(&folder);
        let program = program.map(Program::info);
        let program = program.as_ref().map_or(ptr::null(), ptr::from_ref);
        // Pointers may not change threads, but the caller waits for this one.
        let arguments = (
            program as usize,
            info.p_next as usize,
            info.p_enabled_features as usize,
        );
        let recorder = std::thread::scope(|scope| {
            // The thread of the recorder inherits what is set here.
            let thread = scope.spawn(|| {
                platform::block_signals();
                platform::lower_priority();
                let (program, features, enabled) = arguments;
                // SAFETY: valid according to the caller, who waits.
                unsafe {
                    Recorder::new(
                        &folder.join("recorded"),
                        &folder.join("used"),
                        &shared,
                        program as *const c_void,
                        features as *const c_void,
                        enabled as *const c_void,
                    )
                }
            });
            thread.join().ok().flatten()
        });
        if recorder.is_none() {
            eprintln!("directec-vulkan: this program is not recorded");
        }
        Some(Self {
            recorder: recorder?,
            functions,
        })
    }

    /// # Safety
    /// `info` must point to the structure `object` was created from.
    pub unsafe fn keep<T>(&self, kind: Object, object: impl Handle, info: *const T) {
        // SAFETY: according to the caller.
        unsafe { self.recorder.record(kind, object.as_raw(), info.cast()) };
    }

    /// Shaders may be named by an identifier of the driver later on.
    ///
    /// # Safety
    /// `module` must have just been created on `device` from `info`.
    pub unsafe fn keep_module(
        &self,
        device: vk::Device,
        module: vk::ShaderModule,
        info: &vk::ShaderModuleCreateInfo<'_>,
    ) {
        let mut info = *info;
        let mut identifier = vk::ShaderModuleIdentifierEXT::default();
        let mut named = vk::PipelineShaderStageModuleIdentifierCreateInfoEXT::default();
        if let Some(identify) = self.functions.identify_module {
            // SAFETY: the module is alive.
            unsafe { identify(device, module, &mut identifier) };
            named.identifier_size = identifier.identifier_size;
            named.p_identifier = identifier.identifier.as_ptr();
            named.p_next = info.p_next;
            info.p_next = ptr::from_ref(&named).cast();
        }
        // SAFETY: according to the caller, for the original structure.
        unsafe { self.keep(Object::ShaderModule, module, &info) };
    }

    /// # Safety
    /// `infos` must point to the structures `pipelines` were created from, on `device`.
    pub unsafe fn keep_pipelines<T>(
        &self,
        kind: Pipelines,
        device: vk::Device,
        infos: *const T,
        pipelines: &[vk::Pipeline],
    ) {
        let identify = self
            .functions
            .identify_code
            .map_or(ptr::null(), |function| function as *const c_void);
        let handles: Vec<u64> = pipelines.iter().map(|pipeline| pipeline.as_raw()).collect();
        // SAFETY: according to the caller.
        unsafe {
            self.recorder.record_pipelines(
                kind,
                infos.cast(),
                &handles,
                device.as_raw() as *mut c_void,
                identify,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(engine: &CStr, version: u32) -> Program {
        Program {
            name: c"DevilMayCry4.exe".to_owned(),
            version: 1,
            engine: engine.to_owned(),
            engine_version: version,
            api: vk::API_VERSION_1_3,
        }
    }

    #[test]
    fn recipes_are_told_apart_by_what_made_them() {
        let version = vk::make_api_version(0, 3, 2, 1);
        assert_eq!(program(c"DXVK", version).stack(), "dxvk-3.2.1");
        assert_eq!(program(c"../../x y", 0).stack(), "xy-0.0.0");
        assert_eq!(program(c"", 0).stack(), "vulkan-0.0.0");
    }

    #[test]
    fn the_driver_is_described_line_by_line() {
        let mut properties = vk::PhysicalDeviceProperties {
            vendor_id: 0x5143,
            device_id: 7,
            driver_version: 12,
            pipeline_cache_uuid: [0xab; 16],
            ..Default::default()
        };
        for (to, from) in properties.device_name.iter_mut().zip(b"Adreno\n 840") {
            *to = *from as c_char;
        }
        let driver = vk::PhysicalDeviceDriverProperties {
            driver_id: vk::DriverId::QUALCOMM_PROPRIETARY,
            ..Default::default()
        };
        let text = Graphics {
            properties: &properties,
            driver: &driver,
            process: "Devil May Cry.e\n",
        }
        .describe();
        assert!(text.starts_with("gpu=Adreno 840\nvendor=20803\ndevice=7\ndriver_id=8\n"));
        let end = format!("cache={}\nprogram=Devil May Cry.e\n", "ab".repeat(16));
        assert!(text.ends_with(&end));
    }
}

# Third-Party Notices — DirectEC

The proprietary core of DirectEC (`directec-core/`, `android-app/`) excludes all
third-party code listed below. Each component remains governed by its original
license. Copies of full license texts must be placed in `licenses/`.

## 1. Permissive Components (Compatible with Proprietary Core)

| Component | Upstream URL | Commit / Version | License | Integration Boundary | License File |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Box64 / WowBox64 | *(TBD)* | *(TBD)* | MIT | Separate PE DLL (`wowbox64.dll` / `box64ec.dll`) | `licenses/MIT-Box64.txt` |
| FEX-Emu 2612 | https://github.com/FEX-Emu/FEX | `76adaa0f69d5534cd4d6978983d3a165ae39242c` | MIT | Separate PE DLL (`libarm64ecfex.dll` / `libwow64fex.dll`), built by `tools/build_fex.sh` with `patches/fex` | `licenses/MIT-FEX.txt` |
| Mesa Turnip / PanVK / RADV Xclipse | *(TBD)* | *(TBD)* | MIT *(check variants in SBOM)* | Dynamically loaded `.so` via clean-room ICD loader | `licenses/MIT-Mesa.txt` |
| DXVK 3.x | *(TBD)* | *(TBD)* | Zlib / libpng | Separate PE DLL | `licenses/Zlib-DXVK.txt` |
| D7VK | *(TBD)* | *(TBD)* | Zlib / libpng | Separate PE DLL | `licenses/Zlib-D7VK.txt` |
| SDL3 | *(TBD)* | 3.4.22 | Zlib | Dynamically loaded host `.so` | `licenses/Zlib-SDL3.txt` |
| dxil-spirv | *(TBD)* | *(TBD)* | **[À VÉRIFIER dans le LICENSE du commit exact]** | Separate library / PE DLL | `licenses/dxil-spirv.txt` |
| Oboe | *(TBD)* | *(TBD)* | **[À AUDITER avant gel — Apache 2.0 amont habituel]** | Dynamically loaded / verified in SBOM | `licenses/Oboe.txt` |
| Fossilize | https://github.com/ValveSoftware/Fossilize | `556da9ff7d7616704dda515756219ab1dab693ec` | MIT | Submodule `third_party/fossilize`, unmodified, compiled into `libdirectec_vulkan.so` and `libdirectec_replay.so` | `licenses/MIT-Fossilize.txt` |
| miniz | https://github.com/richgel999/miniz | copy held by Fossilize | MIT | Compiled with Fossilize | `licenses/MIT-miniz.txt` |
| RapidJSON | https://github.com/miloyip/rapidjson | `8f4c021fa2f1e001d2376095928fc0532adf2ae6` | MIT *(its `bin/jsonchecker` is not used)* | Headers compiled with Fossilize | `licenses/MIT-RapidJSON.txt` |
| volk | https://github.com/zeux/volk | `8a2387afabdf1336f132e0a8bf38701df9838130` | MIT | Compiled with Fossilize | `licenses/MIT-volk.txt` |
| SPIRV-Headers | https://github.com/KhronosGroup/SPIRV-Headers | `496543121ce6419f23d6fa5d7194ba66c36212d2` | MIT | Headers compiled with Fossilize | `licenses/MIT-SPIRV-Headers.txt` |
| ed25519-dalek | https://github.com/dalek-cryptography/curve25519-dalek | see `directec-core/Cargo.lock` | BSD-3-Clause | Linked into `libdirectec.so` | `licenses/BSD-ed25519-dalek.txt` |
| lzxd | https://github.com/Lonami/lzxd | see `directec-core/Cargo.lock` | MIT OR Apache-2.0 | Linked into `libdirectec.so` | `licenses/MIT-lzxd.txt` |
| Outfit (font) | https://github.com/google/fonts | `c6f965a0afa8fa6ceb9909884fc9a6c035b5a29f` | OFL 1.1 | Resource of the application, unmodified | `licenses/OFL-Outfit.txt` |
| Noto Animated Emoji (thermometer, hourglass, rocket, books, gear) | https://googlefonts.github.io/noto-emoji-animation/ | GIF files compared with fonts.gstatic.com on 2026-12-22 | CC BY 4.0, Google | Pictures of the application, made smaller and converted to WebP | `licenses/CC-BY-4.0.txt` |
| Animated processor and pointing hand | *supplied by the owner of the project* | *(TBD)* | *(TBD: to be confirmed before a public release)* | `emoji_setup.webp`, `emoji_blocked.webp` | |

## 2. Copyleft Components (Strict Dynamic Linking or Process Isolation)

Corresponding source code for any modifications/patches applied to the
components below MUST be provided to every recipient of compiled APK packages
via the public mirror repository or accompanying source archive.

| Component | Upstream URL | Commit / Version | License | Isolation Rule | Patches Export Path |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Wine / Hangover | *(TBD)* | 11+ | LGPL v2.1+ *(Wine)*; **[Hangover patches à auditer]** | Dynamic linking / separate PE & Unix libs; replaceable | `patches/copyleft-export/wine-hangover/` |
| VKD3D-Proton | *(TBD)* | 3.2 | LGPL v2.1 | Separate PE DLL; replaceable | `patches/copyleft-export/vkd3d-proton/` |
| PRoot *(optional fallback)* | *(TBD)* | *(TBD)* | **[À AUDITER — GPL v2+ amont habituel]** | Separate executable process ONLY (mere aggregation) | `patches/copyleft-export/proot/` |

## 3. High-Risk / Mixed Components (Mandatory Pre-Release Audit)

| Component | Status & Action Required |
| :--- | :--- |
| Proton 11 - ARM64 fork | Multi-license assembly. Audit exact fork commit line by line before importing any component; export all LGPL/GPL modifications to `patches/copyleft-export/proton/`. |
| Steam Client / Big Picture | **PROPRIETARY (Valve).** DO NOT commit into this repository or bundle inside the APK. Download strictly client-side from official Valve endpoints. |
| Microsoft DirectX (June 2010) and Visual C++ redistributables | **PROPRIETARY (Microsoft).** DO NOT commit into this repository, host, or bundle inside the APK. Downloaded by the phone from the servers of Microsoft, at the request of the player. |
| ACE / EAC & EOS syscall emulation patches | **[AUDIT JURIDIQUE & LICENCE OBLIGATOIRE.]** Verify exact upstream license of every patch (no GPL code linked into proprietary core) and assess publisher ToS / TPM risks before inclusion. |

## 4. Modification Notice (Zlib / LGPL / GPL Compliance)
Any modified file originating from a third-party project MUST carry an explicit
header comment recording the modification date and summary of changes.
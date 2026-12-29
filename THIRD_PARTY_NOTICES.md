# Third-Party Notices — DirectEC

See [LICENSE.scope](LICENSE.scope) for the separation between GPL-3.0-only files and the reserved DirectEC Cores and Direct Shader Delivery files. All upstream components retain their own licences. See [licence texts](licenses/).

## 1. Permissive Components

| Component | Upstream URL | Commit / Version | License | Integration Boundary | License File |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Box64 0.4.2 (WowBox64) | https://github.com/ptitSeb/box64 | `7eeb5016493dab4e143d53da50dd47bfb44a9509` | MIT | Separate PE DLL (`wowbox64.dll`) | `licenses/MIT-Box64.txt` |
| FEX-Emu 2612 | https://github.com/FEX-Emu/FEX | `76adaa0f69d5534cd4d6978983d3a165ae39242c` | MIT | Separate PE files (`libarm64ecfex.dll`, `libwow64fex.dll`, `FEXOfflineCompiler64.exe`, `FEXOfflineCompiler32.exe`), built by `tools/build_fex.sh` with `patches/fex` | `licenses/MIT-FEX.txt` |
| Mesa 26.0.0 (Turnip) | https://gitlab.freedesktop.org/mesa/mesa | `c10cba7efaa003e11c5c832bb2347e55c619ae7a` | MIT; every notice of its sources in `mesa-26.0.0-notices.txt` | Separate `.so`, loaded by the Vulkan loader of DirectEC | `licenses/MIT-Mesa.txt` |
| Mesa 26.3.3 (EGL and Zink), in EGL25 | https://gitlab.freedesktop.org/mesa/mesa | `fdf425f62482414d8de33b623f2519819b5cb6a0`, patches in `patches/mesa` | MIT | Built by `tools/build_opengl.sh`. A component of its own, loaded by Wine for the games that use OpenGL | `licenses/MIT-Mesa.txt` |
| Mesa 26.3.0 and 27.0.0 (Turnip), built by StevenMXZ | https://github.com/StevenMXZ/Adreno-Tools-Drivers | `da3f9ea9b11fc3cf1967a4893a6a78d284652d52` (V41, R4); packages in `third_party/manifests/catalog.json` | MIT | Separate `.so`, downloaded from its author, not hosted by DirectEC | `licenses/MIT-Mesa.txt` |
| Mesa 26.3.0-devel (WN-Turnip 1.19), patched and built by WinNative | https://github.com/WinNative-Emu/Drivers | `30da39187d8d3cf03c58ecd2bebb497b84501f51`; packages in `third_party/manifests/catalog.json` | MIT, patches GPL-3.0 | Separate `.so`, optional, downloaded from its author, not hosted by DirectEC | `licenses/MIT-Mesa.txt` |
| DXVK 3.2.1, 3.1.1, 2.7.1, 2.4.1 | https://github.com/doitsujin/dxvk | `83247ae03db742faee609d31619a86dcdbfe0a3e` (3.2.1); the others in `third_party/manifests/catalog.json` | Zlib | Separate PE DLL; `DXVK_3.2.1-DEC` built by `tools/build_dxvk.sh` with `patches/dxvk` | `licenses/Zlib-DXVK.txt` |
| D7VK 2.5 | https://github.com/WinterSnowfall/d7vk | `a17f6b7389ddaf5000a6a919c9040916ec7071ed` | Zlib | Separate PE DLL | `licenses/Zlib-D7VK.txt` |
| dxil-spirv | https://github.com/HansKristian-Work/dxil-spirv | `7ce4a2d2aae92fd4a078c10a59178bafa0668af0` | MIT | Part of the DLLs of VKD3D-Proton 3.2 | `licenses/MIT-dxil-spirv.txt` |
| Fossilize | https://github.com/ValveSoftware/Fossilize | `556da9ff7d7616704dda515756219ab1dab693ec` | MIT | Submodule `third_party/fossilize`, unmodified, compiled into `libdirectec_vulkan.so` and `libdirectec_replay.so` | `licenses/MIT-Fossilize.txt` |
| miniz | https://github.com/richgel999/miniz | copy held by Fossilize | MIT | Compiled with Fossilize | `licenses/MIT-miniz.txt` |
| RapidJSON | https://github.com/miloyip/rapidjson | `8f4c021fa2f1e001d2376095928fc0532adf2ae6` | MIT *(its `bin/jsonchecker` is not used)* | Headers compiled with Fossilize | `licenses/MIT-RapidJSON.txt` |
| volk | https://github.com/zeux/volk | `8a2387afabdf1336f132e0a8bf38701df9838130` | MIT | Compiled with Fossilize | `licenses/MIT-volk.txt` |
| SPIRV-Headers | https://github.com/KhronosGroup/SPIRV-Headers | `496543121ce6419f23d6fa5d7194ba66c36212d2` | MIT | Headers compiled with Fossilize | `licenses/MIT-SPIRV-Headers.txt` |
| Snapdragon Game Super Resolution 2 | https://github.com/SnapdragonGameStudios/snapdragon-gsr | `d926f074bcb9d714e179f1ce0fcb9ee2eeb5074e`, the version in two compute passes | BSD-3-Clause, Qualcomm | Written again in HLSL (`directec-core/ngx/shaders/sgsr2.hlsl`), inside `nvngx.dll` | `licenses/BSD-3-Clause-SGSR2.txt` |
| ed25519-dalek | https://github.com/dalek-cryptography/curve25519-dalek | see `directec-core/Cargo.lock` | BSD-3-Clause | Linked into `libdirectec.so` | `licenses/BSD-ed25519-dalek.txt` |
| lzxd | https://github.com/Lonami/lzxd | see `directec-core/Cargo.lock` | MIT OR Apache-2.0 | Linked into `libdirectec.so` | `licenses/MIT-lzxd.txt` |
| OpenSteamworks | https://github.com/OpenSteamClient/OpenSteamworks | `d0abbe85f4b8314607836e1c588bb48813f642a4` | MIT | Reference for the functions that `steam-agent` calls in the official client: their names, order and types. None of its files is in the application | `licenses/MIT-OpenSteamworks.txt` |
| QR Code generator (`qrcodegen`) | https://www.nayuki.io/page/qr-code-generator-library | see `directec-core/Cargo.lock` | MIT | Linked into `libdirectec.so` | `licenses/MIT-qrcodegen.txt` |
| ureq, rustls, aws-lc-rs, RustCrypto and the other crates of `directec-steam-network` | https://crates.io | see `directec-core/Cargo.lock` | MIT, Apache-2.0, ISC, BSD | Linked into `libdirectec.so` | the list of the application, which `tools/licences.py` writes from Cargo |
| FidelityFX SDK 1.1.4 of AMD (optical flow of FSR 3.1) | https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK | `c6efa6bf7f2027b3ec94f28578bb5965eabb9e55` | MIT | The search of the motion, rewritten in WGSL: `directec-core/optiframegen/shaders/search.wgsl`, inside `libdirectec_vulkan.so` | `licenses/MIT-FidelityFX.txt` |
| Outfit (font) | https://github.com/google/fonts | `c6f965a0afa8fa6ceb9909884fc9a6c035b5a29f` | OFL 1.1 | Resource of the application, unmodified | `licenses/OFL-Outfit.txt` |
| Chakra Petch (font) | https://github.com/google/fonts | `ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9` | OFL 1.1 | Resource of the application, unmodified | `licenses/OFL-ChakraPetch.txt` |
| Oxanium (font) | https://github.com/google/fonts | `ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9` | OFL 1.1 | Resource of the application, unmodified | `licenses/OFL-Oxanium.txt` |
| Montserrat (font) | https://github.com/google/fonts | `c6f965a0afa8fa6ceb9909884fc9a6c035b5a29f` | OFL 1.1 | Resource of the application, for Russian: Latin and Cyrillic letters only, kept with `fontTools.subset` | `licenses/OFL-Montserrat.txt` |
| Noto Animated Emoji (thermometer, hourglass, rocket, books, gear) | https://googlefonts.github.io/noto-emoji-animation/ | GIF files compared with fonts.gstatic.com on 2026-12-22 | CC BY 4.0, Google | Pictures of the application, made smaller and converted to WebP | `licenses/CC-BY-4.0.txt` |
| Fluent Emoji (index pointing up, new button) | https://github.com/microsoft/fluentui-emoji | `1ffb34c752ecf5d402f04cfb4b392c77f57c54bc`, `assets/Index pointing up/Default/3D` and `assets/New button/3D` | MIT, Microsoft | `emoji_blocked.webp` and `emoji_new.webp`: made smaller, and animated by DirectEC | `licenses/MIT-Fluent-Emoji.txt` |
| Android robot (head of the icon of Direct'Doctor) | https://developer.android.com/distribute/marketing-tools/brand-guidelines | drawn again in `ic_doctor.xml` after a picture supplied by the owner | CC BY 3.0, Google | Picture of the application. Portions are modifications based on work created and shared by Google and used according to terms described in the Creative Commons 3.0 Attribution License | none; the attribution is in « Licences » |
| `androidx.webkit` | https://developer.android.com/jetpack/androidx/releases/webkit | 1.18.0 | Apache-2.0 | Compiled into the application | none; the list of the application, which `tools/licences.py` writes |

Provide the exact corresponding sources and notices alongside each hosted component, including `<name>-notices.txt`.

SDL3, Oboe and PRoot are not distributed: DirectEC has its own code for
controllers (`sdl-shim`) and sound (AAudio), and needs no PRoot.

## 2. Copyleft Components (Strict Dynamic Linking or Process Isolation)

Corresponding source code for any modifications/patches applied to the
components below MUST be provided to every recipient of compiled APK packages
via the public mirror repository or accompanying source archive.

| Component | Upstream URL | Commit / Version | License | Isolation Rule | Patches Export Path |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Wine of Proton 11 | https://github.com/ValveSoftware/wine | `957ac7cfa4f533fe995b3cccdddf9646b25f16f0` | LGPL v2.1+ | Separate programs and libraries; replaceable. Built by `tools/build_wine.sh`. Holds GStreamer 1.28.10 and FFmpeg 7.1 (LGPL v2.1+) and the libraries they need, listed in `third_party/manifests/sources.json` | `patches/copyleft-export/wine/` |
| VKD3D-Proton 3.2, 3.1, 2.14.1 | https://github.com/HansKristian-Work/vkd3d-proton | `16ff748bd71a8662ac993fdf66f79370357608c4` (3.2); the others in `third_party/manifests/catalog.json` | LGPL v2.1+ (`licenses/LGPL-VKD3D-Proton.txt`) | Separate PE DLL; replaceable | none: unmodified |
| Wine Mono 10.4.1 | https://github.com/wine-mono/wine-mono | `9265ad1416e250ba394fbc2903275a30e725b29e` | MIT, LGPL v2.1, MS-PL and Zlib; SharpZipLib: GPL with an exception | Separate PE DLLs, unmodified and replaceable. Only the archive layout changes. [Licenses](https://github.com/DirectEC-KCDQ/DirectEC-API/releases/download/components/wine-mono-10.4.1-DirectEC-v1-notices.txt) | [Original sources and ZIP packaging script](https://github.com/DirectEC-KCDQ/DirectEC-API/releases/download/components/wine-mono-10.4.1-DirectEC-v1-source.tar.gz) |
| FSR 4.1.2 Lite and FSR 3.1.6 of the AMD FSR SDK 2.4.0 | https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK | tag `v2.4.0`, commit `7539ae8b6568ad29ed78a753404351daf3b5cca7`, `Kits/FidelityFX/signedbin/amd_fidelityfx_upscaler_dx12.dll` | AMD FSR SDK (`licenses/AMD-FSR-SDK.txt`): binary form only, no reverse engineering | One PE DLL signed by AMD, never modified nor looked into, hosted with its license and downloaded only if the player asks for it. Opened by `nvngx.dll` through its public API | none: no modification |
| Libraries of Termux in the application: libgcrypt, GMP, GnuTLS, libgpg-error, libiconv, libidn2, Nettle, libtasn1, libunistring | https://github.com/termux/termux-packages | versions and sources in `third_party/manifests/sources.json` | LGPL v2.1+ or v3+ (LGPL branch selected for dual-licensed packages) | Separate shared libraries in `runtime-libs.zip`. Validate replacement before release | none: built by Termux. Source code: `RuntimeLibs-1.0-DirectEC-source.tar.gz` |

## 3. High-Risk / Mixed Components (Mandatory Pre-Release Audit)

| Component | Status & Action Required |
| :--- | :--- |
| Proton 11 - ARM64 fork | Multi-license assembly. Audit exact fork commit line by line before importing any component; export all LGPL/GPL modifications to `patches/copyleft-export/proton/`. |
| Steam | Steam is a trademark of Valve. The Steam logo belongs to Valve Corporation and identifies the Steam service. [Steam branding guidelines](https://partner.steamgames.com/doc/marketing/branding). No affiliation or endorsement is implied. |
| Epic Games | Epic Games is a trademark of Epic Games. The Steam logo belongs to Valve Corporation and identifies the Steam service. [Steam branding guidelines](https://partner.steamgames.com/doc/marketing/branding). No affiliation or endorsement is implied. |
| Discord | Discord is a trademark of Discord. The Steam logo belongs to Valve Corporation and identifies the Steam service. [Steam branding guidelines](https://partner.steamgames.com/doc/marketing/branding). No affiliation or endorsement is implied. |
| Steam Client / Big Picture | **PROPRIETARY (Valve).** DO NOT commit into this repository or bundle inside the APK. Download strictly client-side from official Valve endpoints. |
| Pages, sounds and symbols of Big Picture | **PROPRIETARY (Valve).** They belong to Valve. The phone downloads them from Valve; DirectEC does not distribute them: DO NOT commit them into this repository nor bundle them inside the APK. |
| Microsoft DirectX (June 2010) and Visual C++ redistributables | **PROPRIETARY (Microsoft).** DO NOT commit into this repository, host, or bundle inside the APK. Downloaded by the phone from the servers of Microsoft, at the request of the player. |
| ACE / EAC & EOS syscall emulation patches | **[AUDIT JURIDIQUE & LICENCE OBLIGATOIRE.]** Verify exact upstream license of every patch (check compatibility with both GPL and reserved components) and assess publisher ToS / TPM risks before inclusion. |

## 4. Modification Notice (Zlib / LGPL / GPL Compliance)
Any modified file originating from a third-party project MUST carry an explicit
header comment recording the modification date and summary of changes.

See [official binary distribution](docs/DISTRIBUTION.md) for applicable rights and checks.

## Archived Termux package

[Fontconfig 2.18.4 for AArch64](third_party/termux/fontconfig_2.18.4_aarch64.deb) is an unmodified Termux package. Its [original copyright and permission notice](third_party/termux/COPYING.fontconfig) applies. The [runtime manifest](third_party/manifests/runtime-libs.json) records the original URL and SHA-256. The build verifies the archived package against that digest before use.

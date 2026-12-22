# Third-Party Notices — DirectEC

The proprietary core of DirectEC (`directec-core/`, `android-app/`) excludes all
third-party code listed below. Each component remains governed by its original
license. Copies of full license texts must be placed in `licenses/`.

## 1. Permissive Components (Compatible with Proprietary Core)

| Component | Upstream URL | Commit / Version | License | Integration Boundary | License File |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Box64 / WowBox64 | *(TBD)* | *(TBD)* | MIT | Separate PE DLL (`wowbox64.dll` / `box64ec.dll`) | `licenses/MIT-Box64.txt` |
| FEX-Emu | *(TBD)* | *(TBD)* | MIT | Separate PE DLL (`libarm64ecfex.dll` / `libwow64fex.dll`) | `licenses/MIT-FEX.txt` |
| Mesa Turnip / PanVK / RADV Xclipse | *(TBD)* | *(TBD)* | MIT *(check variants in SBOM)* | Dynamically loaded `.so` via clean-room ICD loader | `licenses/MIT-Mesa.txt` |
| DXVK 3.x | *(TBD)* | *(TBD)* | Zlib / libpng | Separate PE DLL | `licenses/Zlib-DXVK.txt` |
| D7VK | *(TBD)* | *(TBD)* | Zlib / libpng | Separate PE DLL | `licenses/Zlib-D7VK.txt` |
| SDL3 | *(TBD)* | 3.4.22 | Zlib | Dynamically loaded host `.so` | `licenses/Zlib-SDL3.txt` |
| dxil-spirv | *(TBD)* | *(TBD)* | **[À VÉRIFIER dans le LICENSE du commit exact]** | Separate library / PE DLL | `licenses/dxil-spirv.txt` |
| Oboe | *(TBD)* | *(TBD)* | **[À AUDITER avant gel — Apache 2.0 amont habituel]** | Dynamically loaded / verified in SBOM | `licenses/Oboe.txt` |
| Fossilize | *(TBD)* | *(TBD)* | **[À AUDITER avant gel — MIT amont habituel]** | Separate tool / library verified in SBOM | `licenses/Fossilize.txt` |
| Outfit (font) | https://github.com/google/fonts | `c6f965a0afa8fa6ceb9909884fc9a6c035b5a29f` | OFL 1.1 | Resource of the application, unmodified | `licenses/OFL-Outfit.txt` |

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
| ACE / EAC & EOS syscall emulation patches | **[AUDIT JURIDIQUE & LICENCE OBLIGATOIRE.]** Verify exact upstream license of every patch (no GPL code linked into proprietary core) and assess publisher ToS / TPM risks before inclusion. |

## 4. Modification Notice (Zlib / LGPL / GPL Compliance)
Any modified file originating from a third-party project MUST carry an explicit
header comment recording the modification date and summary of changes.
# 16. DLSS answered by Opti'FrameGen

Date: 2026-12-25. Status: accepted. Replaces the use of OptiScaler.

## Context

OptiScaler put FSR in the place of DLSS from inside the folder of the game, with hooks that broke
the DXVK and VKD3D-Proton of DirectEC for ARM64EC: a game had to give up one or the other.

## Decision

- `directec-ngx` is the `nvngx.dll` that games look for. It answers DLSS with SGSR 2, compiled into
  it, or with the library of AMD, signed and left as it is.
- It is placed in the system folder of Windows, never in the folder of the game. Nothing is hooked.
- What is asked goes from the choice of the player to what runs anywhere: FSR 4, FSR 3.1, SGSR 2.
- The library of AMD decides which cards it offers FSR 4 to. DirectEC does not change its answer.
- A game with an anti-cheat is left alone.
- The model changes while the game runs. DirectEC writes the choice in a small file of the Windows
  environment; a thread of the library reads it, makes the new model aside, and hands it over
  between two images. The game never waits for it. When a model cannot be made, the present one
  goes on. The former one is given back five seconds and sixty images later.

## Consequences

- FSR is for Direct3D 12. A game in Direct3D 11 gets SGSR 2. A game in Vulkan gets no answer.
- For a moment after a change, both models hold memory of the graphics processor.
- FSR 4.1.2 Lite was not offered to any card tried so far: FSR 3.1 takes its place.

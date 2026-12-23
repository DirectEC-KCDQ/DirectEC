# Project status

Append to the journal, never rewrite it. A line is only marked as working with the
proof named next to it. "Tested" means automated tests; nothing has run on a phone
yet. "The bench" is the user space of Android 16 on an ARM64 server, with Wine, FEX and a
software Vulkan driver: neither Adreno, SELinux, nor the services of a phone.

## Components

| Part | State | Proof |
|---|---|---|
| `frame-pacer` | tested | unit tests |
| `components` | tested | unit tests, import of the real packages of the catalogue, without a Wine, which it does not have |
| `auto-profiler` | tested | unit tests; not run on a commercial game yet |
| `direct-debug` | tested | unit tests |
| `runtime` | tested on the bench | unit tests; starts Wine and test programs for x86, x86-64 and ARM64 |
| `trampoline` | builds for Android | unit tests of the decisions; refused system calls tested on Linux with a real seccomp filter |
| `audio-oboe-bridge` | builds for Android | unit tests; exports the 81 functions `winealsa.so` imports; no sound heard yet |
| `wayland-compositor` | tested on Linux | a real client over a socket; the output to Android, in `session`, only builds |
| `buffer-protocol` | tested on Linux | used by the compositor and by `icd-loader` |
| `hardware-buffer` | builds for Android | none yet; needs a phone |
| `gamepad-hub`, `sdl-shim` | tested on Linux | a controller from plug to unplug, used as `winebus.sys` does; exports the 56 functions it loads |
| `icd-loader` | tested on the bench | real compositor and `libwayland`; Direct3D programs drawn with a software driver; no driver of a phone opened yet |
| `shader-engine`, `shader-delivery` | tested on Android 16 without a phone | whole sessions on an ARM64 server with a software driver: 64 pipelines of Direct3D 11 and 12 test programs recorded, compiled before the next start, and compiled again after a change of driver; those shaders accepted by `spirv-val`. No commercial game, no Adreno yet, and the gain in smoothness is not measured |
| Direct Shader Delivery, library | tested on a computer | publication by three contributors on a local repository; the workflow only runs on GitHub once it is on `main` |
| Side bar in game, live frame limit | tested on a computer | screen tests; the limit through a real Wayland connection on Linux; never seen over a running game |
| Vibrations, controls of the side bar | tested on a computer | unit tests of the routing, of the exchange of buttons, of the sticks, of the gyroscope and of the layout; pictures of the screens. No motor, no gyroscope and no controller tried on a phone yet |
| Windows modules on demand | tested on the bench | with every module chosen, a program for x86-64 loads 189 libraries of Microsoft and one for x86 loads 192, all of them; a shader is compiled, XAudio 2.7, XACT 2.10 and 3.7 are created. Pictures of the screens. No game tried yet |
| Commands and places of the buttons of the screen | tested on a computer | unit tests of what each control sends: a command of the controller, a key, a click, or four keys for a stick; each control is placed freely, the arrows one by one if the player wants; pictures. Never used over a running game |
| Animated emojis | tested on a computer | pictures of the screens; the animation itself not seen on a phone yet |
| Figures over the game (HUD), heat guard | tested on a computer | unit tests of each reading and of each decision, pictures over black and white; no figure read on a phone by DirectEC yet |
| `session` | tested on the bench | whole sessions with Wine; the output to a real Android screen only builds |
| `saves` | tested | unit tests, including archives made to escape their folder; the test of links only runs on Linux |
| `steam` | tested | unit tests; the names of its states come from the Windows client; no library was available to read a real installed game |
| `surface-presenter` | builds for Android | unit tests of the decisions only; no image seen on a phone yet |
| `optiframegen`, `bcn`, `cores`, `cores64`, `pagefile` | not started | |
| `android-bridge` | requests tested | unit tests of the JSON requests; the JNI functions only build for Android |
| Public API | published | read without an account; its example is checked by VERIFY and read by the tests of the application. Out of reach while the repository is private |
| Wine | tested on the bench | Proton 11 with twelve patches, built by `wine.yml`; starts the test programs of the bench. Hosted with its complete source code, and in the catalogue |
| FEX | hosted | built by `fex.yml` from FEX 2612 with one patch: a division by zero raises its exception. The overflow of a quotient still raises nothing, as in FEX |
| Android application | tested on a computer | unit tests, whole paths through the screens with a fake core (Robolectric), strict lint; never installed on a phone yet |

## Known gaps

- `DIRECTEC_AUDIO=opensl` is set by the launch plan but not read by the audio bridge,
  which always uses AAudio.
- The compositor does not exchange the clipboard with Android. Windows programs share
  theirs.
- `tools/verify.sh` does not run the client tests of the compositor on Windows; the
  CI does.
- During a game, the frame limit can only go below the one it was started with, by whole
  refresh periods of the screen.
- The temperatures of the CPU and of the GPU are refused to applications by the policy of
  the Redmagic 11 Pro, read on 2026-12-22. The HUD then shows the thermal headroom of
  Android. The CPU figure is the share of DirectEC and its game: Android hides the rest.
- The settings GPU turbo, resource type, BCn, HDR, page file, frame generation, upscaler,
  sharpness and multimedia codecs are not applied yet. The application does not show them.
- Windows modules: XNA needs Mono, which has no package yet. Microsoft no longer publishes
  the runtime of Visual Basic 6 at an address that answers. Games that look for Visual C++
  in the registry, not by its libraries, do not find it.
- Videos inside games: GStreamer and FFmpeg are in the package of Wine, never tried yet.
- CodeQL only runs while the repository is public, see ADR 2.
- Online games with an anti-cheat do not work. The official modules for Linux need a second
  engine, and the agreement of each studio, see ADR 6.

- The phone finds Wine in the catalogue of the application. The public API will have it
  after the merge into `main`.
- Turnip for the Adreno 8xx is an experiment of its author: DirectEC uses the driver of
  the phone unless the player asks for it.

## Next milestones

1. The settings that have no effect yet, then `optiframegen` and `cores64`
   (accepted only once it meets [CORES64.md](CORES64.md)).
2. `DevilMayCry4SpecialEdition.exe` on the Redmagic 11 Pro, once the code is complete
   and pushed.

## Journal

- 2026-12-22: launch through the system linker decided (ADR 1). `runtime` failed on a
  Windows host because `Path::join("c:")` replaces the whole path; fixed by naming the
  drive before joining.
- 2026-12-22: two worktrees sharing one Cargo target directory mixed up their
  artefacts. Use one target directory per worktree.
- 2026-12-22: the NDK does not promise that AAudio callbacks stop once
  `AAudioStream_close` returns; the audio bridge guards against late ones.
- 2026-12-22: CodeQL on `1d6f103`: no alert, 29 Rust rules and 23 workflow rules.
- 2026-12-22: CodeQL on `4d0825b`: no alert, but its log shows that the three files
  reserved to Android were parsed without semantic analysis. The workflow now
  analyses the code for aarch64-linux-android.
- 2026-12-22: CodeQL on `0b0c65f`, now analysing the code for Android: no alert, and
  no file left without semantic analysis.
- 2026-12-22: Android 16 aborts the process when
  `ASurfaceTransactionStats_getPreviousReleaseFenceFd` is given a control missing
  from the statistics; the header does not say so. The presenter checks the list
  first.
- 2026-12-22: the loader needs nothing from `libadrenotools`: Turnip exports the
  documented `HMI` module and only depends on system libraries.
- 2026-12-22: `winebus.so` of the chosen Proton has no udev support: SDL, loaded
  by name, is the only way in for controllers.
- 2026-12-22: Kotlin stays on 2.4.2x: CodeQL cannot read a newer one.
- 2026-12-22: lint found that the rumble of controllers would have crashed without the
  `VIBRATE` permission. Lint is strict since then.
- 2026-12-22: every line of the log loses its tokens, cookies, passwords and Steam
  account numbers before it is kept, in memory or on disk. Measured on a PC: 0.64 µs
  per line. VERIFY refuses an APK with a tracker or an unexpected permission.
- 2026-12-22: CodeQL on `2432aa0`, for the first time with the Kotlin code: no alert.
- 2026-12-22: first publication of the public API on the branch `api`. The workflow that
  rebuilds it only starts working once it is on `main`.
- 2026-12-22: names and icons read from 64 programs of a PC, compared with what Windows
  reports: the same 20 programs have an icon, and names only differ by the translations
  of Windows and the generic names left out on purpose.
- 2026-12-22: Wine links the folder "Documents" of the player to `$HOME`, which was the
  same for all games: their saves would have been mixed. Each game now has its own.
- 2026-12-22: the repository moved to the organisation `DirectEC-KCDQ`. The application
  uses the new address: whoever took the old name could otherwise publish false updates.
- 2026-12-22: Robolectric has no `ImageDecoder` on Windows. The two tests of the real
  decoder only run on Linux, in the CI; the screens are tested with another one.
- 2026-12-22: the seven components of the catalogue came from a repackager. All were
  removed, from the application and from the public API. The catalogue now only accepts
  its authors, DirectEC, and two publishers chosen by the owner of the project.
- 2026-12-22: Wine only listens to `wl_pointer.axis_discrete`, which the compositor did
  not send: no wheel would have worked. Found by reading its driver.
- 2026-12-22: Steam was killed with the session, along with the saves it was still
  sending. It is now asked to end, and gets 45 seconds.
- 2026-12-22: DirectEC hosts the components itself, from the release `components`: some
  publishers replace their files, whose digests then no longer match. DXVK-GPLAsync has
  no licence that allows copies and stays at its publisher.
- 2026-12-22: first builds of Wine: `configure` only looks for `pkg-config` under the
  name of the target, and `amd_ags_x64` needs `libdrm`, which Android does not have.
- 2026-12-22: third build of Wine, listing every error: two files are left.
  `dlls/ntdll/unix/loader.c` uses `M_PERTURB`, which only glibc has.
  `dlls/win32u/opengl.c` uses `framebuffer_surface_funcs` and its helpers outside of the
  part compiled with EGL: build with the EGL of Android, or guard these uses.
- 2026-12-22: a native Vulkan game with more than two images ready went over the limit of
  the player: nothing held it back, and DXVK hid this by limiting itself. Found by the
  test of the live limit; the loader now makes the game wait.
- 2026-12-22: the version of a protocol is also written in tests that only run on Linux:
  VERIFY passed on Windows and the CI failed. Changes of the protocol go through all the
  Linux tests before a push.
- 2026-12-22: five of the seven emojis are the files of Google (Noto, CC BY 4.0). The
  origin of the processor and of the pointing hand is not known yet: to settle before
  any public release.
- 2026-12-22: on the Redmagic 11 Pro, Android announces GPU headroom as supported, every
  second, and a severe skin temperature of 50 °C. The heat guard acts at 95 % of it.
- 2026-12-23: Wine gives every vibration of a controller a second, while games expect it
  to last until they change it. The application ignores that time: it holds the last
  strength asked, starts it again before Android ends it, and stops it at once on zero.
- 2026-12-23: the arrows and the right stick of the screen had formulas of their own, and
  stood at different heights and distances. Both halves now mirror each other, which a
  test checks on three sizes of screens.
- 2026-12-23: libraries of Microsoft are taken out of its installers instead of running
  these in each game: nothing to wait for, no window, and the same files everywhere.
  Three facts to remember. Wine prefers its own library to one found in `system32`, so
  each needs `n,b` in `WINEDLLOVERRIDES`. Visual C++ 2012 to 2022 pack their files with
  MSZIP around LZX. Of 2005 and 2008, only MFC and ATL are taken, on top of the C library
  of Wine.
- 2026-12-23: Direct Debug advised a setting for videos that does not exist, and named
  modules that nothing could install. Both corrected.
- 2026-12-23: the bench found three defects of the Windows modules that no unit test saw.
  Installers for 32 and 64 bits had the same name once imported by hand: one replaced the
  other. With modules chosen for the first launch, Wine copied them (210 MB) and did not
  register XAudio and XACT: they now come after the first start of Windows. ATL and MFC of
  2005 and 2008 blocked the program with the error R6034 in `system32`: they are placed in
  `winsxs`, with a manifest.
- 2026-12-23: Wine is hosted. Its video part has GStreamer and FFmpeg linked in, which are
  under the LGPL: `third_party/manifests/sources.json` pins the source of each of the 25
  projects, with the recipes of GStreamer and our patches. The libraries of Termux inside
  the application had no source beside them either: they have it now (`runtime-libs-1`).
- 2026-12-23: `tools/licences.py` writes the licences of the 100 projects inside the
  application at each build, and fails for one without a text. The screen of the licences
  said that the libraries of Microsoft were free software: they now have a part of their own.
- 2026-12-23: a game with Easy Anti-Cheat or BattlEye had no warning at all. DirectEC now
  tells whether its studio enabled Linux, from the module Valve asks studios to add (ADR 6).
- 2026-12-23: two settings had no effect, or little. The power mode now changes the
  priority of the game, or keeps it off the fastest processors. "GPU Turbo" uses
  `VK_QCOM_queue_perf_hint`, which the driver of the Adreno 840 has: a hint that ends with
  the game. Neither was measured on a phone. That driver also reads BCn textures itself.

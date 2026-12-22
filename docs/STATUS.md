# Project status

Append to the journal, never rewrite it. A line is only marked as working with the
proof named next to it. "Tested" means automated tests; nothing has run on a phone
yet.

## Components

| Part | State | Proof |
|---|---|---|
| `frame-pacer` | tested | unit tests |
| `components` | tested | unit tests, import of the 17 real packages of the catalogue without its Wine |
| `auto-profiler` | tested | unit tests; not run on a commercial game yet |
| `direct-debug` | tested | unit tests |
| `runtime` | tested | unit tests; never launched Wine yet |
| `trampoline` | builds for Android | unit tests of the decisions; refused system calls tested on Linux with a real seccomp filter |
| `audio-oboe-bridge` | builds for Android | unit tests; exports the 81 functions `winealsa.so` imports; no sound heard yet |
| `wayland-compositor` | tested on Linux | a real client over a socket; no Android output yet |
| `buffer-protocol` | tested on Linux | used by the compositor; no Vulkan client yet |
| `hardware-buffer` | builds for Android | none yet; needs a phone |
| `gamepad-hub`, `sdl-shim` | tested on Linux | a controller from plug to unplug, used as `winebus.sys` does; exports the 56 functions it loads |
| `icd-loader` | tested on Linux | real compositor and `libwayland`, fake driver; no Android driver opened yet |
| `shader-engine`, `shader-delivery` | tested on Android 16 without a phone | whole sessions on an ARM64 server with a software driver: 64 pipelines of Direct3D 11 and 12 test programs recorded, compiled before the next start, and compiled again after a change of driver; those shaders accepted by `spirv-val`. No commercial game, no Adreno yet, and the gain in smoothness is not measured |
| Direct Shader Delivery, library | tested on a computer | publication by three contributors on a local repository; the workflow has not run on GitHub yet |
| Side bar in game, live frame limit | tested on a computer | screen tests; the limit through a real Wayland connection on Linux; never seen over a running game |
| `session` | tested on Linux | whole sessions with a shell instead of Wine; the display thread only builds for Android |
| `saves` | tested | unit tests, including archives made to escape their folder; the test of links only runs on Linux |
| `steam` | tested | unit tests; the names of its states come from the Windows client; no library was available to read a real installed game |
| `surface-presenter` | builds for Android | unit tests of the decisions only; no image seen on a phone yet |
| `optiframegen`, `bcn`, `cores`, `cores64`, `pagefile` | not started | |
| `android-bridge` | requests tested | unit tests of the JSON requests; the JNI functions only build for Android |
| Public API | published | read without an account; its example is checked by VERIFY and read by the tests of the application; hosts 17 components with their notices |
| Wine | being built | `wine.yml` compiles the sources of Valve with two patches; all but two files compile, no package yet |
| Android application | tested on a computer | unit tests, whole paths through the screens with a fake core (Robolectric), strict lint; never installed on a phone yet |

## Known gaps

- `DIRECTEC_AUDIO=opensl` is set by the launch plan but not read by the audio bridge,
  which always uses AAudio.
- The compositor does not exchange the clipboard with Android. Windows programs share
  theirs.
- `tools/verify.sh` does not run the client tests of the compositor on Windows; the
  CI does.
- The settings frame rate cap, GPU turbo, resource type, BCn, HDR and page file are not
  applied yet. The application does not show them, except the frame rate cap.
- Videos inside games need GStreamer and FFmpeg, which are not packaged yet.
- CodeQL only runs while the repository is public, see ADR 2.

- The catalogue has no Wine yet: its authors only publish sources for Android, and the
  packages found elsewhere draw on an X server, which DirectEC does not have. It has to
  be built by DirectEC. Until then, a Wine with a Wayland driver can be imported, and
  no game starts without one.
- Turnip for the Adreno 8xx is an experiment of its author: DirectEC uses the driver of
  the phone unless the player asks for it.

## Next milestones

1. A Wine package out of `wine.yml`, then in the catalogue, with its source code.
2. The settings that have no effect yet, then `optiframegen` and `cores64`
   (accepted only once it meets [CORES64.md](CORES64.md)).
3. `DevilMayCry4SpecialEdition.exe` on the Redmagic 11 Pro, once the code is complete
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

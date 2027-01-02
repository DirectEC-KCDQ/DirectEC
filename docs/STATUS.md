# Project status

Append to the journal, never rewrite it. A line is only marked as working with the
proof named next to it. "Tested" means automated tests; what ran on a phone, a Redmagic 11
Pro, says so. "The bench" is the user space of Android 16 on an ARM64 server, with Wine, FEX and a
software Vulkan driver: neither Adreno, SELinux, nor the services of a phone.

## Components

| Part | State | Proof |
|---|---|---|
| `frame-pacer` | tested | unit tests |
| `components` | tested | unit tests, import of the real packages of the catalogue, without a Wine, which it does not have |
| `auto-profiler` | tested | unit tests; not run on a commercial game yet |
| `direct-debug` | tested | unit tests |
| `direct-doctor` | tested on a computer | unit tests on logs written after the messages of Wine, DXVK and VKD3D-Proton: causes, order of the treatments, files set aside and put back, memory kept under 10 MB; whole path through the screens with a fake core. Never tried on the log of a real game nor on a phone |
| `runtime` | tested on the bench | unit tests; starts Wine and test programs for x86, x86-64 and ARM64 |
| `trampoline` | builds for Android | unit tests of the decisions; refused system calls tested on Linux with a real seccomp filter |
| `audio-oboe-bridge` | builds for Android | unit tests; exports the 81 functions `winealsa.so` imports; no sound heard yet |
| `wayland-compositor` | tested on Linux | a real client over a socket; on a Redmagic 11 Pro, a game shows its images through it (journal, 2026-12-23) |
| `buffer-protocol` | tested on Linux | used by the compositor and by `icd-loader` |
| `hardware-buffer` | builds for Android | none yet; needs a phone |
| `gamepad-hub`, `sdl-shim` | tested on Linux | a controller from plug to unplug, used as `winebus.sys` does; exports the 56 functions it loads |
| `icd-loader` | tested on the bench | real compositor and `libwayland`; Direct3D programs drawn with a software driver. On a Redmagic 11 Pro, opens the driver of Qualcomm and Turnip, and Devil May Cry 4 draws through it |
| `shader-engine`, `shader-delivery` | tested on Android 16 without a phone | whole sessions on an ARM64 server with a software driver: 64 pipelines of Direct3D 11 and 12 test programs recorded, compiled before the next start, and compiled again after a change of driver; those shaders accepted by `spirv-val`. No commercial game, no Adreno yet, and the gain in smoothness is not measured |
| Direct Shader Delivery, library | tested on a computer | publication by three contributors on a local repository; the workflow only runs on GitHub once it is on `main` |
| Side bar in game, live frame limit | tested on a computer | screen tests; the limit through a real Wayland connection on Linux; never seen over a running game |
| Process manager of the side bar | tested on a computer | unit tests on Linux for the reading of a program, its priority, its stack and its end; screen tests. Never used on a phone: Android may refuse the stacks, and the task manager of Windows was not opened over a game |
| Vibrations, controls of the side bar | tested on a computer | unit tests of the routing, of the exchange of buttons, of the sticks, of the gyroscope and of the layout; pictures of the screens. No motor, no gyroscope and no controller tried on a phone yet |
| Windows modules on demand | tested on the bench | with every module chosen, a program for x86-64 loads 189 libraries of Microsoft and one for x86 loads 192, all of them; a shader is compiled, XAudio 2.7, XACT 2.10 and 3.7 are created. Pictures of the screens. No game tried yet |
| Commands and places of the buttons of the screen | tested on a computer | unit tests of what each control sends: a command of the controller, a key, a click, or four keys for a stick; each control is placed freely, the arrows one by one if the player wants; pictures. Never used over a running game |
| Animated emojis | tested on a computer | pictures of the screens; the animation itself not seen on a phone yet |
| Figures over the game (HUD), heat guard | tested on a computer | unit tests of each reading and of each decision, pictures over black and white. Images a second, load and temperatures read on a Redmagic 11 Pro during a game; the three designs, the turn and the pinch were only seen on a computer |
| Steady speed | tested on a computer | unit tests on a simulated phone that throttles: at least five sudden drops per hour alone, none with it; screen tests. Never tried on a phone |
| `session` | tested on the bench | whole sessions with Wine; on a Redmagic 11 Pro, a game played from its launch to its end |
| `saves` | tested | unit tests, including archives made to escape their folder; the test of links only runs on Linux |
| `steam` | tested | unit tests; the names of its states come from the Windows client; no library was available to read a real installed game |
| `steam-network` | tested with the real servers, on a computer | without an account: connection, description of a game, download of two free programs, one of 2 GB cut then resumed; the 18 packages of the official client, identical to those of a computer where it is installed. Signing in was opened, not completed: no real library was read |
| `content` | tested | unit tests: resuming, repair, damaged pieces, dangerous names, lack of room; used for the downloads above |
| `steam-agent` | seen on a phone | starts a game of Steam without the windows of Steam (ADR 13). On a Redmagic 11 Pro, on 2026-12-24 at 18:03: Black Myth: Wukong, from « Jouer » to its images, full screen, with the sign-in of DirectEC and nothing else asked. Unit tests of what it is asked and of what it answers; the session is tested on Linux with a script in its place. On the same day at 19:14, seven minutes of the same game: the saves of the cloud came before it, were compared after it, and the game received the controller. The question between two saves, and the start without a network, are not tried on a phone. |
| `epic-network` | signed in on a phone | unit tests against a store made for them: sign-in, renewal, library, installation, update, repair, removal and the words given to the game. The tab « Plateformes » uses it, with the page of Epic for the sign-in, which worked on a Redmagic 11 Pro on 2026-12-24. No game of Epic was downloaded nor started there yet |
| `surface-presenter` | seen on a phone | unit tests of the decisions; the images of a game shown on a Redmagic 11 Pro and on a screen plugged into it |
| `optiframegen`, `npu` | tested on a computer, measured on a phone | images generated by a real driver, compared with the right ones: 46 to 51 dB when a landscape moves, 30 to 42 dB behind a character or texts (28 dB in « Éco »), where a mere mix of both images gives 17 to 30 dB. On a film, the reference of the neural processor gives 34.64 dB and that of the graphics processor 34.58 dB. For 1280 × 720 in « × 2 » on a GeForce GTX 1060, 0.9 ms instead of 1.9 ms. On a Redmagic 11 Pro, with the rights of the application but no game: 1.4, 4.0 and 6.0 ms for each image at 20, 60 and 80 %. Never seen over a game |
| `ngx`: SGSR 2 and FSR in the place of DLSS | tested on a computer | a small program asks for DLSS in Direct3D 11 and 12, on a GeForce GTX 1060 and under Wine with the DXVK and VKD3D-Proton of DirectEC: SGSR 2 gives 26.9 dB where a stretched image gives 22.9 dB, FSR 3.1.6 in Direct3D 12 gives 27.1 dB where a stretched image gives 23.7 dB. FSR 4.1.2 Lite was offered to none of our cards; FSR 3.1 takes its place. No real game, no driver of a phone |
| `bcn` | tested on the bench | textures BC1 to BC7 decoded by the GPU while the game copies them, for the drivers that do not read them. Compared with two real drivers, pixel by pixel: BC6 and BC7 are the same, BC1 to BC5 within 2 steps of 255 of Mesa. Programs for Direct3D 9, 11 and 12 draw a BC1 texture right on an ARM64 server through DXVK and VKD3D-Proton. Never seen on a Mali, nor with a game |
| `pagefile` | tested on the bench | in `ntdll` (patch 16 of Wine). The 32 programs of the bench, for x86-64, give the same results with every big block in the file. The same with the file on a FAT32 disk, for x86-64 and x86. exFAT and full disks: only with the test of the patch. Neither the speed of a phone nor its storage was measured |
| `flux` | tested on a computer | everything that a session does, in one file (ADR 11). Unit tests, and those of the reader on a fake Android. On a Redmagic 11 Pro, a whole performance test of Devil May Cry 4 was recorded and read again (journal, 2026-12-24) |
| DirectEC Cores | in part | crate `cores`, always running, without a network (ADR 10). The Nano Engine works in the game: priorities of the threads whose role is known, time taken by the processor and by the graphics processor told to Android, with warnings before heavy work. It gives a fast processor to the thread that late images wait for, when Android does not. The Pico Engine works in the session: holds the frequency of an Adreno when it is worth it. Unit tests with a fake Android, a fake graphics processor and the processors of seven chips. On a Redmagic 11 Pro, the choice of the variables and the time told for an image are measured (journal, 2026-12-24); the frequency held by the Pico Engine is not effective during a game with Turnip V41, which stays between 282 and 500 MHz. Missing: lowering the quality by itself for Unity and Unreal Engine, the launcher of EA, a session of performance for the compositor |
| `cores64` | not started | |
| `android-bridge` | seen on a phone | unit tests of the JSON requests; the JNI functions start and follow whole sessions on a Redmagic 11 Pro |
| Public API | published | in its own public repository, DirectEC-API, with the components: read without an account while that repository is public. It is private for as long as the tests on a phone last, since 2026-12-24. Its example is checked by VERIFY and read by the tests of the application |
| Wine | seen on a phone | Proton 11 with twenty patches, built by `wine.yml`; starts the test programs of the bench. The last build, `Proton-11.0-3_Direct'EC-v8`, shows the images that a program draws in the window of another one: Big Picture and Black Myth: Wukong run with it on a Redmagic 11 Pro |
| FEX | seen on a phone, in a game | built by `fex.yml` from FEX 2612. Eight patches in `FEX 2612-Direct'EC`: a division by zero raises its exception, the compiler of the code cache follows the options of the game and no longer ends in a crash, games that decrypt themselves start without SMC checks, and calls, new code and the system calls of 32-bit programs cost less (ADR 25). Compared with the nightly of 3 January 2026 on a Redmagic 11 Pro. The overflow of a quotient still raises nothing, as in FEX |
| Android application | seen on a phone, in part | unit tests, whole paths through the screens with a fake core (Robolectric), strict lint; installed on a Redmagic 11 Pro, where a first real game starts: Devil May Cry 4 Special Edition, through its whole performance test |

## Known gaps

- OpenSL ES only plays: recording goes through AAudio. It does not tell when the sound
  crackled, so its latency never adapts.
- Clipboard: only texts go from one side to the other, up to 256 KiB from Windows. What a
  program copies goes to Android at once; the clipboard of the phone only enters Windows when
  the player asks for it in the side bar, as it may hold a password.
- `tools/verify.sh` does not run the client tests of the compositor on Windows; the
  CI does.
- The Redmagic 11 Pro holds its screen at 60 Hz for any application its own game space does not
  know, whatever the application asks for. The side bar says so. Only the player can choose
  144 Hz, in the game space.
- Without a limit in the side bar, or with one above the rate of the screen, a game never waits
  for the screen, even if it asks for vertical synchronisation: the screen shows its newest
  image at each refresh, and the HUD counts all those it makes. A game whose speed depends on
  vertical synchronisation then runs too fast: it needs a limit. With a limit the screen can
  show, or when Opti'FrameGen generates images, every image is paced on the real rate of the
  screen. Enlarging alone paces nothing.
- Where the temperatures of the CPU and of the GPU are refused to applications, the HUD shows
  the thermal headroom of Android. The Redmagic 11 Pro gives both, seen on 2026-12-23. The CPU figure is the share of DirectEC and its game: Android hides the rest.
- HDR10 is off unless the player turns it on, and counts from the next start of the game.
  Only the format with 10 bits and ST 2084 is offered: neither scRGB nor the brightness that
  a game declares (`VK_EXT_hdr_metadata`) reach the screen. What draws over the game stays in
  sRGB. No game was tried, on any screen.
- The page file was never tried where memory really lacks, nor on a phone, whatever the disk.
  Behind the FUSE layer of a computer, on ext4, one check of its test fails: it is not
  explained yet. A disk that is unplugged during a game ends it.
- The resource type of the plan has no effect: every image is an `AHardwareBuffer`, the only
  way to show it without a copy. Compression UBWC can only be turned off with Turnip.
- Textures decoded by DirectEC take 4 times as much memory, or 8 for BC1. A game cannot read
  them back, nor use a part of their memory. DXVK and VKD3D-Proton then describe textures in
  the older way, as `VK_EXT_descriptor_heap` is hidden.
- DLSS is only replaced when the player turns it on. FSR needs Direct3D 12; a game in Vulkan gets no
  answer. A game with an anti-cheat is refused.
- « × 3 » needs a neural processor of Qualcomm. « × 2 » without one was never measured on a phone.
- Generated images: the frame of the game waits for those before it, so commands answer
  up to one frame later. What appears behind something that moves is guessed.
- Windows modules: XNA 4 was tried with a small game, and Visual Basic 6 only by its runtime; no
  real game of either. Games that look for Visual C++ in the registry, not by its libraries, do
  not find it.
- Easy Anti-Cheat: [EAC-TEST.md](EAC-TEST.md) says how to try the genuine one with a product
  of our own. It needs an account that only the owner can open, and the second engine.
- Videos inside games: only the opening of one game was seen on a phone, in Windows Media.
- A window shows its frame until the first image of its game, then disappears.
- A game drawn without the graphics processor stays in its window: nothing tells it from a
  launcher.
- CodeQL only runs while the repository is public, see ADR 2.
- Online games with an anti-cheat do not work. The official modules for Linux need a second
  engine, and the agreement of each studio, see ADR 6.

- On an Adreno 8xx, DirectEC offers Turnip Gen8 V41 Patched of StevenMXZ and uses it for every
  game. It was only tried on an Adreno 840. Without it, or when the player prefers, the driver of
  the phone is used. That of K11MCH1 for these processors stays an experiment, never chosen alone.

## Next milestones

1. `cores64`
   (accepted only once it meets [CORES64.md](CORES64.md)).
2. `DevilMayCry4SpecialEdition.exe` runs on the Redmagic 11 Pro. The fourth scene of its own
   performance test does not reach 120 images a second yet.
3. A Direct3D 11 game and a Direct3D 12 game on the same phone, then Steam.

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
- 2026-12-22: five of the seven emojis are the files of Google (Noto, CC BY 4.0).
- 2026-12-23: the two others were replaced. The processor was a drawing of AnimatEmojis,
  all rights reserved, and nobody knows the licence of the hand. The hand now comes from
  Fluent (MIT), animated here, and the processor is drawn by `tools/brand/emojis.py`.
  Emojis only come from Noto and Fluent from now on.
- 2026-12-23: the API and the components moved to the public repository DirectEC-API, so
  that phones reach them while this one is private. `tools/publish_api.sh` publishes them
  by hand: a workflow would have needed a stored token for the other repository.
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
- 2026-12-23: Opti'FrameGen written from scratch, in fragment shaders of Vulkan 1.0 only.
  The motion is searched for the generated image itself, so it leaves no hole. An image is
  drawn for the refresh that displays it: a game at 40 images per second on a screen of
  120 Hz stays steady. The compositor used to replace an image by the next one before
  displaying it, even when each had its own moment.
- 2026-12-23: a game that draws less than the screen can be enlarged along its edges, in
  one pass, before or after Opti'FrameGen. Off by default: the display enlarges for free.
- 2026-12-23: the store of Steam was asked again for each game without a cover, at each
  start of the application. It is now asked once, unless the player insists.
- 2026-12-23: at 95 % of the heat Android allows, a game goes to 30 images per second at
  once, never under, instead of going down step by step. The screen goes to 60 Hz
  meanwhile: at 144 Hz, 30 would be 28.8. The switch is in the side bar.
- 2026-12-23: the tab "Réglages" became "Paramètres": rotation, sounds of the menus, storage
  (sizes, components, cache), help (a comment prepared for the issues of GitHub, sent by the
  player) and about (phone, updates, terms, privacy, licences). The table of DirectX is
  computed from the real driver with the conditions of DXVK 3.2.1 and VKD3D-Proton 3.2
  (`android-bridge/src/direct3d.rs`). Updates come from the release `update`, which does not
  exist yet. Never tried on a phone: the installation of an update, the copy of a picture,
  the sounds. The two legal texts were not read by a lawyer.
- 2026-12-23: the application speaks French (by default), Spanish, Portuguese of Brazil and
  Russian, or follows the phone. French stays in the sources and is the key of the tables of
  `assets/lang`; `tools/check_texts.py`, part of VERIFY, refuses a text without a translation,
  those of the core and of the manifests included. The interface stays in Jetpack Compose.
  The translations were not read by native speakers. Not translated: names of Vulkan
  functions, `licences.txt`, the headings of the comments sent to GitHub, and the name of a
  component published after the application.
- 2026-12-23: Steam downloads at one of three speeds. Slow writes the client's own limit
  (`DownloadThrottleKbps`, 8000) in `config.vdf`, every other byte of which is kept.
  Extreme removes any limit, adds two lines to `steam_dev.cfg` (separate connections) and
  uses the performance mode; players report mixed results of these lines on computers, and
  the screen says how to go back. Achievements are read from `appcache/stats`, without an
  account or the network: number per game, list, and an announcement during the game. Read
  correctly from the files of a real client on a computer; neither the speeds nor the
  announcement were tried with Steam running on a phone. An achievement is not announced
  for a game started from Big Picture, whose number the session does not know.
- 2026-12-23: the side bar has four menus: "Commandes", "Performances", "Réglages" and
  "Quitter". Their sections fold, and stay as the player left them until the game ends.
  "Performances" holds a process manager (`session/src/tasks.rs`): name, PID, threads with
  their TID, state and priority, processor, memory, stack of a thread, priority of a
  program, and its end. Only the programs of the session can be reached. `wineserver` can
  be looked at, not ended. The numbers are those of Android; the task manager of Wine
  opens from there and shows those of Windows. A stack gives modules and offsets, without
  names of functions. It follows the frame pointers: code without them, and the x86 code
  that FEX translates, cut it short.
- 2026-12-23: Epic Games beside Steam, in the tab "Boutiques". The installer comes from
  Epic and runs without a question (`/qn SKIP_AUTOLAUNCH=1 SKIP_DIRECTX=1`). The games come
  from `ProgramData/Epic/EpicGamesLauncher/Data/Manifests/*.item`, and nothing else of the
  launcher is read. A game is started by the launcher, with its own address
  (`com.epicgames.launcher://apps/...`). When it ends, the launcher keeps up to 15 seconds
  to send the saves: nothing says when it is done. The launcher gives a password for one
  use, the number and the name of the account to the game on its command line: the log hides
  the three of them.
- 2026-12-23: the bench finds the names of the Internet (`bench/names.py`), and a session
  can hold timed orders: a click, a key, a picture.
- 2026-12-23: the launcher of Epic Games stopped when it opened the page that asks for the
  account. Three defects of the Wine package, each with its patch. The fonts that Wine
  brings, Tahoma first, were deleted from the registry at the second start, and Chromium
  stops without the font of the messages of Windows. `dbgcore.dll` was missing: the
  `dbghelp.dll` that the Unreal Engine brings calls it to report an error, and called itself
  until the stack was full. Mono was looked for under a name that nobody publishes.
- 2026-12-23: programs made for .NET Framework and XNA run with Wine Mono, a component of
  the catalogue that comes from WineHQ. One copy serves every game (`RuntimePath` in the
  registry). Windows starts once more in an environment that did not know it. There is no
  Mono for ARM64: a .NET program runs as x86 or x86-64.
- 2026-12-23: the package `proton-11.0-3-directec2` on the bench. .NET programs, x86 and
  "any processor", open their window. From an empty Windows, the launcher of Epic Games
  installs, updates itself, starts again, installs Epic Online Services and shows the page
  that asks for the account.
- 2026-12-23: the Vulkan loader accepts surfaces that nobody sees
  (`VK_EXT_headless_surface`). Wine asks for one when a program has no desktop, as the
  services of Windows; the update of the launcher is one, and stopped there.
- 2026-12-23: textures BC1 to BC7 decoded on the GPU (`bcn`, and `icd-loader/src/textures.rs`)
  for the drivers that do not read them, such as those of most Mali. The first try with the
  real DXVK 3.2.1 showed wrong colors while our own test game was right: DXVK describes its
  textures through `VK_EXT_descriptor_heap`, without any view. That extension and three
  other ways to fill an image are hidden while textures are decoded. The plan also asked for
  a choice between processor and GPU, and for a cache: a copy only takes the GPU a moment,
  and nothing is left to keep. Both settings, that never had any effect, are gone.
- 2026-12-23: Wine `proton-11.0-3-directec2` hosted. The same 30 programs for x86 and x86-64
  ran with it and with the former one: it fails in nothing more, and the texts of Tahoma are
  right again.
- 2026-12-23: Opti'FrameGen and the enlargement change while a game runs, from the menu
  "Performances" of the side bar. The loader tells the game once that its chain of images is
  out of date, as when a window is resized: a game that ignores it goes on as before. Tried
  on the bench with DXVK 3.2.1 (Direct3D 9 and 11) and VKD3D-Proton 3.2. The choice only
  lasts for that game. A game started with both a limit and Opti'FrameGen keeps the share it
  was given at the start: without Opti'FrameGen, it stays under the limit.
- 2026-12-23: that trial showed an older defect of `frame-pacer`. A game that waits for the
  screen and was slow for a moment never got its full rate back: the pacer took its own
  brake for the speed of the game. The loader now tells it when the game stops waiting, so
  it knows how long the game works. A rate that fails is tried less and less.
- 2026-12-23: HDR10 from the game to the screen. The loader names the colors of BT.2020 to
  the games that know several colors, the compositor passes them on with each image
  (`create_hdr10_buffer`), and Android is told for each one. Our tests follow three images,
  the second in HDR10, from a game to what the screen would be given.
- 2026-12-23: OpenSL ES as a second way out for the sound, and a switch for the videos of
  games. Five settings had no effect; all those that the application shows have one now.
- 2026-12-23: a clipboard shared with Android, by the protocol that Wine prefers
  (`wlr-data-control`). The compositor never waits for a program: a text longer than a pipe
  is written by a thread. "Coller le texte du téléphone" types the text where the player
  writes, and leaves it for Ctrl + V.
- 2026-12-23: performance hints of Android (ADPF), except when the player prefers the
  battery. Every two seconds the loader looks for the threads of the game that work the
  most, eight at most, then reports the time of each image and the time it may take. All of
  it from a thread of its own. Android refuses the threads of another process: this can only
  be done inside the game, not by the application.
- 2026-12-23: the package `proton-11.0-3-directec3` on the bench. The 32 programs pass for
  x86 and for x86-64, among them two new ones: `clipboard`, a text from the phone and back
  with the real Wine, and `blocks`, the big blocks of a game. For x86-64 they pass again
  with the page file always in use, which held up to 1.8 GB.
- 2026-12-23: a search bar in "Moteur PC", "Modules Windows" and "Composants", and above
  the games and the achievements when there are nine or more. A component is marked as new
  from its installation until a game has run with it: `session/components` tells what a launch
  uses, which is written down before the game starts and counted when it ends without a crash. The mark
  says what is left to do, as an imported component is never used without being chosen. Never
  tried on a phone.
- 2026-12-23: the speed of Steam's downloads and the announcement of achievements were
  not saved. They are now.
- 2026-12-23: the page file can go to a memory card or to a USB disk (« Disque du fichier
  d'échange »). exFAT and FAT32 have no holes in their files: room is used again instead,
  and taken before it is given to a game. The 32 programs of the bench pass for x86-64 and
  x86 with the file on a FAT32 disk. exFAT could only be tried with the test of the patch.
- 2026-12-23: Direct Shader Delivery after a review of its design. The keys can be replaced:
  a root key, kept offline, signs the list of those to trust. An older manifest is refused,
  and so is what comes from another chip with another driver, with a message. One process
  writes at a time: sharing during a game used to take files the game was writing. Packs of
  512 KiB, files sent to the storage before they are renamed, old versions forgotten after a
  month. Still to do: the library has to leave this repository for `DirectEC-API`, and
  nothing counted yet how many shaders of a game were ready in time.
- 2026-12-23: DirectEC never asks for root, not even as an option: an order of the owner
  (ADR 7). « Vitesse stable », on by default, lowers the limit of a game one step at a time
  once the heat is about to reach 90 % of what Android allows, and gives it back when it has
  cooled. Under 45 images drawn per second, Opti'FrameGen makes one image out of two. While
  the phone is plugged, the battery is watched too, from 40 °C on, and the side bar says how
  to spare it: no application may stop the charge.
- 2026-12-23: « Automatique » announces half of the memory of the phone as video memory. The
  figure of the driver was passed on as is: a game could count the same memory twice.
- 2026-12-23: Proton 11.0-3 build 4 in the catalogue, with the page file on any disk.
- 2026-12-23: a game that asks for DLSS can get the FSR of AMD (« Remplacer le DLSS »), with
  OptiScaler, a new kind of component that the phone downloads from its authors. The game
  sees a GeForce RTX 2060 with the memory of the phone. Two files are added beside the
  executable for the time of the session, never over an existing one, and removed at its end,
  at the next start if it was killed, or when the game is removed from DirectEC.
- 2026-12-23: Direct'Doctor takes the place of the news in the navigation (ADR 9). It reads the
  last session, names the cause and whose fault it is, and changes settings, installs another
  version of a component or sets a library of a mod aside. Each change can be undone. It is
  only started from its screen and refuses to work while a game runs. The news are in
  « Paramètres ».
- 2026-12-23: the mark of a new OptiScaler leaves once a game replaces DLSS, and nothing is
  linked in the environment of a game when a file of the player forbids it.
- 2026-12-23: the texts of the interface were written again, shorter and more neutral, in the
  four languages. A test keeps the screen of a game in landscape, whatever the rotation of the
  phone.
- 2026-12-23: first run on the Redmagic 11 Pro. The application starts, installs its components
  and opens a game in landscape. Three defects that no test on a computer could show:
  - no game started: the application and the core did not agree on one request. The requests are
    now written once, in `android-app/app/src/test/resources/requests.json`, and tested on both
    sides;
  - Android itself restarted while a game was shown under the touch controls: SurfaceFlinger
    cannot mix images with blue first. They are not offered to games any more, and refused
    before they reach Android;
  - the touch controls were drawn over the messages of the launch.
- 2026-12-23: one switch in the main menu turns it, « Vertical » or « Console ». The screen of the
  news is gone, at the request of the owner. It was also the one that asked for the catalogue:
  the page of the components does it now.
- 2026-12-23: the loader keeps the names of the pipelines that a session used. The screen of the
  shaders says how many were ready before the last game started; the goal is 90 %.
- 2026-12-23: the limit of images is chosen in the side bar only, takes effect at once and is
  kept for the next games. DXVK and VKD3D-Proton no longer have one of their own, which could
  not change during a game: the loader is the only one to wait.
- 2026-12-23: Direct3D 9 and 12 with the driver of Qualcomm (0.842.44, Adreno 840). The three
  causes were measured on the Redmagic, and the loader works around them (`repairs.rs`):
  - the driver refuses any shader that copies a specialization constant with `OpCopyObject`,
    which the fixed pipeline of DXVK 3 does 37 times. The copy becomes an `OpBitcast` to the same
    type, which has the same length and the same meaning;
  - it announces that a texel buffer cannot start at any texel, and VKD3D-Proton gives up. It
    can: 3 920 readings in 9 formats, none wrong. The announcement is corrected for the Adreno
    8xx only;
  - it refuses a shader that loads a pointer to memory from a global structure outside of its
    main function, as the decompressor of DirectStorage does, which VKD3D-Proton compiles before
    anything else. The structure now holds the address as an integer.

  Direct3D 12 then draws for x86-64, at the level 11 and with the shader model 6.0: this driver
  has no tiled resources, which the level 12 requires. For x86 it still stops, on descriptors that
  this driver does not map (`VK_ERROR_MEMORY_MAP_FAILED`). Turnip, on the same phone, reaches the
  level 12 and the shader model 6.6 for x86-64.
- 2026-12-23: images are paced on the rate the screen really has, read while the game runs, and
  no longer on the one DirectEC asked for. The errors of VKD3D-Proton now go to the log of the
  session.
- 2026-12-23: a game was hidden on an external screen of the Redmagic, behind « Protection de la
  vie privée en cours ». The view of the game told Android it was a visible password, to avoid
  suggestions. It is now an ordinary text without suggestions, and what the keyboard is still
  composing is typed letter by letter.
- 2026-12-23: every game fills the screen, even the one that opens in a window. The compositor
  enlarges its view without distorting it and hides the frame, which still receives the pointer
  as Wine wants it. Seen on the Redmagic with Devil May Cry 4 Special Edition.
- 2026-12-23: the opening video of this game was black: the media converter of Proton replaces
  the decoders by an empty video when Steam has prepared none. It is left out, and `capssetter`,
  which Wine asks for, is linked. Seen on the Redmagic with `proton-11.0-3-directec5`.
- 2026-12-23: a controller was recognised by a real game on the phone.
- 2026-12-23: the figures over the game are dragged with a finger and stay where they are left,
  never out of the screen. They are under the buttons of the screen, which still answer. Without
  buttons, nothing but the figures covers the game any more. Not tried on a phone yet.
- 2026-12-23: Opti'FrameGen and the decoding of compressed textures leave « Moteur PC ». The
  first is chosen in the side bar, and kept for the game with the enlargement and its sharpness;
  the second is decided by the engine alone. Both still work as before.
- 2026-12-23: DirectEC Cores has its own crate and no switch: the mode « Batterie » no longer
  stops it, it only asks Android to prefer efficiency. « GPU Turbo » now holds the frequency
  through the kernel, with any driver for Adreno; the way before only existed in the one of
  Qualcomm. « Paramètres » can exclude DirectEC from the battery savings of Android, and opens
  the game space of the maker when the phone has one. SSBS is always asked for, and has left
  « Moteur PC »: « Automatique » did nothing. Below Android 14, Android is no longer told about
  the images. None of it was tried on a phone yet.
- 2026-12-23: the resolution of a game stays where it was, in « Moteur PC ». It had moved to the
  page of the game for a few hours.
- 2026-12-24: the loss of speed of Direct3D 10 on Turnip came from an option of DXVK, its mode for
  processors that draw tile by tile. Devil May Cry 4 Special Edition, first scene of its own
  performance test, 1280×720, Redmagic 11 Pro, Turnip V41 Patched, average of 20 readings: 75
  images a second with DXVK 3.2.1, 77 with 2.7.1, 101 with 2.4.1, which has no such mode, and 100
  with 3.2.1 once it is off. DirectEC Cores turns it off for every game on Turnip. Two
  runs of 3.2.1 each way gave the same. FEX 2612 and FEX-20260103 are equal once their code is
  translated, 97 and 100; the first run of a scene is slower, 76. The whole test, other games and
  other phones remain to be measured.
- 2026-12-24: DirectEC Cores chooses the variables of the graphics libraries for the phone, in one
  table (`cores/src/variables.rs`). Those of Zink have no effect yet, as OpenGL does not go through
  it; `MESA_VK_ENABLE_SUBMIT_THREAD` has none with the driver of Adreno for Android, nor
  `WINEESYNC` in our Wine, which has `fsync` and takes NTSYNC when Android gives it. DirectEC
  itself keeps the single file of Mesa under the size chosen in « Moteur PC »: 512 MB, 1 or 2 GB.
- 2026-12-24: DirectEC looks for a new version when it opens, and downloads it on Wi-Fi with the
  components it now prefers. The player installs it in one press, or turns this off in « Mises à
  jour ». No version was published yet: the installation was never seen on a phone.
- 2026-12-24: the icon of a program fills its cover, cut in its middle, without the empty edge
  that many icons have. A game without a cover shows the background it was shipped with, those of Unreal Engine and Unity included.
- 2026-12-24: the main thread of some games waits with an endless loop of turns given up, which kept
  a processor at its highest frequency. After 100 microseconds of it, Wine now sleeps 50
  microseconds each time (patch 18, `DIRECTEC_REST=0` turns it off). In `proton-11.0-3-directec7`,
  tried on a phone and not in the published catalogue yet.
- 2026-12-24: recipes of shaders mixed the parts of two pipelines: 3,163 of 8,345 for one game. The
  driver crashed on them and their preparation was given up. The recorder forgets a handle whose
  pipeline cannot be kept, and the replayer refuses incoherent parts. Recipes recorded before
  this must never be shared, and have to be cleared by hand on a phone that has some.
- 2026-12-24: the whole performance test of Devil May Cry 4 Special Edition, Redmagic 11 Pro,
  1280x720, averages of its scenes 1 to 4. Turnip V41 Patched with `directec5`: 95, 96, 95 and
  71. WN-Turnip 1.19 with `directec7` and the preset « Extrême » of FEX: 149, 138, 175 and 87 in a run
  made by hand. The two differ by more than the driver, so they do not rank the drivers.
  WN-Turnip is offered in the catalogue as a choice, V41 remains the one used.
- 2026-12-24: tried and removed: the two busiest threads of a game kept alone on the two fastest
  processors. The threads that they start inherit those two processors for ever, compilers of
  shaders included. Scenes 2 to 4 went down from 136, 168 and 84 to 106, 169 and 75.
- 2026-12-24: where the time of the thread of DXVK goes during scene 4, from a profile: 71 % in x86
  code translated by FEX, 18 % in Turnip, 5 % in `winevulkan`.
- 2026-12-24: the screens have flat panels, one family of letters and one plain orange button each.
  No button and no menu moved. The HUD has three designs with the same figures, turned by a
  touch and resized by a pinch. Seen on pictures made on a computer, not checked on a phone yet.
- 2026-12-24: the fonts Chakra Petch and Oxanium have no Cyrillic letters: in Russian, the HUD uses
  the font of the phone.
- 2026-12-24: the application is called `com.direct.EC`. Android sees another application: what was
  installed as `io.github.spetnaz971.directec` keeps its data, which has to be copied, and the
  whole paths inside of the Windows folders corrected. The code keeps its packages.
- 2026-12-24: the stream of a session, in Rust (crate `flux`, ADR 11), and `tools/flux.py` to follow it
  from a computer.
- 2026-12-24: the Pico Engine sends a real command that does nothing with its wish, every 50 ms: the
  kernel may end a mark by itself, and forget the frequency that it carries. In scene 4 of Devil May Cry 4, the graphics processor
  then runs at 826 to 1200 MHz, 1040 on average over 3 seconds; it was at 282 to 500 before.
- 2026-12-24: with `VK_EXT_descriptor_buffer`, which DXVK leaves off on Turnip, the scenes of Devil May
  Cry 4 gave 139, 130, 168 and 79. It ran while two threads were still kept on two processors, so it
  only compares with 106, 169 and 75 for the last three. Measured again without them: 146, 140, 163
  and 96, against 154, 149, 168 and 96 without the extension. No gain: DXVK keeps its choice.
- 2026-12-24: the threads of Devil May Cry 4 waited for a processor while the two fastest ones were
  almost idle. Android was told that an image may take 16.7 ms, the time of a screen held at
  60 Hz. With 8.3 ms, it moves the thread of DXVK to a fast one by itself. Whole test, WN-Turnip
  1.19, `directec7`, « Extrême »: 148, 133, 163 and 83 before, 154, 149, 168 and 96 after.
- 2026-12-24: four ways to share the processors, in turn every six seconds of one test: 154, 146, 173
  and 93. In the heavy part of scene 4, Android alone gives 99 images a second, one thread kept on
  a processor 91, two threads 94. One run each, on scenes that change: a small difference proves
  nothing. DirectEC now only acts when Android leaves late images on a slow processor.
- 2026-12-24: in scene 4 the fast processors run at 4.0 GHz of 4.6, with a sensor at 106 °C where the
  chip slows down at 105: heat is part of what limits it.
- 2026-12-24: the video memory announced to a game follows the memory of the phone, whatever its
  graphics processor: 2 GB under 12, 4 GB with 12, 6 GB with 16, 8 GB above 22, never more than 4
  on a Mali. A phone with 12 GB had no limit, and one with 16 announced 8.
- 2026-12-24: Opti'FrameGen looks for the movement as FSR 3.1 does (`fidelityfx.json`). A new choice,
  « Adaptatif », draws as many images as the screen shows, up to six for each one of the game.
  Tested on a computer, not tried on a phone yet.
- 2026-12-24: the same test with the driver used by default, Turnip V41 Patched, `directec7`, « Extrême »
  and 8.3 ms told to Android: 167, 158, 174 and 91. During scene 4, the thread of DXVK stayed on
  the slow processors.
- 2026-12-24: the same again with the sharing of the processors by DirectEC Cores, and no trial setting:
  168, 158, 178 and 99. That thread is then on a fast processor for the whole of scene 4.
- 2026-12-24: the same test three times with nothing changed gives 99, 97 and 99 in scene 4, and 168,
  167 and 172, then 158, 161 and 156, then 178, 185 and 171 in the others.
- 2026-12-24: the menus of Devil May Cry 4 and its page of results stay at 120 images a second by the
  game's own limit. Its performance test goes above, up to 226, and the HUD has no limit.
- 2026-12-24: why the thread that draws waits in scene 4 of Devil May Cry 4. In each image the game copies
  two dynamic buffers, of 256 and 16 KB, back into a staging buffer, maps it for reading and writing, then
  copies it again: DXVK waits there for the graphics processor, 2.0 to 2.25 seconds out of every ten. A
  build that compares the contents found them already known in every one of these copies but the first,
  through the whole test. The DXVK of DirectEC (`patches/dxvk`, `tools/build_dxvk.sh`) keeps a copy of what
  the processor wrote and gives it back without waiting, for any program that does the same. It stops for a
  buffer that is never read back.
- 2026-12-24: the same test with a first version of that DXVK: 193, 176, 200 and 121, against 168, 158, 178 and 99,
  note S, clean pictures in the four scenes. In its heaviest part, scene 4 gives about 110 images a second, and 79 to 97
  for the slowest hundredth. One run. That version forgot the buffers written by tiles, which this game does not use.
- 2026-12-24: the version kept, `dxvk-3.2.1-directec2`, corrects that. `bench/copies.cpp` mixes copies, mappings,
  updates, tiles and recorded lists at random and compares every byte. On the PC, 24 draws of 6000 rounds with the 32-bit
  files of the package: a difference in two draws, 5 and 9, with the same number of wrong checks as the original
  DXVK gives. The Direct3D of Windows has none: a defect of DXVK with recorded lists, cause not found. Reading back takes
  about 30 µs there instead of 250. The package itself, its 64-bit files included, has not run on the phone yet.
- 2026-12-24: four wallpapers for the menus, chosen in « Paramètres » › « Personnaliser »: Vitres, Pixels,
  Voile and Manette, or Uni for the former background. Programs drawn by the graphics processor (AGSL) at
  half the size of the screen, some thirty times a second, moved by time, the finger and the way the phone is held.
  Sharp behind the games, blurred and still behind any other screen or message; stopped when the battery saver
  or the switch of Android against animations says so. Android 12 shows a picture instead. Their light
  was worked on with the help of Gemini, in drawings of our own. Seen in the pictures of the tests, not on the phone yet.
- 2026-12-24: this version of the application is 1.7.0, number chosen by the owner. The code Android
  compares is made from it: 10700.
- 2026-12-24: OpenGL starts to be prepared: Mesa 26.3.3 with Zink, its OpenGL on Vulkan, compiled for Android and
  changed to use the Vulkan loader of DirectEC and to do without a DRM device. The core and the application know this new kind of
  component. No package yet, and nothing has run on a phone.
- 2026-12-24: a component is found whatever is around it: a zip that holds a folder, another archive or a driver alone,
  and packages without a description whose folders are `system32` and `syswow64`, or that only hold the libraries of FEX or
  Box64. Tried on the PC with the real files of FEX-20260103, Turnip 27 R4 and DXVK GPLAsync 2.4.1, not on the phone yet.
- 2026-12-24: « Personnalisé », in the translation of the processor, now opens a screen: the options of FEX and Box64
  by section, over one of the four presets. What the preset already does is not kept. The name of each option was checked in the
  sources of FEX 2612 and Box64 0.4.2. Those that do nothing for Windows programs are left out: `BOX64_DYNACACHE`,
  `BOX64_LD_LIBRARY_PATH` and `BOX64_EMULATED_LIBS` among them. They can still be written by hand.
- 2026-12-24: `FEX_HIDEHYPERVISORBIT` is never applied to a game with an anti-cheat, whatever the player writes.
- 2026-12-24: the experimental code cache of FEX can be chosen. A game writes which code it met, and the next start of
  the game translates it first, with the program of FEX for that. It replaces the usual cache, which hides that code from it.
  The two libraries of `fex-2612-directec2` only differ from those of `directec1` by their date. Unit tests, and a whole session on
  Linux with a script in the place of FEX: its gain is unknown, and it has not run on a phone.
- 2026-12-24: the side bar takes 32 % of the screen instead of 30.
- 2026-12-24: DirectEC speaks to the servers of Steam without its client, for the sign-in, the library and the downloads
  ([ADR 12](adr/0012-steam-without-its-client.md)). Nothing of it has run on a phone.
- 2026-12-24: first start of the official client, tried on a computer with Wine 10. The program of its installer, from 2024,
  first fetches the former 32-bit client, whose cleaning deletes our packages: 645 MB received. With the program of the packages in
  its place, it takes the 18 packages as they are and downloads nothing more.
- 2026-12-24: « Auto » is gone from the settings that are only on or off, and from those whose usual value never changes. It
  stays where DirectEC looks at the game or at the phone: preset and engines of the translation, video memory, sound, versions
  of the components. A setting put back to its usual value is no longer kept as a choice of the player. UBWC is a switch.
- 2026-12-24: the account of Steam in « Boutiques »: sign-in with a QR code, the application of Steam or a password, library with
  search, downloads one after the other that go on after a pause, a cut or a restart of DirectEC, updates, check and removal of the
  games. A running game stops them until it ends. The password is not kept; the authorisation is encrypted with a key of the
  security chip of the phone. After the installer of Valve, DirectEC completes the client by itself. Unit and screen tests only:
  nobody has signed in yet, neither on a computer nor on a phone.
- 2026-12-24: the windows over a screen have the colour of the panels, so that their buttons show.
- 2026-12-24: the keyboard of the phone opens by itself when the player clicks a field of a program, known by the text
  cursor the program shows there, and closes when they click elsewhere. The image rises just enough to keep the field in
  sight. The menu « Clavier » only keeps the keyboard and the paste button. Not tried on the phone yet.
- 2026-12-24: the menus sound at each key, touch and press. « Sons des touches » turns them off. Android's own click is off, so
  that nothing sounds twice. Two sets, approved by the owner on a mock-up: « Cristal », the usual one, and « Croisé », chosen in
  « Personnaliser ». Written by `tools/brand/interface_sounds.py`.
- 2026-12-24: the vibration test of the side bar follows « Vibrations sur »: the controller, the phone, or both. It says why when
  no controller can vibrate.
- 2026-12-24: menus with a keyboard, a controller or a mouse. Each screen begins on its first useful button and finds its place
  again on the way back; the tabs show where the keys are; fields let the arrows through and only open the keyboard of the screen
  when asked; texts without a button are read with the arrows or the right stick; LB and RB turn the tabs; Escape goes back;
  a window begins with the button that changes nothing. A test walks the 24 screens with the arrows, in both orientations, and
  fails when a command cannot be reached. Not tried with a real controller on the phone yet.
- 2026-12-24: a file exported over a longer one kept the end of the former: Android only empties it when asked. An export of
  shaders sent to the library was damaged so; saves and logs were written in the same way. They are now emptied first, then read
  again and compared. Seen on the file of issue 19, reproduced by a test.
- 2026-12-24: permission `WAKE_LOCK`, for the downloads of games while the screen is off.
- 2026-12-24: « Variables d'environnement », « Bibliothèques remplacées » and the other variables of FEX and Box64 are lists: an empty
  line waits after each one that is added, several can be pasted at once, a wrong one is explained, and one button removes all
  those that are marked. They were a single text whose next line nobody could guess.
- 2026-12-24: this version of the application is 1.8.1, number chosen by the owner: 10801 for Android.
- 2026-12-24: the first two contributions to Direct Shaders Delivery failed. The first had no file. The second had a good
  one, which GitHub did not give to the workflow because this repository was private, and the answer accused the file.
  It was also damaged by the export written over a longer one, corrected above. The library, its form and its
  workflow are now those of DirectEC-API, which is public. The text around the file is free, a
  missing or wrong file can be replaced in the same issue, and each refusal says its reason. Only the versions of
  DXVK and VKD3D-Proton in use are exported. Tried in a container with the file of the second contribution: 2,906
  pipelines accepted, 2,059 shaders valid, published at the third player. Problems told from the application go there too.
- 2026-12-24: Steam is started with `-no-cef-sandbox`: its windows are web pages, whose sandbox does not exist under Wine.
- 2026-12-24: one sign-in for DirectEC and for the official client of Steam, which receives the account and the language of the
  player before it starts. Tried on a computer with Wine 10, without network and with an invented account: the client reads the
  file and Windows decrypts it. Whether Valve accepts what is handed over is still to be verified on a phone.
- 2026-12-24: the switches of « Moteur PC » answer at once. They waited for the engine to work out the settings again, and
  a second touch in that instant was lost: found by a test that failed once on a busy computer.
- 2026-12-24: Steam was slow and is not any more: DirectEC chooses its servers by what they really give, asks for a late piece
  twice, and opens up to 64 connections. The owner confirmed it on a Redmagic 11 Pro.
- 2026-12-24: the button « Téléchargements » opens a screen of DirectEC instead of a window of Steam: for each game, what is
  downloaded and what is installed, in bytes and in percent, the speed, the time left, pause and removal, with the downloads of
  the official client. What was cut when the application closed goes on by itself; what the player paused stays paused.
- 2026-12-24: 74 Windows modules in ten categories: 47 come with Wine or DirectEC, 27 are offered from their publishers. The 37
  packages were opened and checked on a computer, none was tried on a phone. The free `xgameruntime.dll` is built, not hosted yet.
- 2026-12-24: the alert of a crash names the program, waits to be sure that it stopped the game, and can be silenced and brought
  back from the help. The false one of the trial version came from the compiler of the code cache of FEX.
- 2026-12-24: Direct'Doctor is examined on 36 sessions whose cause is known: 26 right answers out of 33 at first, 36 out of 36 now.
- 2026-12-24: three switches for each game of Steam: its own mode for difficult devices, the cloud, and playing offline, which
  turns the cloud off. They write in the files of the official client: their effect is still to be verified on a phone.
- 2026-12-24: vibrations of a controller plugged by USB are sent by DirectEC where the phone has no driver for them. The driver is
  written and its tests pass; not tried on the phone yet.
- 2026-12-24: the game behind the launcher of Unreal was read under a name in small letters, which a disk of Android does not
  find: such a game was described from its launcher alone. Found by a test on Linux.
- 2026-12-24: Steam started for a game never ended to load: the options of FEX chosen for the game also counted for the client,
  whose pages write their own code all the time. Seen on a Redmagic: with `FEX_SMCCHECKS=none`, the process of the pages takes a
  whole processor and is started again every minute; with the preset « stable » and nothing else changed, it takes 7 % and
  stays. The clients of Steam and of Epic Games now keep safe options, for FEX and for Box64, and the game keeps its own. Unit
  tests; not tried on the phone yet.
- 2026-12-24: processes of Windows outlived their session when their first thread had ended, and one of them kept a processor busy
  for three hours. They are now found by their other threads, and closed with the others.
- 2026-12-24: Android asks once for each controller plugged by USB, if the player ticks « Toujours ouvrir » in its question.
- 2026-12-24: a game of Steam starts without the windows of Steam: a small program of DirectEC speaks to the library of the
  official client (ADR 13). Seen on a Redmagic 11 Pro with Black Myth: Wukong, a game with Direct3D 12: about three seconds to
  sign in, and no page of Steam.
- 2026-12-24: in that first game, the controller did not answer. The library of Steam kept it for its own layouts, which only its
  windows can load. It is now asked to leave the controllers alone. Not verified on the phone yet.
- 2026-12-24: that game also started without the saves of the cloud, which the windows of Steam bring by themselves. The program
  now asks for them before the game and sends them after it. When the phone and the cloud both changed, the player chooses.
  Tested on Linux with a script in the place of the program; not tried with a real account.
- 2026-12-24: a game of Steam starts without a network, by itself when the phone has none. It must have been started once with
  one. Tested on Linux with a script; not tried on a phone.
- 2026-12-24: opening the keyboard from the side bar closed the game: the buttons of the screen left while Android was still
  going through the views. Reproduced by a test, then corrected.
- 2026-12-24: the page of the sign-in to Steam, the start of its games, « Boutiques » and the page of a game show the logo of
  Steam, as its guide asks. The written agreement of Valve has to be asked before the public release.
- 2026-12-24: after a touch, a controller could not reach the two buttons of the choice between saves; and the arrows could not go from
  « Retour » to the fields of the sign-in. Both found by tests before any version had them, and corrected.
- 2026-12-24: Big Picture works on the Redmagic 11 Pro. The official client signs in by itself with the authorisation of DirectEC,
  shows the library, and is driven with the controller for minutes: 144 images per second, the rate of the screen, and 1 % of
  them later than 9 ms. It needs `directec8`: with `directec4`, its pages stopped twice (`0x80000003`), then stayed white.
- 2026-12-24: the first review of the program that starts the games of Steam found a way to lose a save: when newer saves of the
  cloud could not come before the game, those of the phone were sent over them after it. They now stay on the phone until a
  start brings the others. The states where that is allowed are tested; not seen on a phone.
- 2026-12-24: what that program is asked, with the authorisation of the player, stayed on the disk if the phone turned off before
  it was read. DirectEC now removes it when it opens. Tested.
- 2026-12-24: what DirectEC builds has a new name: the project, its exact version, then `DEC`, as in `Proton_11.0.3-DEC`,
  `FEX_2612-DEC` and `DXVK_3.2.1-DEC`. A correction of the same version becomes `DEC2`. The files are those of `directec8`,
  `directec3` and `directec2`, compared one by one; only the description of the package changes. The catalogue tells which older
  ones a component takes the place of: the games set to them go on with the new one, and the older ones leave the phone.
- 2026-12-24: « Automatique » preferred another build of DXVK to the one of DirectEC, because `arm64ec` was read as a version
  number. What DirectEC built now comes first. Consequence: DXVK of DirectEC had not run on the phone in that mode until now, nor
  FEX of DirectEC in its last build. Both have to be proven there before they are published.
- 2026-12-24, 20:00: a game started from Big Picture, by the player, on the Redmagic 11 Pro: the benchmark of Black Myth: Wukong,
  Direct3D 12, every quality on « Faible », « Super résolution » 100, no generated images, 2688x1216. Averages 25 then 26 images
  per second, 5th percentile 22 then 24, lowest 4 then 21, no damaged texture seen. The graphics processor is at 99 % during the
  whole test: it is the limit. The goal, 60 all along, is far. A game started from there has the settings of the client of Steam, not
  those of the game in DirectEC.
- 2026-12-24: during that test, a controller nobody touched took up to 0.8 of a processor: its sticks tremble by 0.05 %, hundreds
  of times a second, and each time wakes Windows, the client of Steam and the game. Movements under 0.2 % are no longer sent,
  except at the middle and at the ends. Unit tests; the gain is not measured on the phone yet.
- 2026-12-24, 20:20: the player reached 55 images per second, steady, in the same benchmark on a Snapdragon 8 Elite, at 720p, with another
  application. That is the mark to beat. Ours is known at 2688x1216 only, with nearly four times as many pixels: nothing can be compared yet.
  Games started from Big Picture now see 1080, 900 or 720 lines if the player asks for it in « Boutiques »; not tried on the phone.
- 2026-12-24: leaving Big Picture opened the desktop window of Steam and its shop, 2 GB of memory. DirectEC now closes the client when Big
  Picture is left and no game runs. Tested on Linux with a client made for it; not tried on the phone.
- 2026-12-24: DirectEC Cores told Android that the processor had been working while it was waiting for the graphics processor, in
  every version until now. Both are told apart after thirty images in a row. Unit tests; neither the heat nor the speed is measured yet.
- 2026-12-24, 20:27: the page of Microsoft for a lost password stayed blank in the sign-in to Epic Games. Measured on the phone: the page was
  told that its window had no height, and was one pixel high. The view now has the size of its place; not seen on the phone yet.
  The player may also sign in with their own browser, and paste what the last page says.
- 2026-12-24: the launcher of Epic Games never installed on the phone: its package was received, then refused as « not a program », since
  DirectEC only knew `.exe` files. Packages of Windows Installer now go to `msiexec`. The same package installs to its end in the
  Wine 10 of a computer, with the options of DirectEC; not tried on the phone yet.
- 2026-12-24: any `.msi` can be added like a game. After it, the page of the game lists what it installed, and the player chooses what
  « Jouer » starts. Tests of the core and of the screens; no real package was installed on the phone.
- 2026-12-24: a game that asked for the whole screen keeps it, with the keyboard and the controller. A window that another program
  opens goes just behind it, and comes in front when it becomes a game or when the game ends. What the game itself opens, and what the
  player opens, stays in front. What a game covers is no longer given to Android, which has less to compose. Tested on Linux with a
  real client; not measured on the phone. Android has no mode where a program owns the screen, as Windows had.
- 2026-12-24: the names of what DirectEC builds, once more and for good: `Proton-11.0-3_Direct'EC-v8`, `FEX 2612-Direct'EC`,
  `DXVK 3.2.1 Direct'EC-v2`. The lists say how each DXVK and each VKD3D-Proton prepares its shaders and waits for the graphics
  processor. A game set to a former name goes on with the new one; the former builds leave the phone. Tested; not seen on the phone.
- 2026-12-24, 21:23: the owner signed in to Epic Games on the Redmagic 11 Pro, with the page of Epic. The launcher of Epic Games is
  removed, with its code, its tests and its installer. The page of Epic Games shows its logo, whose agreement has to be asked.
- 2026-12-24: the tab « Boutiques » is now « Plateformes ».
- 2026-12-24: three images against two, or six, measured on a computer: a Direct3D 11 program under Wine 10, DXVK 3.2.1, the Vulkan loader
  and the compositor of DirectEC, a software renderer and a simulated screen. From two to three images: 30 to about 59 images per second at
  60 Hz. DirectEC already has six, in « mailbox »: 60.0, and 60 for the slowest 1 %, where three images give 28. No other variant did
  better in two series, so nothing changes. These figures compare; they are not those of a phone.
- 2026-12-24: the sounds of the menus are now « Prisme » and « Velours », validated by the owner on a page with the sounds. « Prisme »
  was then made 20 % less sharp, measured with DIN 45692 on each of its fifteen sounds. What is switched, chosen or opened is
  heard instead of the touch, and the sounds come from the side of the arrow. « Cristal » and « Croisé » are removed. Not heard on the phone yet.
- 2026-12-24: the icon of « Plateformes » is « Les étages », validated by the owner.
- 2026-12-24: a small piece of a download could be asked twice when all the others had come within a few milliseconds. A piece is no
  longer late before a quarter of a second. Found by the test of the interrupted download, once in eight runs; thirty runs since without a failure.
- 2026-12-24: two touches on the name of the application, on « Jeux », open a small card that leads to the Discord server of DirectEC;
  one touch does nothing. The owner chose the card among two mock-ups, 35 % smaller: 244 dp wide. The same card opens from « À propos », for
  those who use a controller. Its tip is the last of all: it waits until every other one was read, and only shows on « Jeux ». The
  link has no date of end, says Discord.
- 2026-12-24: the package of the free `xgameruntime.dll` is in the catalogue again, under its proper name. No game was tried with it.
- 2026-12-24: the cover chosen by the player could be replaced by the one DirectEC was looking for at the same moment. It now stays, and
  the other picture is not left behind. A test failed without the correction.
- 2026-12-25: 2.7.1 is merged, its packages are published, and it is installed on the phone of the owner. The former builds of our
  components are no longer hosted. Downloaded without an account, the 21 packages looked at have the hashes of the catalogue.
- 2026-12-25: 64-bit games compute the old floating-point instructions with every digit, whatever the preset. The protections of the
  recent games of PlayStation need it (FEX issues 4556 and 5988: Stellar Blade, Until Dawn, Spider-Man 2…), and compilers use nothing of
  it in 64 bits. A variable chosen by the player still wins. No such game was tried with DirectEC.
- 2026-12-25: FEX keeps up to 1 GB of translated code for each choice of its options, and removed none: a game had 5.65 GB. Each choice
  now has its folder; the one in use stays, the others share 1 GB, the oldest go first. The former folder is taken over, limited in the
  same way. Tested on a computer, not on a phone.
- 2026-12-25: Big Picture opens without Windows ([ADR 15](adr/0015-big-picture-without-windows.md)). In « Plateformes », under Steam,
  « Big Picture » is « Natif » by default, or « Client Windows »; the client is also offered when the pages do not open. The phone
  downloads the pages of Valve from its servers and draws them in its web view; the core of DirectEC answers where they expect the
  client of Steam: battery, network, controllers with their own symbols, library, downloads, shop, keyboard in the language of the
  player, « Retour Direct'EC ». Each game started there keeps its own settings. Tried in the Android 16 emulator of a computer, with
  an invented player and a simulated Xbox controller: home, the page of a game, the menu, the shop in French, the keyboard, the way
  back; 8 to 12 seconds for the first opening (52 MB downloaded), half a second for the next ones. The owner opened it on their phone
  on 2026-12-25 at 04:41: the picture of the player was missing, because the client of Valve serves those pictures itself. DirectEC now
  fetches them from Valve; not seen again since. Not measured on the phone; not tried: vibration asked by Steam, a game started from it.
- 2026-12-25: the application is no longer shrunk by R8, as the owner asked: 58 MB instead of 33.
- 2026-12-25: a game of Steam or of Epic Games can go to another disk: the window « Où l'installer ? » offers the phone and each disk,
  with their free space, and a place too small cannot be chosen. The client of Valve finds a game of Steam by a link, at its usual
  place. A disk that is not plugged in leaves the games of the player in the list; a game of Steam then carries the badge « Disque
  débranché », and started, it says that its disk is not plugged in. A disk in FAT32 refuses files of more than 4 GB, and it is said.
  Tested on a computer: the unit and screen tests; under Wine 10, a Windows program follows the link. No real disk was tried on the phone.
- 2026-12-25: a game without a resolution of its own starts at 1280 × 720; « Écran » still follows the panel when the player chooses
  it. Tested on a computer; not seen on a phone.
- 2026-12-25: the side bar no longer shows the images per second, the 1 % slowest and the worst image; the HUD shows the images per
  second and the 1 % slowest. The section « Fluidité » stays, with the limit of images and its other settings. Not seen on a phone.
- 2026-12-25: the games already in the library are read again once, by the reader of DirectEC as it is today; nothing the player
  chose changes, and a game whose disk is not plugged in waits for another day. Black Myth: Wukong should no longer be shown as
  DirectX 11. Tested on a computer: a screen test with an old game; not seen on a phone.
- 2026-12-25: version 2.7.2 of the application, 20702 for Android.
- 2026-12-25: version 2.7.3 of the application, 20703 for Android.
- 2026-12-26: EGL25, the OpenGL of DirectEC (ADR 19). Tested on a computer, under Wine on Wayland, with
  the processor as the graphics card: a program that draws as those of 1998 did, for 32 and 64
  bits, and the small game of XNA 4, 60 and 120 right images. Never seen on a phone.
- 2026-12-26: seven minutes of Black Myth: Wukong were read again. Nearly nothing is compiled during
  the action: 7,093 and 2,748 pipelines come in two groups, while the game loads, and take 100 s
  and 70 s. Six of the eight processors are then busy at 98 %, at 100 to 104 °C: more threads
  would only heat the phone. What helps is to compile them before (ADR 18).
- 2026-12-25: 2.7.3 is installed on a Redmagic 11 Pro over 2.7.2, signed with the key of the owner;
  it opens with the games that were there. No game was started.
- 2026-12-25: a game that imports OpenGL and draws with Direct3D is shown with Direct3D. The phone
  showed Black Myth: Wukong as OpenGL. The games already in the library are read again once.
- 2026-12-25: the runtime of Visual Basic 6 is a module of Windows, chosen for the games that ask for
  it. Microsoft still publishes it. Tested on a computer: DirectEC reads the package, and the
  runtime answers under Wine.
- 2026-12-25: a small game of XNA 4, made for 32 bits, draws 120 right images under Wine with the
  Mono and the DXVK of DirectEC. Never seen on a phone.
- 2026-12-25: `ngx` answers DLSS with SGSR 2 in Direct3D 11 and 12, or with the library of AMD in
  Direct3D 12; OptiScaler is removed, with the enlargement of the images, its sharpness and the
  rendering scale (ADR 16). Tested on a computer: a small program on a GeForce GTX 1060 and under
  Wine; never in a real game on a phone.
- 2026-12-25: the model that answers DLSS changes while the game runs, with the preset of the side
  bar (ADR 16). Tested on a computer: a small program changed four times under Wine and kept
  drawing. Never in a real game on a phone.
- 2026-12-25: Opti'FrameGen keeps only « × 2 » and « × 3 », and the movement of the images is
  followed on the neural processor, aside from the game (ADR 17). « Éco », « Équilibré » (60 % at
  first) and « Netteté » follow the images at 20, 60 and 80 %; they change while the game runs.
  Tested on a computer; measured on a Redmagic 11 Pro without a game (1.4, 4.0 and 6.0 ms for
  each image), never over a game.
- 2026-12-25: the code and the shaders of a game are prepared after it, for the next start, by a
  service Android shows and the player may stop; a start waits ten seconds at most for its
  shaders, and no longer for the translation of the code (ADR 18). Tested on a computer; the gain
  is not measured on a phone.
- 2026-12-25: a game that falls within a minute of its start is tried once more as another
  graphics card; what worked is kept for the game, and a game with an anti-cheat is never started
  again this way (ADR 18). Tested on a computer; not seen on a phone.
- 2026-12-25: « Plein écran exclusif » and « Borderless Gaming » are the two choices of « Affichage »;
  a game of DirectX 9 or older starts in « Borderless Gaming ». Tested on a computer; not seen on
  a phone.
- 2026-12-25: a controller stays connected from one screen to the next, in the menus and after a
  game; it goes back to Android when the player leaves DirectEC. Tested on a computer; not seen
  on a phone.
- 2026-12-25: a game that Steam starts keeps its own shaders and its own cache. Tested on a
  computer; not seen on a phone.
- 2026-12-26: Windows starts once for each Wine and each Mono, away from the games, and what it
  leaves is a base that nothing changes. A game only has its own files and its own registry over it,
  and keeps them when its Wine changes, without another start of Windows (ADR 20). Tested with two
  builds of a genuine Wine on a computer: a game goes to another Wine in 2.5 s once its base is
  there, instead of 17 s. Two games made by the engine of 2.7.3 went over the base and kept their
  registry and their files. Never on a phone.
- 2026-12-26: « × 2 » no longer asks for a neural processor (ADR 17). Not measured on a phone
  without one.
- 2026-12-26: EGL25, the OpenGL of DirectEC, is offered as a component to install by hand (ADR 19).
  Tested on a computer with the same sources; its build for Android was never started on a phone.
- 2026-12-26: new Windows modules, taken from their publishers and told to Windows without running an
  installer (ADR 21): SQLite 3, LAV Filters (the codecs of K-Lite), QuickTime 7.2, and the Riched20
  and MSFTEdit of Microsoft. Tried on a computer, in a game started by DirectEC under a genuine Wine:
  a query, two text fields, QuickTime that says its version, a video in 64 bits; taken back, the
  registry is what it was. The image of a video in 32 bits stops there. Never on a phone.
- 2026-12-26: MDAC, MSXML 6, Vulkan and OpenAL stay those that DirectEC had, for the reasons of
  ADR 21.
- 2026-12-26: the log of Windows and the updaters that games install start only when asked (ADR 21).
- 2026-12-26: each image of a game asks less of Linux: its fence is shared instead of copied, and the
  number of the thread is read once. On a computer, 14.7 system calls instead of 17.5 on the thread
  of the game, and 69.7 us instead of 71.1, which is close to the error of the measure. Nothing is
  claimed for the speed of a game. The measure is `what_an_image_costs`, in `icd-loader`.
- 2026-12-26: version 2.7.4 of the application, 20704 for Android, installed on a Redmagic 11 Pro over
  2.7.3 with the key of the owner. The data were kept and it opens with its three games. No game was
  started with it yet. The catalogue 22 is published.
- 2026-12-26: first trials of 2.7.4 by the owner, read from the stream of four sessions. No game drew
  an image. Black Myth: Wukong was started by the own program of Steam, signed in, and ended within
  0.3 s: `NtRaiseException Exception frame is not in stack limits`. The same happened once in 2.7.2,
  right after FEX had prepared its code, while the session before it, without prepared code, lasted
  14 minutes with the same settings. Cyberpunk 2077 ended after 2 s with its own report of errors,
  without prepared code: its cause is not known.
- 2026-12-26: a game that ends within ten seconds with the code FEX prepared is started again without
  it (ADR 18), and this end is now told as a crash. Tested on a computer; not seen on a phone.
- 2026-12-26: generated images no longer slow a game down (ADR 22). In the test, the screen never
  refreshes, and a game keeps its speed and gets one image between each of its own. Not measured on
  a phone yet.
- 2026-12-26: controllers stay with Android in the menus, in Steam OS and in the games. DirectEC only
  takes one for its motors, during a game, when « Vibrations sur » is « Manette » or « Les deux ».
  This replaces the entry of 2026-12-25: a controller held by DirectEC did nothing in the dialogs and
  in the windows of Android. Tested on a computer; not seen on a phone.
- 2026-12-26: « Big Picture » is called « Steam OS » in the application. The longest texts are written
  as one point on each line, in the four languages.
- 2026-12-26: 2.7.4 built again with the corrections above, debuggable for the trials of the owner,
  and installed on a Redmagic 11 Pro over the former one. The data were kept. No game was started with
  it yet.
- 2026-12-26: a game no longer makes its swapchain again when generated images are switched on, changed
  or switched off (ADR 22), as in Opti'FrameGen 4.1, which leaves the game alone. Not seen in a game yet.
  It was first done for the controller that Black Myth: Wukong no longer heard. That had another cause,
  found later the same day (ADR 23).
- 2026-12-26: Devil May Cry 4 fell on its first generated images with WN-Turnip 1.19: one submission
  waited for a semaphore of the game and for a fence of the display. Reproduced on a Redmagic 11 Pro
  without a game, with the real loader, compositor and driver. After the correction, seven changes in a
  row (« × 1 », « × 2 », « × 3 ») pass with WN-Turnip 1.19 and Turnip V38.
- 2026-12-26: the generator was read by the validation layer of Khronos for the first time. The first
  step of the search read the image it was drawing, and the small luma was left in a layout it was not
  made for. Both are corrected. Neither was the cause of the fall above.
- 2026-12-26: the code that FEX prepares between two games is no longer used (ADR 18), and its option is
  gone. The session of Wukong that stayed black had started again after a fall caused by this code. The
  black screen itself was not reproduced.
- 2026-12-26: « Direct Debug » and « Direct Shaders Delivery » left the side bar. Both stay in the
  application.
- 2026-12-26: 2.7.4 built and installed again with these corrections, at the request of the owner without
  the complete verification on the computer: that of GitHub decides before anything reaches main.
- 2026-12-26: a game that no longer hears the controller and a game that stops had one cause (ADR 23): the
  library of the neural processor took the signal of Wine. Found on a Redmagic 11 Pro in a running Devil
  May Cry 4. The thread of XInput, then the main thread of the game, were gone for Android and alive for
  Windows. The signal, sent by hand to an idle thread of that game, ended it; sent to a program without
  this library, it did nothing. With the correction, the library of the phone asks for the signal and Wine
  keeps it. Confirmed by the player in Devil May Cry 4 with generated images: the controller works, and the
  game ran for four minutes without stopping. A longer game is still to be played.
- 2026-12-26: programs of 64 bits that fell as they started, now and then, all fell at `LoadLibraryW`
  (ADR 24). Black Myth: Wukong did when it was started again after Steam OS. Corrected and measured on the
  phone: that place was free in 400 starts of 400.
- 2026-12-26: Black Myth: Wukong started from Steam OS stayed black, twice out of two. In the session that
  was kept, its main thread ended by a stack overflow, 34 seconds after its start. Until then, one thing
  differs from two sessions that work: `steamerrorreporter64.exe`, which the game starts every time, fell at
  `LoadLibraryW` (ADR 24). With the correction above, no program fell there any more, and the game started
  from Steam OS and showed its images at the first try of the player. It stayed black again twice later
  that morning: this was not the cause.
- 2026-12-26: the task manager of Windows left the side bar. The processes shown by DirectEC stay there.
- 2026-12-26: a test of the side bar failed on GitHub since « Direct Shaders Delivery » left it: it no longer
  scrolled down to the corners of the display before touching one. Repaired with the agreement of the owner.
  The application was right.
- 2026-12-26: the black screen of Black Myth: Wukong has its cause (ADR 25): with `FEX_SMCCHECKS=none`, FEX
  ran instructions of the game before they were decrypted, at random from one start to the next. Corrected
  in FEX, where that option stays. Shown with a program made after these pieces, then confirmed by the
  player in the game, from Steam and from Steam OS.
- 2026-12-26: `FEX 2612-Direct'EC` built again with five more patches, compared with the nightly that the
  owner takes as an example, and put on the phone.
- 2026-12-26: during a game, the Xbox button of a controller opens and closes the side bar. « Select +
  Start » no longer does, and goes to the game. In the menus this button still opens Steam OS. Asked by
  the owner, and confirmed on the phone. Held down, it could open the bar again at the next move of a stick
  (found by the review): corrected, not on the phone yet. The complete verification was not run on the
  computer, at their request: GitHub ran it, and it passed.
- 2026-12-26: version 2.8.0. The side bar is made of tiles and inner pages, from a mock-up approved by the
  owner. A menu fits without scrolling on a Redmagic 11 Pro, nothing is smaller than a thumb, LB and RB turn
  the menus and B goes back one page. Its functions are all there. Its tests take the new ways to the same
  assertions.
- 2026-12-26: the HUD « Classique » has a new design, from the same mock-up. « Cadran » and « Courbe » did not
  change.
- 2026-12-26: the HUD no longer shows 0 % for the graphics processor now and then: the driver of Qualcomm
  answers « 0 0 » when it has counted nothing yet. The last figure stays for up to five seconds.
- 2026-12-26: a change of « Traduction personnalisée » no longer brings the settings back to their top.
- 2026-12-26: a single automatic copy of the saves stays after each game, instead of twelve, at the request of
  the owner. A second one only lives between going back to a copy, or importing one, and the next game.
- 2026-12-26: drivers are sorted for the chip of the phone, with the Adreno each was made for beside it. Those
  for other phones are folded away. The Adreno comes from the notes of their publishers (`adreno` in the
  catalogue, revision 23).
- 2026-12-26: Direct'Doctor was graded on 10,000 failures made in Wine (ADR 9).
- 2026-12-27: 2.8.0 (20800 for Android) passed the complete verification: 599 tests of the engine, 353 of the
  application. Built debuggable, signed with the key of the owner and installed on a Redmagic 11 Pro over
  2.7.4, with its data. No game was started with it yet, and its new side bar was only seen in pictures.
- 2026-12-27: `DirectEC-API` is private, at the request of the owner. Until it is public again, the application
  cannot download the components that are hosted there, nor the news of the catalogue.
- 2026-12-27: version 3.0.0 (30000 for Android). What follows is in it.
- The library of Epic Games shows what each game takes, installed or not. It is asked once for each version, one
  game after the other as they are seen, and never on a plan that counts what comes. An answer that comes after
  the player changed is for nobody. Eleven tests; not seen with a real account yet. If the phone leaves such a
  plan while the list stays open, a weight is only asked when its line is seen again.
- The first start of Windows is announced in a few words, without the wrong idea of one Windows for each game.
- « Multijoueur Avertissement » replaces « Multijoueur bloqué », and tells the risk of a ban. DirectEC still
  gets around no anti-cheat (ADR 6).
- « À propos » tells « KCDQ© French Freeware ».
- Direct3D 12: a game prepares two images at most ahead of the graphics processor, instead of three
  (`VKD3D_SWAPCHAIN_LATENCY_FRAMES=2`); the variable of the player wins. Measured on a Redmagic 11 Pro at
  1280 x 720. Cyberpunk 2077: 48.6 images per second without it, 49.3 and 48.9 with it, and the image is
  finished 29 ms after the game hands it over instead of 48; with 1, it falls to 37.4. Black Myth: Wukong: 50.3
  without it, 50.6 with it, 21 ms in both cases.
- The controller and the touch controls of the screen reach the game without waiting for the next image of
  Android. A wired controller was already read directly.
- Nano Engine knows how long the graphics processor takes with generated images too: until now it was told
  nothing, and kept the processors fast for nothing. Not measured on the phone yet.
- Generated images cost Black Myth: Wukong 7 images per second of its own (43 instead of 50), as the graphics
  processor is the limit. The owner keeps the rule of ADR 22: they are never held back.
- Found, not solved: during a game, this phone draws every layer again with the graphics processor
  (`forceClientComposition`), with and without a screen on HDMI. Wukong runs at 50.6 images per second
  with that screen plugged in, and at 51.7 without it. DirectEC does not ask for it; its cause is looked for in
  the settings of the phone.
- The code that FEX keeps for a game stays within its limit of 1 GB, or that of the player. FEX only counted what
  it wrote when it could map the file, which it cannot on Android. Corrected in FEX (patch 0009), and DirectEC
  starts a cache again when it is twice as large as its limit, whatever the version of FEX. This limit was wrong:
  Black Myth: Wukong needs about 9.7 GB, and stuttered more than with 2.8.0. See 3.1.1.
- Drivers for the graphics chips of Arm (PanVK) and of Samsung (RADV) are in the catalogue, revision 24, each
  with the models its publisher names. They are never installed by themselves. No phone with such a chip was
  tried.
- Not in this version yet: Box64 built by DirectEC, the memory on a file, the presentation times of Android 17,
  and the second engine for EAC and BattlEye. A Linux system for x86-64 runs on the phone for the latter, without
  root; neither Wine nor a game was started with it.
- 2026-12-27: version 3.1.3 (30103 for Android). What follows is in it.
- - Direct'EC Cores, from the audit: the cache of FEX now says in the launch log (look for translation-cache) what
  it asked, what the free room allows and what the files really hold, index apart; a cache already built stays when
  the room shrinks.
- - On the second engine, Nano gives Android its advice again (ADPF through the native passage of the Vulkan layer),
  and Flux tells apart why it could not. Not measured in a game yet.
- - In the mode Performance, the workers of a game that stay busy and wait for the processor come down by steps of
  2, to 8 at most; sound, controller, presentation and cache threads are left as they are.
- - Pico: a portable pacing for Mali, Immortalis and Xclipse (Android's own timing); the protocol of the buffer is
  version 7.
- - Second engine, for trials only: FEX for Linux now serves the memory above the address space of the phone (about
  512 GB): Wine sees a 47-bit space, the helper buffers of the starter of EAC, its images, their code and their
  atomic operations work; the starter goes past its first error and then stops on a null read inside services. EAC
  and BattlEye still do not work, and the file system view of /proc is unchanged.
- The code that FEX keeps may take 16 GB for each kind of program, 64 and 32 bits. At each start, when the room that
  is left is known, the limit of a file is also held below 7/16 of what is left beyond 6 GB: two new files and their
  indexes, which were measured at up to a seventh of them, fit in it; what the game itself writes meanwhile is not
  foreseen. The pages of the stores keep up to 1 GB for each file. Black Myth: Wukong on a Redmagic 11 Pro at 1280 x
  720, second start: 8 images longer than 50 ms instead of 19 with 3.0.0, first image after 40 s instead of 63, 50.5
  images per second.
- In the mode « Performance », Android no longer hears of the images that a game without any limit makes faster than
  120 per second, or than the screen of the phone if it is faster, each image being judged alone: it slowed the
  processors down for them. AIO-Graphics-Test on a Redmagic 11 Pro, three runs before and one after: 616 and 928
  images per second in Vulkan, 461 and 699 in Direct3D 12, 423 and 639 in Direct3D 10, 245 and 481 in Direct3D 9,
  252 and 483 in Direct3D 8, 6606 and 6513 in Direct3D 11. The hottest processor reached 99.6 °C for a moment
  instead of 79. Android is asked every two seconds, and hears of every image again once it says that it limits the
  phone because of its heat. That last part has tests, and was not measured on a phone; on the Redmagic, Android
  still told of no limit with processors read at 99.6 °C, so it may well not act there. A trial of 20 minutes is due
  before players get this version. No other phone was tried, and no change for a game below 120.
- Several accounts of Steam share the phone: one plays at a time, the others wait with their games; only the tokens
  are encrypted, as before. A game that runs keeps the account it started with. Installed games are common; as on a
  PC, some games keep one save for all accounts. A sign-in that fails while another plays leaves that account in
  place, and a refusal that arrives after an account signed in again leaves its new token in place.
- « Installer » starts what it was pressed for even if the list of the store changes at that very moment: the press
  was lost, without a word, and a test failed now and then since 3.0.0. With several places to install to, the
  question may still close by itself when the list changes.
- The second engine, for trials only: a whole Proton for x86-64 Linux, translated by our FEX, with the graphics
  driver of the phone, without root. DirectEC knows how to start it, and never chooses it by itself. No version of
  it is in the catalogue. The one that was tried comes from Kron4ek, and will not be delivered.
- What was seen with it on the phone, the engine being read in the process each time. AIO-Graphics-Test 2.5.1 draws
  and shows Vulkan and Direct3D 9 to 12; Direct3D 8 crashed, then froze, then worked. Cyberpunk 2077 started and
  waited for the list of the network cards, which Android refuses, until it closed itself. FEX now answers in its
  place: the game shows its menus and ends its own benchmark, at 43.2 images per second against 49.1 with the usual
  engine and the same settings (1 % low 13.4 against 18.0), then at 44.4 in a second run without closing it. Its
  owner heard the sound and played with a controller. The first images stayed black, as Proton takes the surface of
  a window away: our patch 0011 of Wine brings them back.
- With `FEX_SMCCHECKS=none`, FEX for Linux kept the translation of a library that was unloaded, and ran it in the
  place of the next one: six wrong answers out of nine in a program made for this, none since. It is the likely
  cause of the failures of Direct3D 8, which worked the only time it was started since. This was not seen with the
  usual engine.
- The second engine looked faster than the usual one before this version, most likely because Android slowed the
  usual one down. With this version both are level in Vulkan and Direct3D 10, and the second is behind by 8 % in
  Direct3D 12 and 18 to 29 % in Direct3D 8, 9 and 11. All but Direct3D 11 read each image back, which few games do.
- With the second engine, Wine is shown the official libraries of the anti-cheats when they are in
  `files/anticheat` (their publisher's, untouched), and told how Proton loads them. Nothing else.
- EAC and BattlEye do not work in this version. The genuine starter of EAC may freeze with the second engine. With a
  FEX that was corrected since, and is not in this version, it runs, then stops by itself: it wants memory at
  addresses that Android does not give on this phone. The official bridge of BattlEye loads; no game was started
  with it. [EAC-TEST.md](EAC-TEST.md) tells what was seen.
- Not in this version: 32-bit programs with the second engine; Box64 built by DirectEC; a safer memory on a file;
  the presentation times of Android 17.

## 2027-01-01 · 3.2.0 baseline

The local source tree at 80a6c9b contains the 3.1.9 driver catalogue, Direct Debug and Doctor changes,
and the 3.2.0 Windows x64 module installer. The NX809J reports com.direct.EC 30200.
The download links in the README identify the 3.1.3 archives. Subsequent in-app updates follow the
installed package. A launch that reaches a menu does not establish that the game is playable.

## 2027-01-01 · 3.2.1 local validation

The Original build uses version code 30201. Add Game can open a nearby setup program in the
game prefix while keeping the main executable selected. Direct Debug distinguishes repeated
Wine lock waits, incomplete Unreal reports and a crashed RHI thread. Doctor offers reversible
changes. The Khazan temporary settings option isolates GameUserSettings.ini in the steamuser
prefix for a session. Changes made to that file during the session are temporary. The next
launch also restores the original file after an interruption.

On the NX809J with Android 16, DXVK 2.7.1, Turnip V41 and Direct3D 11, Khazan finished cold
shader compilation in both modes. With recording enabled, Continue reached Mount Heinmach.
Movement and camera input worked at a displayed 30 FPS. The Adreno 8xx FEX path uses page
tracking and multiblock translation with vector TSO. Other GPU families retain their existing
translation settings. See [DSD](DSD.md) for the comparison protocol.

The profile test covers Direct3D 11 and 12 on Android 14 with 4 KiB pages and Android 15 with
4 or 16 KiB pages. The figures below are memory reported to the game, in MiB.

| SoC | GPU | Test input RAM (MiB) | Reported VRAM (MiB) |
|---|---|---:|---:|
| Snapdragon 870 | Adreno 650 | 11300 | 4096 |
| Snapdragon 8 Gen 3 | Adreno 750 | 15200 | 6144 |
| Dimensity 8100 | Mali-G610 MC6 | 11300 | 4096 |
| Dimensity 9300 | Immortalis-G720 MC12 | 15200 | 4096 |
| Exynos 2100 | Mali-G78 MP14 | 11300 | 4096 |
| Exynos 2500 | Xclipse 950 | 15200 | 6144 |

These are simulated profile inputs for 12 and 16 GB phones. The backend uses available system
interfaces for thermal and sensor readings. Memory technology, UFS generation and external fan
power remain hardware recommendations. Physical performance on the six SoCs remains unverified.

On two cold starts with a local pack, Direct Debug recorded 6,643 compiled pipelines out
of 6,643, then VK_ERROR_DEVICE_LOST during the game's own loading screen. Limiting DXVK
to two compiler threads did not prevent the second failure. A clean start with recording
on and no pack reached gameplay again. The cause of the device loss remains open.

After the player chose Quit, Wine reported virtual_setup_exception stack overflow.
The leader was a zombie while 37 workers remained. For directly launched programs,
Direct Debug tracks this Wine error separately per launch. If the leader becomes a
zombie within 30 seconds and stays in that state for eight seconds without a process
exit, the session returns through normal cleanup with unknown exit status. This avoids
waiting on a stale window. Steam, installers and shader preparation keep their own
lifecycles. This recovery does not repair the exception inside the game.

## 3.2.1 frame limits

The launcher and Android display loop used to replace both zero and values above
60 with 60 FPS. This could leave the game drawing only 30 FPS with ×2 or 20 FPS
with ×3. With both automatic controls off and the game set to Unlimited, the
launcher now omits `DIRECTEC_FPS_CAP`. The compositor forwards zero when the player
removes a limit during play. A positive sidebar limit includes generated images.

In the Performances sidebar, Vitesse stable adjusts the rate in steps. Anti-surchauffe
targets 30 game frames per second on compatible display modes when the phone
overheats. At ×2 or ×3 that target corresponds to 60 or 90 output frames per
second. A lower manual limit still wins. Neither switch changes the other.

Rust tests cover 42 launch combinations for local and Steam games, including
90, 120 and 144 FPS. The frame pacer tests check that releasing a limit removes
the wait with ×2 and ×3. Linux compositor tests exercise 72 → 30 → unlimited
and 240 FPS on a simulated 60 Hz display. These tests do not measure game
performance on the phone.

## 2027-01-01 · 3.2.2 Arabic interface

The interface supports Modern Standard Arabic (العربية). On first use, an
Arabic primary Android locale selects System. A saved language takes priority.
On an upgrade, select System to follow Android or العربية to keep Arabic
regardless of the system language. The PC game language remains independent.

Arabic menus and the session sidebar read from right to left. The HUD keeps
its physical screen corner. The catalog contains 1,412 messages, including
seven counters with six Arabic plural forms, and both legal notices have
Arabic editions. Run `python tools/check_texts.py` to check the catalog and
`LanguagesTest` to exercise locale selection, layout and screen translations.

The local Android suite passed 389 tests. Two image decoder tests skip Windows.
Release lint reported no issues. All 21 selected tests passed again after the
last wording changes. Robolectric covered Arabic in portrait and landscape,
including the HUD position when switching languages. On the Redmagic phone,
the signed Original update preserved the app identity and opened the same
library in French. The phone's system language was left unchanged.

## 2027-01-02 · 3.2.3

Direct Shaders Delivery 1.1 updates shader preparation. The virtual gamepad
includes LS and RS for stick clicks. The Compatible FEX preset uses mtrack.
Stable speed and overheating protection now adjust rendering speed separately
from the manual frame limit and the selected frame generation factor.

The signed Original APK replaced the previous installation on the NX809J.
On this device, Schedule I held 30 FPS for 85 seconds with both controls active.
A heavier scene averaged 27.8 FPS over 111 seconds. The thermal limit cleared
when the controls were disabled.

# 10. DirectEC Cores: two engines that always run

Date: 2026-12-23. Status: accepted.

## Context

The owner wrote GHLP Cores 5.1.3 for another application, and gave its code to DirectEC. It has a
Nano Engine, which follows the images of the game, and a Pico Engine, which speaks to the
graphics processor. DirectEC Cores had to take them over. It is the heart of the application: the
owner wants no switch for it.

GHLP Cores runs inside of the application that shows the game. In DirectEC the game, the session
and the menus are three processes, and Android only lets a process speak of its own threads.

## Decision

- **One crate, `cores`, in two processes.** The Nano Engine is in the Vulkan loader, thus in the
  game. The Pico Engine is in the session, which knows what the player sees.
- **No switch.** `DIRECTEC_POWER` tells the engines what the player prefers. « Batterie » changes
  their aims, it does not stop them.
- **The Nano Engine never makes the game wait.** The game hands over the times of an image and a
  copy of its fence; a thread of ours waits for the graphics processor and speaks to Android.
  Closing a window waits for that thread, 50 ms at most when a drawing hangs.
- **The advice on speed is looked up when it runs.** Nothing below Android 14, which only hears
  of the time of the processor, as its sessions only follow threads; processor, graphics
  processor and total time from Android 15; warnings from Android 16, at most one every 500 ms.
- **An image may take 8.3 ms when nothing limits the game**, even on a screen held at 60 Hz. With
  the 16.7 ms of that screen, Android finds the game twice too fast and leaves its threads on slow
  processors.
- **Android shares the processors out, DirectEC corrects it.** `places.rs` orders the processors
  by the speed that Linux gives, whoever made the chip. It acts when images are late three times
  in a row, every two seconds, while the thread they wait for stays on a slow processor. That
  thread, and the second one if the chip has enough big processors, gets a fast one for itself;
  the others share the rest. All is given back once nothing is heavy. What a game chose for its
  own threads is kept.
- **SSBS is always allowed**, as GHLP Cores does, and left « Moteur PC ». It is asked for by the
  trampoline at the start of every program of Windows, whose threads inherit it. GHLP Cores only
  asked with an Adreno: it is a matter of processor, so DirectEC lets the kernel answer.
- **A thread is given its priority once**, and only a higher one. The process manager of the side
  bar has the last word. The first refusal of the system ends it.
- **The Pico Engine holds the highest frequency only when it is worth its heat**: all the time
  with « GPU Turbo », whatever the mode, or in « Performances »; for two seconds after a late
  image in « Équilibré »; never in « Batterie » alone. Not behind the side bar, not in the
  background, and not once Android says the phone is severely hot. The kernel forgets the wish
  by itself if DirectEC dies.
- **The variables of the graphics libraries depend on the phone**, in one table grouped by library.
  Those of the player win.
- **Only work is told as work.** When thirty images in a row are handed over while the graphics
  processor still draws the one before, the game waits for it. Android is then told the time its
  threads really worked, and aims at the pace of the graphics processor, a tenth slower. The first
  image that does not wait ends it.
- **Nothing needs root** (ADR 7): after five refusals in a row, the frequency is left to the phone.
- **The log of the session says what works**: whether Android follows the threads of the game, and
  whether the graphics processor is held.

## Left out of GHLP Cores

- Taking the name of another application to get the fast modes of a maker. The player adds
  DirectEC to the game space of the phone, which « Paramètres » opens.
- The fixed limit of 60 images per second: the player chooses it in the side bar.
- Lists of games: engines are recognised by their files, in `auto-profiler`.

## Consequences

- Without an Adreno, the Pico Engine does nothing. Mali and Xclipse only have the sessions of
  Android.
- `setNativeSurfaces` of Android 16 is not used: the surface belongs to the session, not to the
  game, whose threads are followed.
- The sharing was measured on a Snapdragon 8 Elite Gen 5 only. The other chips are simulated in
  tests, from the frequencies that their makers give.
- Lowering the quality of Unity and Unreal Engine games remains to be done.

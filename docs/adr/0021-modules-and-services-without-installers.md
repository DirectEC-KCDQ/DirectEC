# 21. Modules told to Windows without their installers, and services on demand

Date: 2026-12-26. Status: accepted.

## Context

Filters of DirectShow and QuickTime only work once Windows knows them, and want folders of their
own. DirectEC never runs an installer. Besides, Windows starts services that no game waits for.

## Decision

- **Registrations.** The real installers ran once, on a computer, under Wine. What they wrote is in
  `third_party/manifests/windows-registry.json`: keys, values, and places of files. DirectEC writes
  the same for the modules chosen for a game, and only for the programs, 32-bit or 64-bit, whose
  files are there. A module that is no longer chosen gives back the value of the base (ADR 20).
- **Packages.** They come from their publishers: Microsoft, Apple, SQLite and the author of LAV
  Filters. Installers in pieces inside an MSI are read too.
- **LAV Filters stands for K-Lite.** The basic pack of K-Lite is made of it. The pack itself may not
  be taken apart and given again.
- **What stays the one of Wine.** `VulkanRT` would replace the link to the driver of the phone.
  OpenAL Soft already does what `oalinst` does. MSXML 6 is only given in cabinets of the method
  Quantum, which DirectEC does not read. The MDAC 2.8 that Microsoft still gives is an update
  without its base: a record set opens with the ADO of Wine and not with it.
- **Videos.** GStreamer and FFmpeg are inside our Wine, and decode by software. A test keeps the
  decoders of the chip out.
- **Services.** The log of Windows, and the updaters of Edge, Google and Adobe, start only when a
  program asks. Wine would start the last ones two minutes after the game. The others stay: the
  controllers, the network, the clients of the stores and the anti-cheats need them, so
  `services.exe` is never ended.

## ReviOS

Its playbook (CC BY-SA 4.0) was read for its ideas; none of its files was copied. Wine reads almost
none of the values it changes: the share of the processor between programs, the limit of the network,
the mode for games, maintenance, the reports of errors of the kernel and the priorities by program
are not read, and writing them would change nothing. Only its idea on services is kept. Removing the
store, Edge or Defender has no object here: Wine has none of them.

## Consequences

- A start is 65 ms shorter and 11 MB lighter on a computer.
- LAV Filters shows a whole video in 64-bit programs. In 32-bit ones, its sound is right, and its
  image stops on the bench, with and without DXVK: it is not proven. It is off unless chosen.
- A version of LAV Filters has the number of its libraries in their names: another one needs a new
  manifest.

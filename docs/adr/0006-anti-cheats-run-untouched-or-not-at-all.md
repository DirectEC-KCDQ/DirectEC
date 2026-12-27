# 6. Anti-cheats run untouched, or not at all

Date: 2026-12-23, amended 2026-12-27. Status: accepted.

## Context

Many online games refuse to start without their anti-cheat. The owner of the project wants
DirectEC to be **compatible** with Easy Anti-Cheat (EAC) and Anti-Cheat Expert (ACE), not to
get around them. What is known today:

- **EAC and BattlEye** have an official client for Linux, that Proton loads. It only works in
  games whose studio enabled it: [Steamworks](https://partner.steamgames.com/doc/steamhardware/proton)
  asks for `easyanticheat_x64.so` next to the library of Windows, or for a setting on the
  servers of Epic.
- That client is a Linux library for **x86-64**. The Wine of DirectEC is made of ARM64
  programs, which cannot load it. There is none for ARM64: Epic
  [writes](https://dev.epicgames.com/docs/game-services/anti-cheat/using-anti-cheat) that its
  client does not support Linux ARM64, Android or virtual machines.
- [eac-arm64-emulation-poc](https://github.com/StonkGuy/eac-arm64-emulation-poc) reports that
  the genuine client works on ARM64 when *all* of Proton is x86-64 and runs under the Linux
  version of FEX, with a more faithful emulation of `ptrace`, signals and code that changes
  itself. Its author warns that an account may be banned.
- **ACE** installs a kernel driver, and its publisher does not announce any support of Wine.
  Players report that some games accept the Steam Deck alone. The
  [public documentation](https://github.com/silentninjabee/ACE-Anticheat-SDK-Documentation)
  of its SDK is for studios, mostly for mobile games: it has nothing for us.

## Decision

- DirectEC only ever runs the **official, unmodified** modules, taken from their publisher,
  in games whose studio **enabled** them. The verdict is theirs.
- DirectEC never hides itself or its emulator, never claims to be another device such as a
  Steam Deck, and never answers in the place of an anti-cheat.
- The application says, game by game, what is known, before the player loses time.
- **EAC and BattlEye**: the way is a second engine, x86-64 Proton under the Linux FEX. It needs
  a Linux user space inside the application, and corrections of FEX, written by us from the
  behaviour of Linux with tests of our own. Corrections that make the emulation *right* are
  welcome; those whose purpose is to *conceal* the emulator are not.
- **What the program sees of its container** (amendment of 2026-12-27, approved by the owner):
  Android mounts `/proc` with `hidepid=invisible`; an ordinary Linux container does not. The
  second engine shows `/proc/mounts` and `mountinfo` with the line of `/proc` alone without
  `hidepid=`, `gid=` and `subset=`, and every other line identical to the byte. That is the
  description of the container the program runs in, not another device and not a false answer:
  the emulator stays in the table and nothing else is hidden. [EAC-TEST.md](../EAC-TEST.md)
  says how it was measured.
- **ACE**: nothing to build until its publisher or a studio opens it to Wine. The way is to
  ask them.

## Consequences

- Online games with these anti-cheats do not work yet, and the application says so.
- The second engine costs memory and speed: it would only serve these games.
- It has to be tried with a test account, and with the agreement of the studio when possible:
  an emulated processor on Android is not a platform that any of them supports today.
  [EAC-TEST.md](../EAC-TEST.md) says how, with a product of our own instead of a game.

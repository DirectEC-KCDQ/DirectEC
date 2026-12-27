# Trying Easy Anti-Cheat for real

How to learn whether the genuine Easy Anti-Cheat (EAC) runs in DirectEC, without cheating
anybody and without risking the account of a player. The test itself has not been run yet; what was
seen on the way is at the end.

## Why not with an emulator of EAC

Two projects were proposed for this test and read on GitHub, on 2026-12-23. Neither was
downloaded or run.

- [EasyAntiCheat-Emulator](https://github.com/CamxxCore/EasyAntiCheat-Emulator) replaces the
  library of EAC by a false one. A game that starts with it says nothing about EAC, which is
  no longer there: the test would pass and mean nothing. It is also what
  [ADR 6](adr/0006-anti-cheats-run-untouched-or-not-at-all.md) excludes.
- [gmh5225/EAC](https://github.com/gmh5225/EAC) holds reverse engineering of EAC and a copy
  of the SDK of Epic, without a licence. Nothing can be taken from it.

## What Epic says

From [Using the Anti-Cheat Interfaces](https://dev.epicgames.com/docs/game-services/anti-cheat/using-anti-cheat),
read on 2026-12-23:

- "Anti-Cheat Client does not support the following platforms: Linux ARM64 or virtual
  machines (VM)." Android is not supported either.
- A studio chooses the module of each system (Windows, Linux or macOS) in the developer portal.
- The module is fetched at each start by `start_protected_game.exe`.

So a success would be a technical fact, not a support promised by Epic, and it could stop
with any update of the module.

## The test

A product of our own, whose only player is us:

1. The owner of DirectEC opens an account in the developer portal of Epic and accepts its
   terms. Nobody else can do it for them. They create a product for this test.
2. In *Game Services > Anti-Cheat*, a module is activated for Windows and for Linux.
3. A small program of ours, `eac-check.exe`, is linked with the official SDK and started by
   `start_protected_game.exe`. It opens a protected session, client and server in the same
   program, and prints each answer of the SDK.
4. The SDK, the keys and the identifiers of the product stay out of this repository.

The same files then run on three machines:

| Machine | What it proves |
|---|---|
| Windows, x86-64 | the program and the product are right |
| Linux, x86-64, official Proton | the module of Linux is enabled |
| ARM64, x86-64 Proton under the Linux FEX | what DirectEC could do |

A failure on the third line only means something if the first two pass.

## What counts as a success

- The bootstrapper ends without an error, and its log names the module of Linux.
- `EOS_AntiCheatClient_BeginSession` returns `EOS_Success`.
- The server side reaches the status `EOS_ACCCAS_RemoteAuthComplete` for the client.
- No integrity violation is reported during 30 minutes, then the session ends normally.

The test stops at the verdict of EAC. If it refuses, the refusal is written here with its
code, and nothing is done to hide what it saw.

## What is missing

- The account and the product, which only the owner can create.
- The second engine: x86-64 Proton and FEX for Linux inside the application (ADR 6). The
  engine of today is made of ARM64 programs and cannot load the module of Linux.

## What was seen on 2026-12-27

On a Redmagic 11 Pro, Android 16, kernel 6.12, with the second engine and no account of any player.

- The starter of EAC that comes with Rocket League, signed by EasyAntiCheat Oy, was run alone. It first
  froze: FEX did not hold the locks of its disk cache while a process copied itself, and the copy could wait
  for ever. A program made for this shows 4 frozen copies out of 800 before the correction, and none out of
  1200 since. This correction of FEX for Linux is not in the repository yet, nor in version 3.1.1, where the
  starter may still freeze.
- It then says « Failed to initialize Wine helper buffer » and stops. It asks for memory at ten fixed
  addresses, from `0x700100000000` to `0x700a00000000`. The kernel of this phone gives 39 bits of addresses to a
  program, up to `0x7fffffffff`. FEX would have to answer for the addresses beyond. Since version 3.1.3, the FEX
  of the second engine does: a program of ours maps, reads, writes, executes and unmaps that memory, and the
  message no longer appears.
- Android shows `/proc` to applications with `hidepid=invisible`, and
  [another project](https://github.com/Droid-Deck/DroidDeck/pull/3641) reports that EAC refuses this with its
  error 261. That project shows EAC a list of mounts without this word. On 2026-12-27, the owner of DirectEC
  approved the same view for the second engine, in a planning session: `/proc/mounts`, `/proc/self/mounts`,
  `/proc/<pid>/mounts` and the matching `mountinfo` show the line of `/proc` without `hidepid=`, `gid=` and
  `subset=`, and every other line identical to the byte. That is what an ordinary Linux container shows: these
  options belong to the way Android mounts `/proc` on the phone, not to the environment of the program. FEX
  still appears in the table, other users' processes stay invisible, and nothing else is removed. A program of
  ours under the second engine reads as many lines as on the phone in each file, and only the `/proc` line
  differs. [ADR 6](adr/0006-anti-cheats-run-untouched-or-not-at-all.md) records this boundary. The wall itself
  has not been reached yet.
- The official bridge of BattlEye for Proton loads, and offers its two functions. None was called. No game with
  BattlEye was started, and no server was reached.
- The FEX for Linux of the second engine now carries the fidelity series of
  [StonkGuy/FEX](https://github.com/StonkGuy/FEX), branch `eac-2612` (MIT, on FEX-2612.1): emulated ptrace, signals,
  seccomp and `/proc` for the anti-cheats. It was merged on 2026-12-27 and built for Android; a copy of a process
  still finishes its 400 copies. With it and the memory above 39 bits, the starter goes past its first error:
  Wine runs its boot, `services.exe`, `explorer.exe` and many libraries; it then stops on a read at address zero
  in the memory above, from the thread 0034 (`services.exe`, `0xC0000005`), which is being looked at.

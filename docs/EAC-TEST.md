# Trying Easy Anti-Cheat for real

How to learn whether the genuine Easy Anti-Cheat (EAC) runs in DirectEC, without cheating
anybody and without risking the account of a player. Nothing here has been run yet.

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

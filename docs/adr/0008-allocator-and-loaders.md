# 8. The allocator of Android, and nothing built for glibc

Date: 2026-12-23. Status: accepted.

## Context

A list of ideas for native code on Android without root was proposed: emulated TLS, mimalloc
through `rs-auto-alloc`, `yield` in spin loops, full LTO with `panic = "abort"`, Zig on Bionic,
[Husk](https://github.com/xishanp/Husk) in the place of PRoot, and the telemetry of
[ShizuBoost](https://github.com/princessbublgum03-alt/ShizuBoost) through Shizuku.

## Decision

- **LTO and abort**: already in the release profile.
- **Emulated TLS**: already what Rust does for Android. Nothing to set.
- **Allocator**: that of Android stays. `rs-auto-alloc` keeps it too on Android ARM64: its
  figure of 1.28 is for Linux on 32-bit ARM. mimalloc 3.7.3 alone was measured on Android 16
  ARM64 (server): 1 million small blocks take 16 ms rather than 55, and JSON twice as little.
  But the layer inside the game allocates once per image, and the application fewer than ten
  times: less than a microsecond out of the 8,333 of an image at 120 Hz. This is not worth
  the checks that the allocator of Android makes against damaged memory.
- **Spin loops**: DirectEC has none outside of its tests. Threads wait on the system.
- **Zig**: no library of DirectEC is in Zig so far. To be looked at again with Cores64.
- **Husk and PRoot**: not needed. Wine and its libraries are built for Bionic, so no program
  for glibc runs, and nothing slows down system calls.
- **Shizuku**: not used. The modes, the thermal headroom and the performance hints that
  Android opens to games are enough for now. If it comes, it will be optional, asked for by
  the player, and its figures will stay on the phone (ADR 4). ShizuBoost states no license:
  none of its code can be taken.

## Consequences

- To be measured again if a part of DirectEC starts to allocate for each draw of a game.
- The allocations of the game are not concerned: they are those of Wine.

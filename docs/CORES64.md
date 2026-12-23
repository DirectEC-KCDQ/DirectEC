# Cores64: what it must do to be accepted

Cores64 translates x86 and x86-64 programs to ARM64, in Rust and Zig. It is **not started**:
until it meets everything below, games are translated by FEX or Box64.

Set by the owner of the project on 2026-12-22. None of these may be lowered, and a test that
is skipped counts as failed.

| | Criterion | Measured against |
|---|---|---|
| 1a | 2,388 of the `.asm` tests of FEX pass | the `unittests/ASM` suite of FEX, at a pinned commit |
| 1b | 4,500 of 4,500 smoke tests of `difffuzz` pass | Rosetta 2 |
| 2 | Self-modifying code on checked pages with a single region is faster | the DLLs of `Fex-20260103` |
| 3 | More than 20,000 functions are loaded from the cache in 29 ms | 339 ms without the cache |

How each figure is obtained:

- on the reference phone (Redmagic 11 Pro), same clocks and same program for both sides, at
  least 10 runs, with the median and the spread;
- the raw output is kept next to the result, with the commit of both translators.

## To settle before the work starts

- 1a: how many tests the pinned suite has in all, so that the ones out of the 2,388 are named
  one by one with their reason.
- 1b: where `difffuzz` comes from, its licence, and how its expected results were recorded on
  Rosetta 2. Rosetta 2 itself only runs on Apple computers.

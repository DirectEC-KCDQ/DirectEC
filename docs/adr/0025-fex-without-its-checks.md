# 25. FEX without its checks starts the games that decrypt themselves

Date: 2026-12-26. Status: accepted.

## Context

`FEX_SMCCHECKS=none` tells FEX not to look for code that changes. The owner uses it for speed, and it
stays. With it, Black Myth: Wukong showed nothing in four starts of nine on a Redmagic 11 Pro.

The memory of a session that stayed black gave the cause. The game holds pieces that decrypt their next
instructions, then run them. FEX translated what follows before it was decrypted. The key differs at each
start: when the encrypted bytes looked like valid code, the game ran them and its main thread ended.
A program made after these pieces failed in seven starts of eight with `none`, never with the other two
settings. It was the same with the nightly of 3 January 2026, which the owner takes as an example.

This nightly was compared with FEX 2612 on the phone, for 26 kinds of code. FEX 2612 was faster or
equal, but for new code (11 % slower), the system calls of 32-bit programs (30 %) and their indirect
calls (8 %).

## Decision

Five patches for `FEX 2612-Direct'EC`, none for a given game:

- **0005**: with `none`, a write just ahead of itself ends what is translated at once, and the place it
  writes to is validated each time it runs. The other settings do not change.
- **0004**: a 64-bit program no longer waits for itself for ever once a validated piece changed.
- **0006**: the allocator of FEX keeps up to eight free pages of 64 KiB for each thread.
- **0007**: the flags of a 32-bit program are loaded eight at a time around its system calls.
- **0008**: the instruction that pauses a thread leaves the usual path of each block.

The component keeps its name, as the owner asked. The number of its disk cache changes: code is
translated once more, with the faster calls.

## Consequences

Measured on the phone against the nightly, with `none`, best of ten runs:

| | 64 bits | 32 bits |
|---|---|---|
| calls | 24 % faster | 4 % faster |
| indirect calls | 15 % faster | equal |
| translation of new code | 4 % faster | 2 % slower |
| system calls | 2 % faster | 20 % slower, 30 % before |
| 80-bit floating point | 21 % faster | 19 % faster |

- The player started Black Myth: Wukong from Steam and from Steam OS with `none`: it works.
- The program above starts eight times of eight in each of its shapes, in both sizes, alone or in four
  threads.
- About 9,400 pauses of a running thread gave the exact place and registers. Moving a thread while it is
  paused was not seen: that part of the test ran out of time.
- What a 32-bit system call still costs is the state that Windows may read during a pause. It stays.
- With `none`, some writes to code are still not seen: 128 bytes or more after the end of their own
  instruction, before it, through a register, or, in a 32-bit library, to an address that Windows relocates.
- Code that was first reached by another path, before the write to it was ever seen, is not validated. It
  only matters if its content then changes from one time to the next.
- The phone has a file built on the computer of the owner. The catalogue still names the former one: the
  new one is hosted with the next version, under another file name, as a hosted file never changes.

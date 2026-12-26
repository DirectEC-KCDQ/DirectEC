# 24. Every program of a session is laid out alike

Date: 2026-12-26. Status: accepted.

## Context

On Windows, a library of the system is at the same address in every program, and some rely on it. Steam
starts its overlay in each program by having it call `LoadLibraryW` where Steam has it itself. The
sandboxes of browsers, which many games carry, do the same.

The server of Wine gives each library one address for the whole session, right under `0x7000000000`.
Android places its own libraries at random, sometimes right there. Those of Windows then went elsewhere
in that program, which fell at the address of `LoadLibraryW`, half a second after its start. On a Redmagic
11 Pro, that place was taken, or less than 1 GB from being so, in 72 of 400 starts. A game started again
after such a fall worked, or not.

## Decision

- DirectEC asks Linux for a layout that is not random (`ADDR_NO_RANDOMIZE`) for the programs of Wine that
  it starts. Those that they start inherit it. It is asked by a thread that ends right after: the
  application keeps its own. So does the preparation of the shaders, which runs no program of Windows.
- With it, the place was free in 400 starts of 400.

## Consequences

- The addresses of the libraries of Android no longer change from one start of a game to the next, which
  an attack from inside a game could use. Those of Windows were already the same in every session.
- Two falls of the same game can be compared address by address.

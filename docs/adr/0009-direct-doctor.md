# 9. Direct'Doctor: a doctor without a network, a model or a compiler

Date: 2026-12-23. Status: accepted.

## Context

Beginners need to know why a game fails, and to have it repaired. The owner asked for a light
agent that works offline, reads the logs, applies the fix, and remembers: retrieval over a
knowledge base, a memory, a semantic cache, 10 MB at most. It is started from its own menu,
and never during a game.

## Decision

- **No language model.** One that fits in a phone takes hundreds of megabytes, is slow beside
  a game, and invents. The crate `direct-doctor` searches a base of cases written by hand
  (`knowledge.json`), whose signs are messages found in the sources of Wine, DXVK and
  VKD3D-Proton. BM25 finds the cases that look like the log when no sign is known.
- **It says what it does not know.** A cause is seen in the log, likely, or possible. The lines
  that prove it are shown.
- **One treatment at a time**, the lightest first, those that worked on this phone before the
  others, those that failed for this game last. A new GPU, driver or system forgets the
  failures.
- **Nothing is compiled on the phone.** That would need a toolchain of several gigabytes. A
  "corrected version" is another version of the catalogue, with its SHA-256. It is the only
  thing that needs a network.
- **Files of the game are set aside, never edited nor deleted**: only graphics libraries that a
  mod left beside the executable. Never in a game with an anti-cheat, or in a folder that
  cannot be read whole (ADR 6). The application asks first, advises a copy of the saves, and
  makes one.
- **Everything can be undone.** What is needed for it is kept outside of the memory, so that
  neither the limit of 10 MB nor the clearing of the caches loses it.
- **Never during a game.** The session holds a lock that the core checks: `game-running`. The
  application stops the doctor before it starts a game. The side bar does not know it.
- **Nothing leaves the phone** (ADR 4), not even the memory.

## Consequences

- An unknown failure gets general treatments only. A new case takes a new version of DirectEC.
- Only the last session has a log: another game is examined from what the player sees.
- The news left the navigation: they are in « Paramètres ».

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
  mod left beside the executable. Never in a game with an anti-cheat, in a folder that
  cannot be read whole, or when only a part of the game was given (ADR 6). When the store has
  written the file again since, both stay. The application asks first, advises a copy of the saves, and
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

## Graded on real failures (2.8.0, 2026-12-26)

Its cases were first written from the sources of Wine. They were then checked against what Wine
really writes: small Windows programs, made on the spot, failed in 26 ways in Wine 10 with DXVK and
VKD3D-Proton, under the names and in the folders of random games. The right answer was known before
each start.

| Cases | Before | After |
|---|---|---|
| 2,000, the first ones | 1,587 | |
| 10,000, used to correct it | | 9,993 |
| 2,000 others, never seen before | | 2,000 |

No game that worked was ever said to be ill (1,003 out of 1,003). The seven mistakes are games that
need a library of DLSS or of virtual reality: most games look for them and do without, so it does not
accuse them.

What this does not prove: the programs are small ones, on a computer, with Wine and not Proton, and
without FEX nor the driver of a phone. A failure of another kind stays unknown to it. The two failures
of Cyberpunk 2077 that were read on the phone that day are answered right.

What changed:

- The end of a session tells more: whether the game had shown something, and whether the player
  closed it. What happens after the player closes a game is not a failure.
- A library that is missing is only accused when the game ended just after, and nothing else explains
  it. Those that games look for without needing them are listed in `knowledge.json` (`optional`).
- A game that lasted is only said to be well if it also ended well.
- New causes: only a part of the game was given, the program is missing or cut, a function that Wine
  lacks, a former session that is still open, the translator of the processor that does not load.

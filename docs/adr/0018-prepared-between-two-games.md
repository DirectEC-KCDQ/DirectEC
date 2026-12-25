# 18. Prepared between two games

Date: 2026-12-25. Status: accepted.

## Context

Translating the code of a game and compiling its shaders held its start for up to two minutes, and
skipping one also skipped the other.

## Decision

- Both are done after a game, for the next one, in a service that Android shows and that the player
  may stop. A start waits ten seconds at most for its shaders, and no longer for the translation
  of the code.
- Shaders are compiled by as many threads as the memory allows, 2 GB for each.
- A game that falls within a minute is started once more, seen by Windows as another graphics card:
  one of AMD on an Adreno, one of Intel elsewhere. What worked is kept for the game. A game with an
  anti-cheat is never started again this way.
- Games of DirectX 9 and older start in « Borderless Gaming ».

## Consequences

- The first start of a new game still has nothing prepared.

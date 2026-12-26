# 18. Prepared between two games

Date: 2026-12-25. Status: accepted.

## Context

Translating the code of a game and compiling its shaders held its start for up to two minutes, and
skipping one also skipped the other.

## Decision

- Shaders are compiled after a game, for the next one, in a service that Android shows and that the
  player may stop. A start waits ten seconds at most for them.
- Shaders are compiled by as many threads as the memory allows, 2 GB for each.
- A game that falls within a minute is started once more, seen by Windows as another graphics card:
  one of AMD on an Adreno, one of Intel elsewhere. What worked is kept for the game. A game with an
  anti-cheat is never started again this way.
- The code that FEX prepares is an experiment of FEX, and no game uses it any more (2026-12-26). On the
  phone, every start of Black Myth: Wukong with this code ended within a second, in 2.7.2 as in 2.7.4,
  and the option of one game could not be told from a fault of DirectEC. The option is gone, and what
  players had chosen is ignored. FEX keeps its usual cache.
- Games of DirectX 9 and older start in « Borderless Gaming ».

## Consequences

- The first start of a new game still has nothing prepared.

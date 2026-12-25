# 17. Images followed by the neural processor

Date: 2026-12-25. Status: accepted.

## Context

To draw an image between two others, Opti'FrameGen has to know what moved. This search took most of
its time on the graphics processor, which a game needs entirely.

## Decision

- The search runs on the Hexagon of Qualcomm, through the library of the phone. No model is used:
  every displacement of a block is tried, at three scales, and the smallest difference wins.
- It runs aside, on the two last images, while the game draws the next one. What moved goes on
  moving: its motions are where the graphics processor starts from.
- The game never waits for it. When it is late, busy or lost, the graphics processor does the whole
  search as before.
- « Éco », « Équilibré » and « Netteté » follow the images at 20, 60 and 80 % of the largest size.
  Their pipelines are ready from the start; the neural processor builds its search for the size
  in use, and changing one costs nothing to the game.
- « × 2 » is where Opti'FrameGen starts, on every phone: without such a processor, the graphics
  processor does the search. Only « × 3 », which draws two images for each one of the game, needs
  it, and is greyed without it (2.7.4).

## Consequences

- Only the processors of Qualcomm are used. Those of MediaTek and Samsung are not supported.
- Texts and sharp edges stay the work of the graphics processor.

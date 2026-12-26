# 22. Generated images never slow a game down

Date: 2026-12-26. Status: accepted.

## Context

A game without limit does not wait for the screen, except when images were generated between its own:
it then followed the refreshes. On a screen held at 60 Hz, a game at 120 images per second fell to 60 and
nothing was generated; one at 45 fell to 30. The player who asked for more images got fewer.

Opti'FrameGen 4.1, measured on the same phone and the same scene, goes from 119 to 239 images per second
when it is switched on: the game keeps its speed, and each of its images gets another one.

## Decision

- **The same rule with and without generated images.** A game waits for the screen only if it asked
  for it, or if the screen can show all that the player wants, generated images included.
- **Every image has a moment.** The generated ones and that of the game are spread over the time the
  game takes for one (`Pacer::spread`). The loader hands them over at once and the game goes on.
- **The compositor chooses.** At each refresh it shows the newest image whose moment has come, and
  gives the older ones back at once (`set_free`, version 5 of the protocol).
- **The advice given to Android** about the speed of the processors no longer counts generated images
  as time that the game may take.
- The counter tells all the images made, as it does for a game without generated images.
- **No game is told.** Switching generated images on, changing their number or switching them off never
  makes a game replace its swapchain: they are made and ended beside its own images, from the next one
  on. Before, the game was told that its swapchain was out of date, and made it again for nothing. The
  images of every game are made to be read from the start. The controller that Black Myth: Wukong no
  longer heard was first put down to this: it had another cause (ADR 23).
- **The fences of the display are awaited apart from the semaphores of the game**, in a submission of
  their own just before. WN-Turnip 1.19 reads a null address when one submission waits for both.

## Consequences

- The image of the game is shown half an image later with « × 2 », two thirds with « × 3 »: it waits
  for those before it, as in any interpolation.
- A screen shows no more images than its refresh rate. Held at 60 Hz, it shows 60, whatever the
  counter tells: 120 or 144 Hz are chosen in the settings of the phone.
- The graphics processor works for images that a slow screen may not show, as in version 4.1.
- With a limit that the screen can show, nothing changes: images follow the refreshes.

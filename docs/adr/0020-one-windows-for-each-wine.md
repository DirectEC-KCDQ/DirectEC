# 20. One Windows for each Wine, and what each game adds to it

Date: 2026-12-26. Status: accepted.

## Context

Each game had its own Windows. New ones copied that of the first game, with links to the files of
Wine, but nothing kept it as it was. Windows started again in a game whenever the player chose
another Wine, and what the former Wine had left stayed there.

## Decision

- **Base.** Windows starts once for each build of Wine and each Mono, in a workshop away from the
  games. A build has one version and one ABI, so has its base. It is sealed: its files and folders
  can only be read.
- **What a game adds.** The folder of a game has links to the base and to the package of Wine, its
  own files, and its own registry. Wine gives a program its own copy of a file before it changes it
  (`sharesFiles`).
- **The stack comes at each start.** Translator, DXVK, VKD3D-Proton and modules are placed over the
  base when the game starts, from what the player chose for this game.
- **Another Wine.** The links and the files of the former one leave, those of the new one come. The
  registry is compared with the former base: what the game wrote or removed is done again over the
  new one. Windows does not start again.
- The Windows of older versions of DirectEC becomes a base, and their games go over it at their next
  start.
- A base is removed when its Wine is gone, or knows another Mono, and no game uses it.

## Consequences

- The first game with a Wine waits for Windows, the next ones do not, even those that come from
  another Wine.
- A game takes as much storage as in 2.7.3, 1.3 MB before its own files: the links were there.
- A Wine without `sharesFiles` would write through the links: its games get copies of the base, and
  save no storage.
- When the former base is gone, nobody knows who wrote what: the new Windows wins in `system.reg`,
  the game in `user.reg`, and nothing the game added is lost.
- A Windows whose registry was not written is not kept: the game starts with one of its own, and the
  next start tries again.

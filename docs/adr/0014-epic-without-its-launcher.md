# 14. The games of Epic without its launcher

Date: 2026-12-24. Status: accepted.

## Context

The official launcher of Epic Games installs and opens under Wine, but it is a second system to
keep alive on a phone: 265 MB, pages drawn by a browser, a sign-in of its own and services that
stay in memory next to the game. Its installation failed on the phone of the owner.

## Decision

- DirectEC signs in on the page of Epic itself, shown inside the application. It only reads the
  code this page ends on, and never sees the password.
- What the code gives is an authorization, encrypted with the key of the phone. Epic replaces it at
  each renewal: one place renews it, and writes it before anything else is asked.
- `epic-network` reads the library, installs, updates, repairs and removes the games. Every file is
  checked with the sum given by Epic.
- A game is started as any other program, in a Windows of its own, with the words the launcher
  would have given it: a code that is good once and asked at the last moment.
- Without network, a game that Epic declares playable alone starts without this code.
- The official launcher remains, as an option, for what follows.

## Consequences

- The protocol is not a public interface of Epic: it may change.
- The identifier used is the one of the launcher, known publicly.
- The saves in the cloud of Epic are only synchronized by the official launcher. DirectEC keeps its
  own copies.
- A game that the launcher of its publisher installs cannot be installed this way.
- Google refuses to sign in inside another application. The page of Epic offers other ways.
- No protection is touched: a game that refuses to start without its launcher still refuses.

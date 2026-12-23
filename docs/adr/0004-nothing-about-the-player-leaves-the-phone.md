# 4. Nothing about the player leaves the phone

Date: 2026-12-22. Status: accepted.

## Context

Applications of this kind often ship analytics, push messages, accounts and crash
reports. Some also wrote Steam tokens (`steamToken`, `refreshToken`, `accessToken`) in
the logs their users then shared. `DirectEC.md` allowed an optional telemetry, off by
default.

## Decision

- There is no telemetry at all, not even an optional one, no account, no crash report
  and no advertising. This replaces the optional telemetry of `DirectEC.md`.
- DirectEC connects only for something the player asked for: to download a component,
  to look at the news, to install Steam. Everything else works offline. One exception, that
  « Mises à jour » can turn off: when it opens, it reads the public list of versions and
  components, which receives nothing about the player.
- Covers are looked for on the phone first. The public pages of the Steam store can
  complete them, but they receive the name of the game: the player is asked once, and
  nothing is sent before a yes. Only a game of exactly the same name is accepted.
- News come from a static public API without an account, asked at most 50 times per
  hour. See [docs/API.md](../API.md).
- The log loses its secrets in one place, `direct_debug::Capture::push`, before a line
  is kept in memory or on disk. What cannot be recognised for sure is hidden too.
- Steam credentials are only ever typed in the Steam client. DirectEC neither asks for
  them nor reads its tokens. The files that hold them are read for the state of the
  games only, and nothing else of them is kept.

- `ACCESS_NETWORK_STATE` is used to read the servers of names of the network, given to the
  games that ask Windows for them. It is neither shown nor kept.

`tools/check_apk.py`, run by VERIFY, refuses an APK that contains a known tracker or asks
for a permission missing from its list.

## Consequences

- A bug on a phone is only known when a player reports it. The log can be exported and
  shared safely.
- A value may be hidden from the log although it was harmless.
- Without an answer of the API, the application says that the news are not available, and
  keeps working.

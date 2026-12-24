# 12. The library and the downloads of Steam without its client

Date: 2026-12-24. Status: accepted. Decision 13 replaces it for the start of a game.

## Context

The Windows client of Steam was the only way to see a library and to install a game. It has to start under Wine for
that: slow to open, made for a mouse, and its downloads stop with it.

## Decision

- DirectEC speaks to the servers of Steam itself, in Rust (`steam-network`), for four things only: signing in, the list
  of the games, their files, and the files of the official client. Everything else stays with that client: starting the
  games, their protections, the saves in the cloud, the friends, Big Picture.
- The player signs in with the application of Steam or with a password. The password is encrypted with the key Steam gives
  for it and forgotten. What is kept is a token, which the player can revoke from any device.
- The token stays on the phone, encrypted by the application. The core receives it with a request, and its type shows nothing
  in a log. It is only sent to Valve.
- The player signs in once: before the official client starts, the core adds the token to `local.vdf`, where that client keeps
  its own, in the form Windows would have encrypted for it. A sign-in it already has is newer and stays. What it keeps is never
  read. Leaving the account in DirectEC removes it there too.
- Steam gives the keys of what the account owns, and nothing else. Nothing here goes around that, nor around a protection.
- A game is written where the official client looks for it, with the description it expects.
- The files of the official client come from the servers of Valve, checked against the sums Valve publishes. They are
  neither in the application nor in our repositories.
- `content` downloads for every store: pieces checked one by one, resumed after a cut, repaired.

## Consequences

- Under Wine that encryption relies on nothing secret: what protects the file of the client is the private folder of DirectEC,
  as for everything the client writes by itself.
- These messages are not a public interface of Valve. They may change, and the official client remains the way that works
  without them.
- The definitions of the messages come from public sources: `steamroom` (MIT or Apache-2.0) and `steam-vent` (MIT) were read
  for the names, the numbers and the order of the exchanges. Their code is not used.
- Encryption relies on `rustls` with `aws-lc`, a library written in C and compiled with the application.

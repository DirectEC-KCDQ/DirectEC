# 13. The games of Steam start without its windows

Date: 2026-12-24. Status: accepted. Replaces, for the start of a game, what decision 12 leaves to the official client.

## Context

The windows of the official client are web pages. Under Wine they are slow to open, sometimes black, and ask for a sign-in
of their own. The player who touches « Jouer » wants the game.

## Decision

- A small Windows program, `steam-agent`, loads the library of the official client, `steamclient64.dll`, unmodified and
  downloaded by the phone from Valve. It signs in with the player's own token, asks that library to start the game, and waits
  for its end. Whether the account may play it is decided by Valve, and the protections of the game run as they are.
- It reads its request in a file of the private folder of the application, which it deletes at once. If it is stopped before
  that, DirectEC deletes the file at the end of the session, or when it opens again. The token is in no command line and in no log.
- The functions of the library are found by their names, in the library itself, and their objects by the name of their class.
  A version where one of them is missing is refused before the player is signed in: the official client then opens as before.
  The few calls that lead to these objects rely on the version of the interface that Valve gives. A client that kept that
  version and changed the order of its functions would not be noticed there: it is the risk that remains.
- A refused sign-in is not tried again, and is not sent to the official client either: an account is not worth a second refusal.
- The saves of the cloud come before the game and leave after it. When those of the phone changed too, the player
  chooses, with both dates, and nothing is touched until then. When those of the cloud could not come, the game starts with
  those of the phone and nothing is sent at the end: the next start brings them, or asks.
- The overlay of Steam and its layouts of controllers stay out of a game started this way: without the windows of Steam
  nobody could use them, and they kept the controller for themselves. The choices of the player are put back after the game.
- Without network, or if the player asks for it, the library signs in offline. It only knows a game that it started once with
  a network. The saves wait for the next start with one.
- Big Picture and the windows of Steam remain those of the official client, with its layouts of controllers.
  Both never run together.

## Consequences

- These functions are not a public interface of Valve, and may change with any version of the client. The program is written
  so that a change closes this way instead of misusing it.
- The order and the types of the functions come from OpenSteamworks (MIT) and from reading the library itself, for
  interoperability. No code of Valve is in the application nor in our repositories.
- `SteamAgent.exe`, found in other applications, is neither signed nor made by Valve: it is not used.
- A game that needs the layouts of controllers of Steam has to be started from Big Picture.

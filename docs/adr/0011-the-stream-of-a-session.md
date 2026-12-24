# 11. The stream of a session

Date: 2026-12-24. Status: accepted.

## Context

Measuring a game took five tools of a computer at once: a film of the screen, the touches, the
threads, the clocks and the log. Their times did not compare, each of them disturbed the game,
and everything was lost when the wireless connection broke. The owner asked for one complete
stream, in Rust, that the application never shows, for those who opened the options for
developers of Android.

## Decision

- **One file, several writers.** The crate `flux` writes lines of JSON at the end of
  `logs/flux/<start>.jsonl`. The session, the compositor, the log and the part of DirectEC inside of
  the game all add to it, with the same clock. The game finds the file through `DIRECTEC_FLUX`.
- **The game never waits.** A line goes to a thread of low priority, which writes every 50 ms. Lines
  that would not fit are counted, and the count is written.
- **What is in it**: touches, keys and controllers, as the phone gives them: a button of the screen is a
  touch, and what the on-screen keyboard writes is never told; phases of the session and its settings; each image,
  with the time spent by the game and by the graphics processor, and when it was seen; calls to the
  driver that may wait, with their number and their time; shaders compiled; decisions of DirectEC
  Cores; every thread at work, with its processor; clocks, heat, memory; the log of Windows.
- **It only exists while the options for developers are open** when a game starts. Otherwise nothing is
  written, and the game calls its driver directly. The interface says nothing of it.
- **Only a computer connected to the phone reads it.** `FluxProvider` asks for the permission `DUMP`, that
  Android gives to its shell and to no application. It gives the streams and nothing else.
  `tools/flux.py` follows them, and goes on where it was after a connection broke.
- **Secrets stay out.** The log and the settings go through the same filter as the exported log. A
  key that writes is told without saying which: it may be part of a password.
- **The published application is not debuggable.** It is `profileable` from the shell, which lets the tools
  of Android measure it without opening its files.

## Consequences

- Nothing leaves the phone by itself, as ADR 4 asks. Who opens the options for developers and
  connects a computer can read what their games did.
- The last 50 ms before a crash may be missing.
- Four sessions are kept, 64 MB each at most. A longer one stops being written, and goes on.

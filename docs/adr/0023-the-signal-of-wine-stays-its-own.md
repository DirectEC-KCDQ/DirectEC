# 23. The signal of Wine stays its own

Date: 2026-12-26. Status: accepted.

## Context

The server of Wine speaks to the threads of a program with `SIGUSR1`: a read that ends, a thread to
suspend. The handler of a signal belongs to the whole process.

Android has no `pthread_cancel`. The library of the neural processor of Qualcomm ends its own threads
with `SIGUSR1`, and installs a handler that ends whichever thread receives it. From then on, the next
message of the server ended the thread of the game that it was for. Android had lost the thread, Windows
believed it alive, and nothing was written anywhere.

Opti'FrameGen opens this library since 2.7.3. The thread of XInput fell first, as each movement of the
controller is such a message: the side bar still answered, the game no longer did. When the main thread
of a game received one, the game stopped for good.

## Decision

- The library loaded first in every program of Wine replaces `sigaction` and `pthread_kill`. The first
  handler of `SIGUSR1` is that of Wine, and stays. Whoever asks for the signal later gets another one,
  number 64, for its handler and for what it sends to its own threads. It does not know it. Nothing is
  sent that way before its handler is in place, nor after it gave it back.
- Nothing is done when a signal arrives: Wine receives its own as before, at no cost.
- The rule names no library. The next one that does the same is already covered.

## Consequences

- Only `pthread_kill` is followed. A library that sends the signal to its threads with `kill`, `raise`,
  `sigqueue` or a system call of its own would not be covered. That of Qualcomm only uses `pthread_kill` for it.
- Wine never sends this signal from inside a program: its server does, from its own process. A Wine that
  did would have its message sent to the library.
- Measured on a Redmagic 11 Pro: Wine keeps its handler, and the controller works in a game whose images
  are generated. That the library still ends its own threads is only tested on Linux, with the same calls.

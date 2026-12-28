# 7. Never root

Date: 2026-12-23. Status: accepted.

## Context

A hot phone slows itself down a lot and at once: a game falls from 45 images per second to 20.
A phone that plays while it charges brings its battery to 40 or 44 °C. With root, both could be
treated at the source, by choosing the frequencies of the chip and by stopping the charge. That
is what projects such as [Winlator NeuralScale](https://github.com/michaelisomer-cyber/Winlator-NeuralScale)
do. The owner of DirectEC decided: it must never need root, and never ask for it.

## Decision

- DirectEC contains no call to `su`, no optional function for rooted phones, and writes to
  nothing in `/sys` or `/proc` that Android does not leave open to any application.
- The heat is held by what the game asks of the phone. `SteadySpeed` gives up a little of the
  frame limit early, one step at a time, from the slope of `getThermalHeadroom`, and lets
  Opti'FrameGen make one image out of two when the game draws few. `HeatGuard` stays behind it.
- The battery is spared the same way, only while it is being filled, with minutes between two
  steps, since it warms and cools slowly.
- The side bar sends the player to the settings of the phone for a direct charge, which some
  makers offer. DirectEC cannot turn it on.
- No code of NeuralScale is copied: it is under GPL-3.0, and DirectEC was proprietary when this decision was recorded. See [current licensing](../../LICENSE.scope).

## Consequences

- Everything works on a phone as it was sold, with its bootloader locked.
- DirectEC cannot promise a temperature: with a powerful charger and a hot room, a battery may
  stay above 40 °C at the lowest step.
- The thresholds come from a simulation. They have to be measured on a phone.

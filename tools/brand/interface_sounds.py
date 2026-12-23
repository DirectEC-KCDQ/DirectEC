# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Makes the sounds of the menus, with the bell of the opening (see sound.py) in its key.

usage: interface_sounds.py <folder res/raw>

Everything is computed here: no recording of anybody. Needs numpy and ffmpeg.
"""
import subprocess, sys
from pathlib import Path
import numpy as np

SR = 44100
ROOT = 2113.6  # The note of the opening.
rng = np.random.default_rng(2026)


def smooth(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


def db(x):
    return 10 ** (x / 20)


def bell(freq, seconds, level, fading=1.0):
    t = np.arange(int(seconds * SR)) / SR
    k = np.sqrt(freq / ROOT) * fading
    partials = [(1, 0, 24, 0), (2.735, -9, 75, .7), (5.062, -22, 150, 1.9), (2.0, -34, 40, .3)]
    tone = sum(db(l - fade * k * t) * np.sin(2 * np.pi * freq * r * t + p) for r, l, fade, p in partials)
    return tone * smooth(t / .0016) * smooth((seconds - t) / .02) * db(level)


def knock(seconds, level, low):
    """A finger on wood: noise without its sharp part, over a short low note."""
    t = np.arange(int(seconds * SR)) / SR
    noise = np.convolve(rng.standard_normal(len(t)), np.hanning(24) / 12, "same") * np.exp(-t / .004)
    body = np.sin(2 * np.pi * low * t) * np.exp(-t / .012)
    return (noise * .5 + body) * smooth(t / .0008) * smooth((seconds - t) / .01) * db(level)


def together(length, *parts):
    out = np.zeros(int(length * SR))
    for start, sound in parts:
        at = int(start * SR)
        out[at:at + len(sound)] += sound[:len(out) - at]
    return out


SOUNDS = {
    # Heard at each step in the menus: short and low.
    "sound_move": together(.07, (0, knock(.06, -19, 620))),
    "sound_press": together(.12, (0, knock(.07, -13, 340)), (.002, bell(ROOT / 2, .11, -27, 3))),
    "sound_alert": together(.62, (0, bell(ROOT / 2, .5, -13)), (.12, bell(ROOT / 2 * 2 ** (-5 / 12), .5, -12))),
    "sound_done": together(1.1, *((.09 * i, bell(ROOT / 2 * 2 ** (n / 12), .8, -14)) for i, n in enumerate((0, 4, 7, 12)))),
}

if __name__ == "__main__":
    folder = Path(sys.argv[1])
    for name, sound in SOUNDS.items():
        peak = 20 * np.log10(np.abs(sound).max())
        assert peak < -1, f"{name} would be clipped: {peak:.1f} dB"
        command = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "1", "-i", "-",
                   "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "4",
                   str(folder / f"{name}.ogg")]  # fmt: skip
        subprocess.run(command, input=sound.astype(np.float32).tobytes(), check=True)
        print(f"{name}: {len(sound) / SR:.2f} s, peak {peak:.1f} dB, {(folder / f'{name}.ogg').stat().st_size} bytes")

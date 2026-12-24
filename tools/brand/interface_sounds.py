# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
import subprocess, sys
from pathlib import Path
import numpy as np

SR = 44100
ROOT = 2113.6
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


KEY = ((410, -7, 26), (930, 0, 20), (1680, -3, 15), (2570, -6, 11), (3820, -10, 8), (5450, -15, 6), (7600, -21, 5))


def strike(tune, contact, level):
    t = np.arange(int(.045 * SR)) / SR
    push = np.hanning(max(4, int(contact / 1000 * SR)))
    grain = np.convolve(rng.standard_normal(len(t)), push, "same") * np.exp(-t / .0012)
    push = push / push.sum()
    ring = sum(db(l) * np.exp(-6.9 * t / (ms / 1000)) * np.sin(2 * np.pi * f * tune * t) for f, l, ms in KEY)
    sound = np.convolve(ring, push)[:len(t)]
    sound = sound / np.abs(sound).max() + .22 * grain / np.abs(grain).max()
    return sound * smooth(t / .0003) * smooth((t[-1] - t) / .008) * db(level)


def key(tune, contact, level):
    return together(.075, (0, strike(tune, contact, level)), (.03, strike(tune * 1.32, contact * .8, level - 19)))


def together(length, *parts):
    out = np.zeros(int(length * SR))
    for start, sound in parts:
        at = int(start * SR)
        out[at:at + len(sound)] += sound[:len(out) - at]
    return out


SOUNDS = {
    "sound_move": key(1.12, .30, -15),
    "sound_touch": key(1.0, .38, -10),
    "sound_press": key(.80, .55, -8),
    "sound_alert": together(.62, (0, bell(ROOT / 2, .5, -13)), (.12, bell(ROOT / 2 * 2 ** (-5 / 12), .5, -12))),
    "sound_done": together(1.1, *((.09 * i, bell(ROOT / 2 * 2 ** (n / 12), .8, -14)) for i, n in enumerate((0, 4, 7, 12)))),
}

KEYS = ("sound_move", "sound_touch", "sound_press")

if __name__ == "__main__":
    folder = Path(sys.argv[1])
    for name, sound in SOUNDS.items():
        peak = 20 * np.log10(np.abs(sound).max())
        assert peak < -1, f"{name} would be clipped: {peak:.1f} dB"
        loud = np.nonzero(np.abs(sound) > np.abs(sound).max() / 100)[0][-1] / SR
        assert name not in KEYS or loud < .05, f"{name} lasts {loud:.3f} s"
        command = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "1", "-i", "-",
                   "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "4",
                   str(folder / f"{name}.ogg")]
        subprocess.run(command, input=sound.astype(np.float32).tobytes(), check=True)
        print(f"{name}: {len(sound) / SR:.2f} s, peak {peak:.1f} dB, {(folder / f'{name}.ogg').stat().st_size} bytes")

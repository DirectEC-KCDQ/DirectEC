# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
import subprocess, sys
from dataclasses import dataclass
from pathlib import Path
import numpy as np

SR = 48000
NOTE = 2113.6
ROOM = .055


@dataclass(frozen=True)
class Timbre:
    root: float
    attack: float
    drop: float
    fall: float
    partials: tuple
    room: float


TIMBRES = {
    "crystal": Timbre(NOTE / 2, .001, .08, .004, ((1, 0, 80), (2, -15, 60), (3.01, -20, 40), (5.4, -30, 22)), -15),
    "crossed": Timbre(NOTE / 4, .0015, .30, .006, ((1, 0, 85), (2, -24, 60), (4, -19, 42), (10, -36, 16)), -20),
}


def smooth(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


def db(x):
    return 10 ** (x / 20)


def play(timbre, semitones, level, length=1.0):
    hz = timbre.root * 2 ** (semitones / 12)
    seconds = .001 * max(ms for _, _, ms in timbre.partials) * length * 1.15 + .01
    t = np.arange(int(seconds * SR)) / SR
    phase = 2 * np.pi * hz * (t + timbre.drop * timbre.fall * (1 - np.exp(-t / timbre.fall)))
    tone = sum(db(l) * np.exp(-6.9 * t / (ms * length / 1000)) * np.sin(r * phase) for r, l, ms in timbre.partials)
    return tone * smooth(t / timbre.attack) * smooth((seconds - t) / .012) * db(level)


def together(timbre, notes):
    parts = [(start, play(timbre, *note)) for start, *note in notes]
    length = max(int(start * SR) + len(sound) for start, sound in parts)
    dry = np.zeros(length)
    for start, sound in parts:
        at = int(start * SR)
        dry[at:at + len(sound)] += sound
    size = int(.07 * SR)
    t = np.arange(size) / SR
    hz = np.fft.rfftfreq(size, 1 / SR)
    band = smooth((hz - 500) / 700) * smooth((6500 - hz) / 3000)
    rng = np.random.default_rng(7)
    ears = []
    for _ in range(2):
        room = np.fft.irfft(np.fft.rfft(rng.standard_normal(size)) * band, size)
        room *= np.exp(-6.9 * t / ROOM) * smooth(t / .004)
        room /= np.sqrt((room ** 2).sum())
        ear = np.convolve(dry, room)[:length + size // 2]
        ear *= smooth((len(ear) - np.arange(len(ear))) / (.02 * SR)) * db(timbre.room)
        ear[:length] += dry
        ears.append(ear)
    sound = np.stack(ears, 1)
    heard = np.abs(sound).max(1)
    end = np.nonzero(heard > heard.max() / 1000)[0][-1]
    return sound[:end] * smooth((end - np.arange(end)) / (.01 * SR))[:, None]


SOUNDS = {
    "move": [(0, 7, -13, .62)],
    "touch": [(0, 0, -9, .85)],
    "press": [(0, 0, -13, .55), (.042, 7, -8.5)],
    "back": [(0, 7, -13, .55), (.042, 0, -9.5)],
    "alert": [(0, 3, -9, 1.6), (.13, -2, -9, 2.2)],
    "done": [(0, 0, -11, 1.3), (.085, 7, -10, 1.5), (.17, 12, -8, 3.2)],
}

KEYS = ("move", "touch", "press", "back")

if __name__ == "__main__":
    folder = Path(sys.argv[1])
    for timbre, kind in ((timbre, kind) for timbre in TIMBRES for kind in SOUNDS):
        name = f"sound_{timbre}_{kind}"
        sound = together(TIMBRES[timbre], SOUNDS[kind])
        heard = np.abs(sound).max(1)
        peak = 20 * np.log10(heard.max())
        assert peak < -3, f"{name} would be clipped: {peak:.1f} dB"
        loud = np.nonzero(heard > heard.max() / 100)[0][-1] / SR
        assert kind not in KEYS or loud < .11, f"{name} lasts {loud:.3f} s"
        command = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-",
                   "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "10",
                   str(folder / f"{name}.ogg")]
        subprocess.run(command, input=sound.astype(np.float32).tobytes(), check=True)
        print(f"{name}: silent after {loud:.3f} s, peak {peak:.1f} dB, {(folder / f'{name}.ogg').stat().st_size} bytes")

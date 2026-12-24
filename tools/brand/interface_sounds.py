# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
import subprocess, sys
from dataclasses import dataclass
from pathlib import Path
import numpy as np
from scipy.signal import butter, firwin2, lfilter, resample_poly, sosfilt

SR = 96000
SECONDS = 1.1
SILENCE = -54


@dataclass(frozen=True)
class Timbre:
    seed: int
    scale: float
    partials: tuple
    attack: float
    round: float
    glide: tuple
    spread: float
    halo: tuple
    contact: tuple
    air: tuple
    room: tuple
    send: tuple
    tilt: tuple


TIMBRES = {
    "prism": Timbre(
        5592, 1.5, ((.5, -14, 80), (1, 0, 128), (2, -27.3, 70), (3, -26.7, 58.5), (5.02, -39.3, 28.3), (8.05, -49.8, 14.2)),
        4.1, 1.22, (14, .006), 2.0, (-16, 6, 14), (3270, 1.4, 5.7, -33.1), (4180, 8830, -51.4), (.62, 5310, 13), (-20, -15),
        ((90, 200, 900, 2400, 6000, 11000, 16000), (-40, -3.3, 0, -.8, -3.2, -8.3, -23.6)),
    ),
    "velvet": Timbre(
        6488, 1.0, ((.5, -10, 78), (1, 0, 96), (2, -20, 50), (3, -34, 26)),
        7.0, 1.45, (110, .009), 1.4, (-20, 5, 14), (1150, 1.8, 13, -23), (1500, 4200, -56), (.26, 2600, 6), (-17, -19),
        ((80, 130, 700, 2600, 6000, 12000), (-40, -2, 0, 0, -9, -30)),
    ),
}

C5 = 2113.6 / 4
BB4, D5, EB5, G5, C6 = (C5 * 2 ** (semitones / 12) for semitones in (-2, 2, 3, 7, 12))

LOUD = {
    "move1": -25.5, "move2": -25.5, "move3": -25.5, "move4": -25.5, "touch": -22, "press": -19, "back": -21,
    "tab_left": -22.5, "tab_right": -22.5, "open": -21, "close": -22.5, "on": -22, "off": -23, "alert": -18, "done": -17,
}
LASTING = ("alert", "done")


def db(x):
    return 10 ** (np.asarray(x, float) / 20)


def cents(x):
    return 2 ** (np.asarray(x, float) / 1200)


def ease(x):
    x = np.clip(x, 0, 1)
    return x * x * x * (x * (6 * x - 15) + 10)


def balance(x, hz, gain, taps=1025):
    h = firwin2(taps, [0, *hz, SR / 2], [db(gain[0]), *db(gain), db(gain[-1])], fs=SR)
    padded = np.concatenate([x, np.zeros((taps, 2))])
    n = len(padded) + taps
    y = np.fft.irfft(np.fft.rfft(padded, n, axis=0) * np.fft.rfft(h, n)[:, None], n, axis=0)
    return y[taps // 2 : taps // 2 + len(x)]


class Voice:
    def __init__(self, timbre, seed):
        self.timbre, self.rng, self.t = timbre, np.random.default_rng(timbre.seed + seed), np.arange(int(SECONDS * SR)) / SR

    def tone(self, note, length=1.0, soft=1.0, bright=0.0):
        f, t, rng, hz = self.timbre, self.t, self.rng, note * self.timbre.scale
        out = np.zeros((len(t), 2))
        warp = np.cumsum(cents(f.glide[0] * np.exp(-t / f.glide[1]))) / SR
        for i, (ratio, level, ms) in enumerate(f.partials):
            ms *= length * rng.uniform(.96, 1.04)
            level += bright * i + rng.uniform(-.7, .7) * (i > 0)
            life = .88 * np.exp(-6.9 * (t / (ms / 1000)) ** f.round) + .12 * np.exp(-6.9 * t / (ms * 2.8 / 1000))
            edge = ease(t / (f.attack * soft / 1000 / (1 + .22 * i)))
            for ear in (0, 1):
                off = f.spread * (1 if ear else -1) * (1 + .35 * i) * rng.uniform(.85, 1.15)
                phase = 0 if ratio <= 1 else rng.uniform(-1, 1) * np.pi * min(1, ratio / 6)
                out[:, ear] += db(level) * life * edge * np.sin(2 * np.pi * hz * ratio * cents(off) * warp + phase)
        level, apart, late = f.halo
        for ear in (0, 1):
            side = 1 if ear else -1
            life = ease((t - .004) / (late / 1000)) * np.exp(-6.9 * t / (f.partials[1][2] * length * 1.7 / 1000))
            for ratio, more in ((1, 0), (2, -13)):
                phase = np.pi * (.5 * side + rng.uniform(-.15, .15))
                out[:, ear] += db(level + more) * life * np.sin(2 * np.pi * hz * ratio * cents(apart * side) * warp + phase)
        return out

    def contact(self, level=0.0):
        hz, width, ms, gain = self.timbre.contact
        size = int(.03 * SR)
        t = np.arange(size) / SR
        out = np.zeros((len(self.t), 2))
        common = self.rng.standard_normal(size)
        band = butter(2, [hz / width, hz * width], "band", fs=SR, output="sos")
        for ear in (0, 1):
            x = sosfilt(band, .8 * common + .6 * self.rng.standard_normal(size))
            x *= ease(t / .0012) * np.exp(-6.9 * t / (ms / 1000))
            out[:size, ear] = x / np.abs(x).max() * db(gain + level)
        return out

    def air(self, rise, fall, level=0.0):
        low, high, gain = self.timbre.air
        out = np.zeros((len(self.t), 2))
        life = ease(self.t / rise) * np.exp(-6.9 * np.maximum(0, self.t - rise) / fall)
        band = butter(2, [low, high], "band", fs=SR, output="sos")
        for ear in (0, 1):
            x = sosfilt(band, self.rng.standard_normal(len(self.t) + 4096))[4096:]
            out[:, ear] = x / x.std() * life * db(gain + level)
        return out


def at(x, ms, level=0.0, pan=0.0, move=0.0):
    start = int(ms / 1000 * SR)
    y = np.zeros_like(x)
    y[start:] = x[: len(x) - start]
    angle = (np.clip(pan + move * ease(np.arange(len(x)) / SR / .12), -1, 1)[:, None] + 1) * np.pi / 4
    return y * np.concatenate([np.cos(angle), np.sin(angle)], 1) * np.sqrt(2) * db(level)


def walls():
    room, source, ears = np.array([5.2, 4.1, 2.8]), np.array([2.9, 2.7, 1.3]), []
    for ear in (-.09, .09):
        here, answers = np.array([2.6 + ear, 1.2, 1.25]), []
        for cell in np.ndindex(5, 5, 3):
            cell = np.array(cell) - (2, 2, 1)
            for flip in np.ndindex(2, 2, 2):
                hit = np.abs(2 * cell - flip).sum()
                if hit == 0:
                    continue
                far = np.linalg.norm(2 * cell * room + (1 - 2 * np.array(flip)) * source - here)
                answers.append((far / 343.0, .74**hit / far))
        ears.append(sorted(answers)[:44])
    return ears


WALLS = walls()


def space(x, timbre):
    seconds, high, before = timbre.room
    n, middle, side = len(x), x.mean(1), (x[:, 0] - x[:, 1]) / 2
    first, late = np.zeros((n, 2)), np.zeros((n, 2))
    for ear in (0, 1):
        for when, gain in WALLS[ear]:
            start = int((when - WALLS[0][0][0] + .003) * SR)
            first[start:, ear] += gain * (middle + (.5 if ear else -.5) * side)[: n - start]
    delays = np.array([1429, 1693, 1973, 2281, 2663, 3049, 3463, 3907])
    mix = np.ones((1, 1))
    for _ in range(3):
        mix = np.block([[mix, mix], [mix, -mix]])
    mix = mix / np.sqrt(8)
    loss, dark = 10 ** (-3 * delays / (seconds * SR)), np.exp(-2 * np.pi * high / SR)
    feed = np.concatenate([np.zeros(int(before / 1000 * SR)), middle])[:n]
    feed = sosfilt(butter(1, 260, "high", fs=SR, output="sos"), feed)
    size = delays.min()
    lines, memory = np.zeros((8, n + delays.max() + size)), np.zeros((8, 1))
    left, right = np.array([1, -1, 1, 1, -1, 1, -1, -1]), np.array([1, 1, -1, 1, 1, -1, -1, 1])
    turns = np.where(np.arange(8) % 2, -1, 1)[:, None]
    for start in range(0, n, size):
        end = min(n, start + size)
        got = np.stack([lines[i, start:end] for i in range(8)])
        for i in range(8):
            got[i], memory[i] = lfilter([1 - dark], [1, -dark], got[i], zi=memory[i])
        got *= loss[:, None]
        late[start:end, 0], late[start:end, 1] = left @ got, right @ got
        back = mix @ got + feed[start:end] * turns
        for i, delay in enumerate(delays):
            lines[i, start + delay : end + delay] += back[i]
    power = (middle**2).sum()
    return [part / np.sqrt((part**2).sum() / power / 2 + 1e-20) for part in (first, late)]


def heard(hz):
    f = np.maximum(hz, 1.0) ** 2
    return 1.2589 * 12194**2 * f**2 / ((f + 20.6**2) * np.sqrt((f + 107.7**2) * (f + 737.9**2)) * (f + 12194**2))


def loudness(x):
    n, size = 1 << int(np.ceil(np.log2(len(x)))), int(.05 * SR)
    y = np.fft.irfft(np.fft.rfft(x, n, axis=0) * heard(np.fft.rfftfreq(n, 1 / SR))[:, None], n, axis=0)
    sums = np.cumsum(np.concatenate([[0], (y**2).mean(1)]))
    return 10 * np.log10((sums[size:] - sums[:-size]).max() / size + 1e-20)


def master(dry, timbre, target, wet=0.0):
    first, late = space(dry, timbre)
    near, far = timbre.send
    x = balance(dry + first * db(near + wet) + late * db(far + wet), *timbre.tilt)
    fine = np.tanh(resample_poly(x / np.abs(x).max() * .5, 4, 1, axis=0) * 1.15) / 1.15
    x = resample_poly(fine, 1, 4, axis=0)[: len(x)]
    loud = np.abs(x).max(1)
    n = min(len(x), np.nonzero(loud > loud.max() * db(SILENCE))[0][-1] + int(.03 * SR))
    x = x[:n] * ease((n - 1 - np.arange(n)) / (.05 * SR))[:, None]
    x *= db(target - loudness(x))
    peak = np.abs(resample_poly(x, 4, 1, axis=0)).max()
    return x * min(1, db(-3) / peak)


def sounds(timbre):
    made = {}
    for k, (off, bright, soft) in enumerate(((0, 0, 1), (-7, -1.1, 1.12), (5, .5, .95), (-3, -.6, 1.05))):
        v = Voice(timbre, k)
        made[f"move{k + 1}"] = v.tone(G5 * cents(off), .56, soft, bright) + v.contact(-1 + bright), -3
    v = Voice(timbre, 10)
    made["touch"] = v.tone(C5, .8, .9) + v.contact(3), -2
    for name, side, a, b in (("tab_right", 1, D5, G5), ("tab_left", -1, G5, D5)):
        v = Voice(timbre, 11)
        x = at(v.tone(a, .42, 1, -1) + v.contact(), 0, -6, -.34 * side)
        x += at(v.tone(b, .72, 1.3), 38, 0, .12 * side, .22 * side)
        made[name] = x + at(v.air(.05, .16, 4), 0, 0, -.5 * side, side), -1
    v = Voice(timbre, 12)
    x = v.tone(C5, .62, .9) + v.contact(3) + at(v.tone(G5, 1.18, 1.35, .3), 46, 1.5)
    made["press"] = x + at(v.tone(C6, .95, 2.6, -2), 74, -15) + at(v.air(.07, .26, 3), 20), 0
    v = Voice(timbre, 13)
    made["back"] = at(v.tone(G5, .5, 1, -1.5) + v.contact(), 0, -4) + at(v.tone(C5, 1.02, 1.5, -1.6), 44), -2
    v = Voice(timbre, 14)
    x = at(v.tone(C5, .6, 2, -1) + v.contact(-1), 0, -5) + at(v.tone(D5, .7, 2.2, -.5), 34, -3.5, -.2)
    made["open"] = x + at(v.tone(G5, 1.25, 2.6), 72, 0, .12) + at(v.air(.11, .3, 7), 0), 1
    v = Voice(timbre, 15)
    x = at(v.tone(G5, .5, 1.6, -1) + v.contact(-2), 0, -3.5, .12) + at(v.tone(D5, .6, 2, -1.5), 32, -3.5, -.15)
    made["close"] = x + at(v.tone(C5, .85, 2.2, -2), 66) + at(v.air(.02, .12, 5), 0), -3
    v = Voice(timbre, 16)
    made["on"] = at(v.tone(G5, .3, .9) + v.contact(2), 0, -5) + at(v.tone(C6, .62, 1, -.5) + v.contact(-2), 52), -3
    v = Voice(timbre, 17)
    made["off"] = at(v.tone(C6, .26, .9, -1) + v.contact(), 0, -7) + at(v.tone(G5, .55, 1.2, -2) + v.contact(-3), 52), -4
    v = Voice(timbre, 18)
    made["alert"] = at(v.tone(EB5, 1.5, 1.2) + v.contact(2), 0, -1.5) + at(v.tone(BB4, 2.2, 1.5, -.5) + v.contact(-1), 130), 1
    v = Voice(timbre, 19)
    x = at(v.tone(C5, 1.1, 1.2) + v.contact(1), 0, -4, -.2) + at(v.tone(G5, 1.4, 1.4), 85, -2, .1)
    made["done"] = x + at(v.tone(C6, 2.8, 1.6), 170, 0, .15) + at(v.air(.16, .4, 4), 0), 2
    return made


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    for name, timbre in TIMBRES.items():
        for kind, (dry, wet) in sounds(timbre).items():
            sound = resample_poly(master(dry, timbre, LOUD[kind], wet), 1, 2, axis=0)
            loud = np.abs(sound).max(1)
            seconds = np.nonzero(loud > loud.max() / 100)[0][-1] / 48000
            assert loud.max() < db(-2.5), f"{name}_{kind} would be clipped"
            assert kind in LASTING or seconds < .45, f"{name}_{kind} lasts {seconds:.3f} s"
            file = folder / f"sound_{name}_{kind}.ogg"
            command = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i", "-",
                       "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "8",
                       str(file)]
            subprocess.run(command, input=sound.astype(np.float32).tobytes(), check=True)
            print(f"{file.stem}: {seconds:.3f} s, peak {20 * np.log10(loud.max()):.1f} dB, {file.stat().st_size} bytes")

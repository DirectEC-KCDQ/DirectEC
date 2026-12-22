# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Repairs the sound of the official animation, and makes that of the opening.

usage: sound.py <original animation> <repaired.wav> <opening.wav>

The original stops ringing at 5.48 s, in the middle of the chime of the wink, and only
keeps noise at -60 dB afterwards. Nothing changes before 5.09 s; what was cut goes on with
its own notes, and the rest of the picture gets a sound with the same instrument, in the
same key. Everything new is computed here: no recording of anybody. Needs numpy and ffmpeg.
"""
import subprocess, sys
import numpy as np
SR = 44100
OVERLAP = int(.030 * SR)
rng = np.random.default_rng(2026)

def load(path):
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', path, '-f', 'f32le', '-ar', str(SR), '-ac', '2', '-'], stdout=subprocess.PIPE, check=True).stdout
    return np.frombuffer(raw, np.float32).reshape(-1, 2).astype(float)

def db(x): return 10 ** (x / 20)
def smooth(x): x = np.clip(x, 0, 1); return x * x * (3 - 2 * x)

# --- The tail that was cut: each partial goes on with its own phase, level and fading.
def partials(sound, start, end, low, high, count):
    piece = sound[int(start*SR):int(end*SR)]; n = len(piece); t = np.arange(n) / SR
    window = np.blackman(n); size = 1 << 18
    spectrum = np.abs(np.fft.rfft(piece.mean(1) * window, size)); f = np.fft.rfftfreq(size, 1/SR)
    spectrum[(f < low) | (f > high)] = 0
    found = []
    for _ in range(count):
        i = spectrum.argmax()
        if spectrum[i] <= 0: break
        found.append(f[i]); w = 5 / (end - start); spectrum[(f > f[i]-w) & (f < f[i]+w)] = 0
    return np.array(sorted(found))

def go_on(sound, start, cut, low, high, count, length, slowest, fastest):
    """The sound of `start`..`cut`, continued for `length` seconds after `cut`."""
    freqs = partials(sound, start, cut, low, high, count)
    a, b = int(start*SR), int(cut*SR); t = np.arange(a - b, 0) / SR
    # From a little before the cut, to pass from one to the other.
    out = np.zeros((int(length*SR) + OVERLAP, 2)); after = (np.arange(len(out)) - OVERLAP) / SR
    best = None
    for f in freqs:
        # How fast this partial fades, in dB per second.
        z = sound[a:b].mean(1) * np.exp(-2j*np.pi*f*t); k = np.hanning(int(.05*SR)); k /= k.sum()
        level = 20*np.log10(np.abs(np.convolve(z, k, 'valid')) + 1e-9); x = np.arange(len(level)) / SR
        fade = np.clip(-np.polyfit(x, level, 1)[0], slowest, fastest)
        # Amplitude and phase at the cut, for each side, from the last instants.
        m = int(min(.12, cut - start) * SR); tt = t[-m:]; shape = db(-fade * tt)
        basis = np.stack([np.cos(2*np.pi*f*tt)*shape, np.sin(2*np.pi*f*tt)*shape], 1)
        for side in (0, 1):
            c, s = np.linalg.lstsq(basis, sound[b-m:b, side], rcond=None)[0]
            out[:, side] += (c*np.cos(2*np.pi*f*after) + s*np.sin(2*np.pi*f*after)) * db(-fade * after)
    return out

# --- Instruments
def bell(freq, seconds, level, pan):
    """The bar that is struck at 4.98 s: same partials, same fading."""
    t = np.arange(int(seconds*SR)) / SR; k = np.sqrt(freq / 2113.6)
    tone = sum(db(l) * np.sin(2*np.pi*freq*r*t + p) * db(-fade*k*t) for r, l, fade, p in
               [(1, 0, 24, 0), (2.735, -9, 75, .7), (5.062, -22, 150, 1.9), (2.0, -34, 40, .3)])
    tone *= smooth(t / .0016) * smooth((seconds - t) / .08)
    knock = rng.standard_normal(len(t)); knock = np.convolve(knock, [1, -1], 'same') * db(-38) * np.exp(-t / .0025)
    return stereo((tone + knock) * db(level), pan)

def stereo(mono, pan):
    angle = (np.asarray(pan) + 1) * np.pi / 4
    return np.stack([mono * np.cos(angle), mono * np.sin(angle)], 1)

def pad(notes, seconds, rise, hold, level):
    t = np.arange(int(seconds*SR)) / SR; out = np.zeros((len(t), 2))
    shape = smooth(t / rise) * np.where(t < rise + hold, 1, db(-13 * (t - rise - hold))) * smooth((seconds - t) / .5)
    for freq, l in notes:
        for detune, side in ((-3.1, 0), (2.7, 1), (.4, 0), (-.7, 1)):
            f = freq * 2 ** (detune / 1200); phase = rng.uniform(0, 2*np.pi)
            drift = .6 * np.sin(2*np.pi*rng.uniform(.15, .35)*t + phase)
            for h, a in ((1, 1), (2, .28), (3, .10), (4, .035)):
                if f * h < 9000: out[:, side] += db(l) * a * np.sin(2*np.pi*f*h*t + phase*h + drift*h*.35)
    return out * shape[:, None] * db(level) * .5

def filtered_noise(n, center, width):
    """Noise whose band follows `center` (Hz at each sample); `width` in octaves."""
    size, hop = 2048, 512; out = np.zeros(n + size); w = np.hanning(size); f = np.fft.rfftfreq(size, 1/SR) + 1e-6
    for i in range(0, n, hop):
        c = center[min(i, n-1)]; s = np.fft.rfft(rng.standard_normal(size) * w)
        out[i:i+size] += np.fft.irfft(s * np.exp(-.5*(np.log2(f/c)/width)**2)) * w
    out = out[:n]; return out / (np.sqrt(np.mean(out**2)) + 1e-9)

def ribbon(seconds, low, high, level, pan_from, pan_to, top=.55):
    n = int(seconds*SR); x = np.arange(n) / n
    shape = np.where(x < top, smooth(x/top)**1.4, smooth((1-x)/(1-top))**1.6)
    center = low * (high/low) ** np.where(x < top, smooth(x/top), 1 - .55*smooth((x-top)/(1-top)))
    air = filtered_noise(n, center, .42) + .35 * filtered_noise(n, center*2.6, .3)
    return stereo(air * shape * db(level), pan_from + (pan_to-pan_from)*smooth(x))

def shimmer(seconds, notes, count, level, pan_from, pan_to):
    n = int(seconds*SR); out = np.zeros((n + SR*2, 2))
    for i in range(count):
        x = (i + rng.uniform(.1, .9)) / count; at = int(x*n)
        grain = bell(notes[rng.integers(len(notes))], 1.1, level + 6*np.sin(np.pi*x) - 6 + rng.uniform(-5, 0), pan_from + (pan_to-pan_from)*x + rng.uniform(-.15, .15))
        m = min(len(grain), len(out)-at); out[at:at+m] += grain[:m]
    return out

def room(dry, seconds=2.4, level=-13, damping=5200):
    n = int(seconds*SR); t = np.arange(n) / SR; wet = np.zeros((len(dry)+n, 2)); size = 1 << int(np.ceil(np.log2(len(dry)+n)))
    for side in (0, 1):
        noise = rng.standard_normal(n); f = np.fft.rfftfreq(n, 1/SR)
        dark = np.fft.irfft(np.fft.rfft(noise) / np.sqrt(1 + (f/1800)**2), n); bright = np.fft.irfft(np.fft.rfft(noise) * (f/damping) / (1 + (f/damping)**2), n)
        impulse = (dark * db(-60*t/seconds) + bright * db(-60*t/(seconds*.45))) * smooth(t/.012)
        low_cut = np.fft.rfft(impulse); low_cut *= (f/160)**2 / (1 + (f/160)**2); impulse = np.fft.irfft(low_cut, n)
        impulse = np.concatenate([np.zeros(int(.014*SR)), impulse])[:n]; impulse /= np.sqrt((impulse**2).sum())
        wet[:, side] = np.fft.irfft(np.fft.rfft(dry[:, side], size) * np.fft.rfft(impulse, size), size)[:len(wet)]
    return wet * db(level)

C, D, E, G, A = 261.63, 293.66, 329.63, 392.0, 440.0

def put(track, sound, at):
    a = int(at*SR); m = min(len(sound), len(track)-a); track[a:a+m] += sound[:m]

def repair(original):
    CUT = 5.468; n = len(original); total = np.zeros((n + 3*SR, 2)); fresh = np.zeros_like(total)
    # What was cut, with its own colour.
    tail = np.zeros((n, 2))
    put(tail, go_on(original, 5.02, CUT, 1500, 9000, 6, 3.0, 18, 90), CUT - OVERLAP/SR)
    put(tail, go_on(original, 5.02, CUT, 120, 1500, 14, 3.6, 9, 30), CUT - OVERLAP/SR)
    # The ribbon goes under the logo, from the left to the right, then behind it.
    put(fresh, ribbon(1.35, 500, 2600, -37, -.75, .75), 5.08); put(fresh, ribbon(1.15, 1900, 700, -43, .7, -.7, .35), 6.28)
    # The name appears: the melody of the beginning comes home.
    for at, f, l, pan in [(5.52, 4*G/2, -31, -.45), (5.68, 4*C, -30, -.2), (5.84, 4*E, -29.5, .05), (6.00, 4*G, -28.5, .3), (6.20, 8*C, -26, 0)]: put(fresh, bell(f, 2.6, l, pan), at)
    put(fresh, pad([(C/2, -5), (G/2, -8), (C, -3), (E, -6), (G, -5), (2*C, -4), (2*E, -10), (2*G, -13)], 4.3, .95, .25, -31), 5.30)
    # Both eyes smile.
    put(fresh, bell(4*G, 1.6, -37, -.12), 6.60); put(fresh, bell(8*C, 1.6, -37, .12), 6.70)
    # The light runs over the logo, then the name.
    put(fresh, shimmer(1.7, [4*C, 4*E, 4*G, 8*C, 8*D, 8*E], 26, -41, -.6, .6), 7.35)
    fresh *= db(3); total += fresh; total += room(fresh)[:len(total)]
    # Untouched before the ribbon; the leftovers after the cut are gone.
    cut = int(CUT*SR); keep = np.zeros((n, 1)); keep[:cut] = 1
    keep[cut-OVERLAP:cut] = 1 - smooth(np.arange(OVERLAP) / OVERLAP)[:, None]
    out = original * keep + tail * (1 - keep) + total[:n]
    end = int(1.1*SR); out[-end:] *= smooth(np.arange(end)[::-1]/end)[:, None]
    return out

def save(path, sound):
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ar', str(SR), '-ac', '2', '-i', '-', '-c:a', 'pcm_f32le', path], input=sound.astype(np.float32).tobytes(), check=True)

def opening(original, repaired, seconds=2.25):
    """The same sounds, where the short version shows the same things."""
    n = int(seconds*SR); track = np.zeros((n + 3*SR, 2)); fresh = np.zeros_like(track)
    cut = lambda a, b: original[int(a*SR):int(b*SR)].copy()
    # The melody climbs and arrives with the head, at 0.88 s here and 3.05 s there.
    music = cut(3.05 - .88, 4.96); t = np.arange(len(music)) / SR
    music *= (smooth(t / .42) * db(-9 * np.clip(t - 1.0, 0, None)))[:, None] * smooth((t[-1] - t) / .3)[:, None]; put(track, music, 0)
    put(fresh, ribbon(.78, 420, 3000, -30, -.6, .6, .62), .02)
    # The head lands.
    t = np.arange(int(.42*SR)) / SR; fall = 2*np.pi*np.cumsum(46 + 52*np.exp(-t/.045)) / SR
    put(fresh, stereo(np.sin(fall) * smooth(t/.004) * np.exp(-t/.10) * db(-17), 0), .872)
    # The wink: its chime, with the end it had lost.
    chime = repaired[int(4.972*SR):int(5.30*SR)].copy(); tail = go_on(original, 5.02, 5.27, 1500, 9000, 6, 1.4, 22, 90)
    k = OVERLAP; a = int((5.27 - 4.972)*SR); ring = np.zeros((a + len(tail), 2)); ring[:a] = original[int(4.972*SR):int(4.972*SR)+a]
    w = smooth(np.arange(k)/k)[:, None]; ring[a-k:a] = ring[a-k:a]*(1-w); tail[:k] *= w; ring[a-k:a-k+len(tail)] += tail
    put(track, ring, 1.229)
    # The ribbon, then the name.
    put(fresh, ribbon(.62, 700, 3200, -33, -.8, .8), 1.24)
    for at, f, l, pan in [(1.42, 4*E, -28, -.35), (1.50, 4*G, -26.5, .3), (1.60, 8*C, -23.5, 0)]: put(fresh, bell(f, 1.6, l, pan), at)
    put(fresh, pad([(C/2, -5), (G/2, -8), (C, -3), (E, -6), (G, -5), (2*C, -4), (2*E, -10), (2*G, -13)], 2.4, .34, .15, -27), 1.28)
    put(fresh, shimmer(.34, [4*G, 8*C, 8*E], 7, -38, -.5, .5), 1.68)
    track += fresh; track += room(fresh, 1.9, -12)[:len(track)]
    out = track[:n]; end = int(.55*SR); out[-end:] *= smooth(np.arange(end)[::-1]/end)[:, None]
    return out * min(1, db(-6) / np.abs(out).max())

def describe(name, sound):
    n = SR//8; print(name, f'peak {20*np.log10(np.abs(sound).max()):.1f} dB', ' '.join(f'{i/8:.2f}:{20*np.log10(np.sqrt((sound[i*n:(i+1)*n]**2).mean())+1e-9):.0f}' for i in range(0, len(sound)//n, 1 if len(sound) < 4*SR else 4)))

if __name__ == '__main__':
    original = load(sys.argv[1]); repaired = repair(original); short = opening(original, repaired)
    save(sys.argv[2], repaired); save(sys.argv[3], short)
    print(f'identical until {np.argmax(np.abs(repaired - original).max(1) > 1e-7) / SR:.3f} s')
    describe('repaired', repaired); describe('opening', short)

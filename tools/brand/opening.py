# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Makes the opening of the application from the official animation.

usage: opening.py <animation.mp4> <sound.wav> <folder>

The ten seconds are told in two: nothing is cut, but the speed changes, slower on
what matters. Portrait and landscape both fill the screen; the wall goes on around
the official picture. Needs numpy, Pillow, OpenCV and ffmpeg.
"""
import functools, subprocess, sys
import cv2
import numpy as np
from PIL import Image

W, H, FPS = 2560, 1440, 30
OUT_FPS = 60
SHUTTER = .6
# Seconds of the opening, seconds of the official video.
TIMES = [(0.00, 0.20), (0.50, 1.45), (0.62, 2.35), (0.88, 3.02), (0.98, 4.15), (1.24, 5.00), (1.60, 6.20), (1.86, 9.10), (2.25, 9.97)]
LENGTH = 2.25
# Seconds of the video, then what is shown of it in portrait: center and width.
WINDOWS = [(0.0, 1230, 2300), (2.2, 1140, 2240), (3.1, 1080, 1960), (4.2, 1170, 1680), (6.2, 1262, 1420), (9.8, 1282, 1380)]

def pchip(points):
    x = np.array([p[0] for p in points], float); y = np.array([p[1] for p in points], float)
    h = np.diff(x); d = np.diff(y) / h; m = np.zeros_like(x)
    for i in range(1, len(x) - 1):
        if d[i-1] * d[i] > 0:
            a, b = 2*h[i] + h[i-1], h[i] + 2*h[i-1]
            m[i] = (a + b) / (a / d[i-1] + b / d[i])
    m[0], m[-1] = d[0], d[-1] * 0.6
    def f(t):
        i = int(np.clip(np.searchsorted(x, t, 'right') - 1, 0, len(h) - 1)); s = (t - x[i]) / h[i]
        return ((1+2*s)*(1-s)**2*y[i] + s*(1-s)**2*h[i]*m[i] + s*s*(3-2*s)*y[i+1] + s*s*(s-1)*h[i]*m[i+1])
    return f

def frames(path):
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', path, '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], stdout=subprocess.PIPE, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(-1, H, W, 3)


WALL = np.array([222, 220, 212], np.float32)
MARGIN = 12

def spread(line, distances):
    """The wall far from a side of the picture: the further, the softer."""
    n = len(line); wide = np.pad(line, ((n, n), (0, 0)), 'edge'); f = np.fft.rfftfreq(3*n); s = np.fft.rfft(wide, axis=0)
    steps = np.array([0, 10, 25, 50, 100, 200, 400, 800, 1600, 3200], float)
    soft = np.stack([np.fft.irfft(s * np.exp(-2*(np.pi*f*(6 + .55*d))**2)[:, None], 3*n, axis=0)[n:2*n] for d in steps]).astype(np.float32)
    at = np.clip(np.searchsorted(steps, distances, 'right') - 1, 0, len(steps) - 2)
    w = ((distances - steps[at]) / (steps[at+1] - steps[at])).astype(np.float32)[:, None, None]
    return soft[at] * (1-w) + soft[at+1] * w

class Head:
    """The head enters the official picture through its top: in portrait, the rest
    of it is seen too, taken from the image where it is complete."""
    MODEL, LEFT, WIDTH, BASE = 122, 856, 851, 495
    ENTERS, COMPLETE = 63, 118
    # Image of the video, scale across, scale down (it is seen from below while it
    # falls), middle and height of its base: fitted on what the picture shows.
    PLACES = np.array([
        (76, 1.297, 1.150, 1281.5, 48), (78, 1.262, 1.122, 1283.1, 124.5), (80, 1.240, 1.110, 1284.2, 184.2),
        (82, 1.212, 1.093, 1283.9, 270.5), (84, 1.194, 1.106, 1283.9, 317.0), (86, 1.169, 1.098, 1283.9, 372.7),
        (88, 1.147, 1.108, 1284.0, 418.7), (90, 1.135, 1.110, 1283.7, 435.4), (92, 1.120, 1.098, 1283.3, 450.6),
        (94, 1.109, 1.090, 1283.1, 456.9), (96, 1.097, 1.080, 1282.8, 462.4), (98, 1.086, 1.071, 1282.7, 466.0),
        (100, 1.077, 1.064, 1282.6, 468.6), (102, 1.069, 1.057, 1282.5, 471.0), (104, 1.062, 1.051, 1282.4, 473.0),
        (106, 1.054, 1.045, 1282.2, 476.6), (108, 1.046, 1.039, 1282.2, 479.5), (110, 1.040, 1.034, 1282.1, 482.0),
        (112, 1.033, 1.028, 1282.0, 484.8), (122, 1.0, 1.0, 1281.5, 495.0)])

    def __init__(self, video, above):
        f = video[self.MODEL].astype(np.float32)
        far = np.abs(f - above[None]).max(-1); green = f[..., 1] - np.maximum(f[..., 0], f[..., 2]) > 14
        near = cv2.dilate(green.astype(np.uint8), np.ones((9, 9), np.uint8)) > 0
        alpha = np.clip((far - 14) / 34, 0, 1) * near
        alpha[:8] = 0; alpha[self.BASE+1:] = 0
        for y in range(np.argmax(green[:, self.LEFT + self.WIDTH//2]) + 2, self.BASE + 1):
            x = np.where(green[y])[0]
            if len(x): alpha[y, x.min()+3:x.max()-2] = 1
        self.alpha, self.color = alpha.astype(np.float32), f

    def above(self, i, rows, more):
        """The `rows` lines above the picture and `more` in it: colour and opacity."""
        first = self.PLACES[0, 0]; back = max(first - i, 0)
        across, down, x, y = (np.interp(i, self.PLACES[:, 0], self.PLACES[:, k]) for k in (1, 2, 3, 4))
        # Before the picture shows it, it comes out of the light, already falling.
        y -= 17 * back; seen = smooth(1 - back / (first - self.ENTERS))
        matrix = np.float32([[across, 0, x - across*(self.LEFT + self.WIDTH/2)], [0, down, y + rows - down*self.BASE]])
        warp = lambda a: cv2.warpAffine(a, matrix, (W, rows + more), flags=cv2.INTER_CUBIC)
        return warp(self.color), np.clip(warp(self.alpha), 0, 1)[..., None] * seen

def smooth(x):
    x = np.clip(x, 0, 1); return x * x * (3 - 2*x)

class Studio:
    ABOVE = 760  # lines above the official picture where the head can be
    JOINT = 36

    def __init__(self, video):
        self.video, self.time = video, pchip(TIMES)
        # The wall above the picture, when nothing stands in front of it.
        rows = video[:, :MARGIN].astype(np.float32).mean(1)
        green = (rows[..., 1] - np.maximum(rows[..., 0], rows[..., 2])).max(1)
        clean = [i for i in range(len(video)) if green[i] < green[:60].max() + 2 and not 66 < i < 156]
        self.above_at, self.above = np.array(clean[::3]), rows[clean[::3]]
        self.head = Head(video, self.top_line(Head.MODEL))
        self.far = np.arange(self.ABOVE, dtype=np.float32)

    def top_line(self, at):
        i = int(np.clip(np.searchsorted(self.above_at, at) - 1, 0, len(self.above_at) - 2))
        s = np.clip((at - self.above_at[i]) / (self.above_at[i+1] - self.above_at[i]), 0, 1)
        return self.above[i] * (1 - s) + self.above[i+1] * s

    @functools.lru_cache(maxsize=14)
    def tall(self, i):
        """An image of the video with what is above it."""
        whole = np.concatenate([spread(self.top_line(i), self.far)[::-1], self.video[i]]).astype(np.float32)
        if Head.ENTERS < i < Head.COMPLETE:
            # A few lines of the picture too, to go gently from one to the other.
            color, alpha = self.head.above(i, self.ABOVE, self.JOINT); rows = len(alpha)
            alpha[self.ABOVE:] *= smooth(np.linspace(1, 0, self.JOINT))[:, None, None]
            whole[:rows] = whole[:rows] * (1 - alpha) + color * alpha
        return whole

    @functools.lru_cache(maxsize=14)
    def moves(self, i):
        """Where each point goes between an image and the next, both ways."""
        a, b = (cv2.cvtColor(cv2.resize(np.clip(self.tall(k), 0, 255).astype(np.uint8), None, fx=.5, fy=.5, interpolation=cv2.INTER_AREA), cv2.COLOR_RGB2GRAY) for k in (i, i+1))
        flow = cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM)
        grow = lambda f: cv2.resize(cv2.GaussianBlur(f, (0, 0), 1.5), (W, H + self.ABOVE), interpolation=cv2.INTER_LINEAR) * 2
        return grow(flow.calc(a, b, None)), grow(flow.calc(b, a, None))

    def between(self, at):
        i = min(int(at), len(self.video) - 1); f = float(at - i)
        if f < .02 or i + 1 >= len(self.video): return self.tall(i)
        there, back = self.moves(i); y, x = GRID
        one = cv2.remap(self.tall(i), x - f*there[..., 0], y - f*there[..., 1], cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)
        two = cv2.remap(self.tall(i+1), x - (1-f)*back[..., 0], y - (1-f)*back[..., 1], cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)
        return one * (1-f) + two * f

    def exposure(self, t):
        """What a camera sees during one image of the opening."""
        a, b = (min(self.time(np.clip(x, 0, LENGTH)) * FPS, len(self.video) - 1.0) for x in (t, t + SHUTTER / OUT_FPS))
        count = 1 if b - a < .15 else int(np.clip(np.ceil((b - a) * 7), 5, 24))
        return sum(self.between(a + (b - a) * (k + .5) / count) for k in range(count)) / count

    def portrait(self, picture, t, size):
        width, height = size; seconds = self.time(t)
        cx, w = (np.interp(seconds, [p[0] for p in WINDOWS], [p[k] for p in WINDOWS]) for k in (1, 2))
        tall = height * w / width; extra = int(np.ceil((tall - H) / 2)) + 4; far = np.arange(max(extra, self.ABOVE), dtype=np.float32)
        wall = spread(self.top_line(seconds * FPS), far)[::-1]
        # The floor: its details fade before the edge, then it goes on.
        line = cv2.GaussianBlur(picture[-40:].mean(0)[None], (0, 0), 50)[0]
        ramp = smooth(np.linspace(0, 1, 140))[:, None, None].astype(np.float32)
        image = picture[self.ABOVE:].copy(); image[-140:] = image[-140:] * (1-ramp) + line[None] * ramp
        top = np.concatenate([wall[:-self.ABOVE], picture[:self.ABOVE]])[-extra:]
        full = np.concatenate([top, image, spread(line, far[:extra])])
        away = np.abs(np.arange(len(full)) - len(full)/2) / (len(full)/2)
        full = full * (1 - .085 * smooth((away - .3) / .7))[:, None, None].astype(np.float32)
        y = len(full)/2 - tall/2
        return self.resize(full, (cx - w/2, y, cx + w/2, y + tall), size)

    def landscape(self, picture, t, size):
        image = picture[self.ABOVE:].transpose(1, 0, 2); w = H * size[0] / size[1]; extra = int(np.ceil((w - W) / 2)) + 2
        far = np.arange(extra, dtype=np.float32); left, right = image[:MARGIN].mean(0), image[-MARGIN:].mean(0)
        full = np.concatenate([spread(left, far)[::-1], image, spread(right, far)]).transpose(1, 0, 2)
        x = full.shape[1]/2 - w/2
        return self.resize(full, (x, 0, x + w, H), size)

    @staticmethod
    def resize(full, box, size):
        box = (max(box[0], 0), max(box[1], 0), min(box[2], full.shape[1]), min(box[3], full.shape[0]))
        return np.stack([np.asarray(Image.fromarray(full[..., c].astype(np.float32)).resize(size, Image.LANCZOS, box=box)) for c in range(3)], -1)

    def images(self, t, sizes, rng):
        picture = self.exposure(t)
        for size in sizes:
            out = (self.portrait if size[1] > size[0] else self.landscape)(picture, t, size)
            # From the plain colour Android shows while the application starts.
            light = smooth(t / .15); out = WALL * (1-light) + out * light
            yield np.clip(out + rng.random(out.shape[:2])[..., None], 0, 255).astype(np.uint8)

GRID = np.mgrid[0:H + Studio.ABOVE, 0:W].astype(np.float32)
SIZES = {'opening_portrait': (1080, 2400), 'opening_landscape': (2400, 1080)}

def encoder(path, size, sound):
    return subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', '%dx%d' % size, '-r', str(OUT_FPS), '-i', '-', '-i', sound,
        '-vf', 'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv',
        '-c:v', 'libx264', '-preset', 'veryslow', '-crf', '19', '-profile:v', 'high', '-level:v', '5.1', '-g', '60', '-bf', '2', '-aq-mode', '3',
        '-c:a', 'aac', '-b:a', '192k', '-shortest', '-map_metadata', '-1', '-fflags', '+bitexact', '-movflags', '+faststart', path], stdin=subprocess.PIPE)

if __name__ == '__main__':
    studio = Studio(frames(sys.argv[1])); rng = np.random.default_rng(1)
    films = [encoder(f'{sys.argv[3]}/{name}.mp4', size, sys.argv[2]) for name, size in SIZES.items()]
    for k in range(round(LENGTH * OUT_FPS)):
        for film, image in zip(films, studio.images(k / OUT_FPS, SIZES.values(), rng)): film.stdin.write(image.tobytes())
    for film in films: film.stdin.close()
    sys.exit(max(film.wait() for film in films))

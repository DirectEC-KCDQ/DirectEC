# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Makes the pictures of the application from the official logo.

usage: icons.py <logo.png> <res folder of the application>

The logo is only resized: its colours never change. The monochrome shapes are for the
icons that Android paints itself, in its bar and in launchers with a theme. Needs Pillow,
numpy and OpenCV.
"""
import pathlib, sys
import cv2, numpy as np
from PIL import Image

DENSITIES = {'mdpi': 1, 'hdpi': 1.5, 'xhdpi': 2, 'xxhdpi': 3, 'xxxhdpi': 4}
# Of the 108 dp of an icon, launchers never cut a circle of 66 dp.
CANVAS, SAFE = 108, 66


def load(path):
    logo = np.asarray(Image.open(path).convert('RGBA')).copy()
    # A few invisible specks lie around the drawing.
    logo[logo[..., 3] < 9] = 0
    return logo


def cropped(logo, top=0, bottom=None):
    part = logo[top:bottom]
    ys, xs = np.where(part[..., 3] > 0)
    return Image.fromarray(part[ys.min():ys.max() + 1, xs.min():xs.max() + 1])


def resized(image, size):
    """Without the dark edges that come from mixing with invisible pixels."""
    return image.convert('RGBa').resize(size, Image.LANCZOS, reducing_gap=3).convert('RGBA')


def around(logo):
    """The smallest circle that holds the logo."""
    ys, xs = np.where(logo[..., 3] > 0)
    (x, y), radius = cv2.minEnclosingCircle(np.stack([xs, ys], 1).astype(np.float32))
    return x, y, radius


def shape(image):
    """Only where the logo is, without its eyes, which are white."""
    p = np.asarray(image).astype(np.float32)
    white = np.clip((p[..., :3].min(-1) - 200) / 45, 0, 1)
    out = np.full(p.shape, 255, np.uint8)
    out[..., 3] = (p[..., 3] * (1 - white)).astype(np.uint8)
    return Image.fromarray(out)


def on_canvas(image, circle, size, diameter):
    x, y, radius = circle
    scale = size * diameter / 2 / radius
    big = 4 * size
    # Placed at four times the size, to keep the middle exact.
    small = resized(image, (round(image.width * scale * 4), round(image.height * scale * 4)))
    out = Image.new('RGBA', (big, big))
    out.alpha_composite(small, (round(big / 2 - x * scale * 4), round(big / 2 - y * scale * 4)))
    return resized(out, (size, size))


def save(image, path):
    path.parent.mkdir(parents=True, exist_ok=True)
    image.save(path, 'WEBP', lossless=True, quality=100, method=6)


def main(source, res):
    logo, res = load(source), pathlib.Path(res)
    # The first empty line under the tiles: the name starts after it.
    filled = (logo[..., 3] > 0).any(1)
    below = np.where(filled[1300:1600] == 0)[0][0] + 1300
    symbol = cropped(logo, bottom=below)
    whole = cropped(logo)
    circle, small_circle = around(np.asarray(whole)), around(np.asarray(symbol))
    for name, density in DENSITIES.items():
        size = round(CANVAS * density)
        save(on_canvas(whole, circle, size, SAFE / CANVAS), res / f'mipmap-{name}/ic_launcher_foreground.webp')
        save(on_canvas(shape(whole), circle, size, SAFE / CANVAS), res / f'mipmap-{name}/ic_launcher_monochrome.webp')
        save(on_canvas(shape(symbol), small_circle, round(24 * density), 23 / 24), res / f'drawable-{name}/ic_notification.webp')
    save(resized(symbol, (round(symbol.width * 320 / symbol.height), 320)), res / 'drawable-nodpi/logo_symbol.webp')
    save(resized(whole, (round(whole.width * 720 / whole.height), 720)), res / 'drawable-nodpi/logo.webp')


if __name__ == '__main__':
    main(*sys.argv[1:])

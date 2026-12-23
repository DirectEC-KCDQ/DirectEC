# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Makes the animated emojis of the application.

usage: emojis.py <folder of the sources> <res folder of the application>

Most come from the GIF files of Noto. The hand and the "new" button are still pictures of
Fluent (`index_pointing_up_3d_default.png`, `new_button_3d.png`), moved here. The processor is drawn here: neither
collection has one. Only these two collections may be used, see THIRD_PARTY_NOTICES.md.

The pixels of a GIF are visible or not, which draws stairs around the shapes: the large
ones are made smaller, and their edges become smooth. Drawings, colours and times stay as they
are. Needs Pillow and NumPy.
"""
import math, pathlib, sys
import numpy
from PIL import Image, ImageChops, ImageDraw, ImageFilter

NAMES = {
    # Name in the application, then its largest size in pixels.
    'Aveertissement throttling': ('hot', 128),
    'Chargement en cours': ('loading', 128),
    'Lancement iminent': ('launch', 216),
    'Préparation des shaders': ('shaders', 256),
    'Réglages': ('settings', 128),
}


def frames(path, largest):
    image = Image.open(path)
    for number in range(image.n_frames):
        image.seek(number)
        frame, time = image.convert('RGBA'), image.info['duration']
        if frame.width > largest:
            # Without the dark edges that come from mixing with invisible pixels.
            frame = frame.convert('RGBa').resize((largest, largest), Image.LANCZOS).convert('RGBA')
        yield frame, time


def wagging_hand(path):
    """A finger that says no. The hand turns around its palm, the finger a little later."""
    size, count, time = 128, 32, 30
    # Room for the finger when it leans, twice as large as the result.
    canvas = Image.new('RGBa', (2 * size, 2 * size))
    canvas.paste(Image.open(path).convert('RGBa').resize((216, 216), Image.LANCZOS), (20, 32))
    pixels = numpy.asarray(canvas, dtype=numpy.float32)
    y, x = numpy.mgrid[0:2 * size, 0:2 * size].astype(numpy.float32)
    x, y = x - size, y - 180
    # Turning keeps the distance to the centre: the angle may depend on it, and the picture
    # bends without a tear.
    late = numpy.hypot(x, y) / 150
    for number in range(count):
        phase = 2 * math.pi * number / count
        # Upright at first, where the animation comes to rest.
        angle = math.radians(20) * math.sin(phase) * (0.75 + 0.25 * late)
        angle = angle - math.radians(6) * math.sin(2 * phase) * late
        across, down = x * numpy.cos(angle) + y * numpy.sin(angle), y * numpy.cos(angle) - x * numpy.sin(angle)
        across, down = across + size, down + 180
        left, top = numpy.floor(across).astype(int), numpy.floor(down).astype(int)
        beside, below = (across - left)[..., None], (down - top)[..., None]
        turned = 0
        for i, j, share in ((0, 0, (1 - beside) * (1 - below)), (1, 0, beside * (1 - below)),
                            (0, 1, (1 - beside) * below), (1, 1, beside * below)):
            column, row = left + i, top + j
            inside = (column >= 0) & (column < 2 * size) & (row >= 0) & (row < 2 * size)
            near = pixels[row.clip(0, 2 * size - 1), column.clip(0, 2 * size - 1)]
            turned = turned + near * share * inside[..., None]
        turned = (turned + 0.5).clip(0, 255).astype(numpy.uint8)
        frame = Image.frombytes('RGBa', canvas.size, turned.tobytes())
        yield frame.resize((size, size), Image.LANCZOS).convert('RGBA'), time


def shining_button(path):
    """A button that grows a little, then a light crosses it. Still at first and at the end."""
    size, count, time = 128, 40, 40
    picture = Image.open(path).convert('RGBA')
    large = 2 * size
    for number in range(count):
        moment = number / count
        growth = 0.09 * math.sin(math.pi * moment / 0.45) ** 2 if moment < 0.45 else 0
        side = round(large * 0.9 * (1 + growth))
        frame = Image.new('RGBA', (large, large))
        frame.alpha_composite(picture.resize((side, side), Image.LANCZOS), ((large - side) // 2, (large - side) // 2))
        if 0.4 < moment < 0.85:
            left = -0.7 * large + (moment - 0.4) / 0.45 * 2.1 * large
            shine = Image.new('L', frame.size)
            ImageDraw.Draw(shine).polygon(
                [(left + 0.5 * large, 0), (left + 0.68 * large, 0), (left + 0.18 * large, large), (left, large)], fill=120)
            shine = ImageChops.multiply(shine.filter(ImageFilter.GaussianBlur(6)), frame.getchannel('A'))
            white = Image.new('RGBA', frame.size, (255, 255, 255, 0))
            white.putalpha(shine)
            frame.alpha_composite(white)
        yield frame.convert('RGBa').resize((size, size), Image.LANCZOS).convert('RGBA'), time


def blend(first, second, share):
    return tuple(round(a + (b - a) * share) for a, b in zip(first, second))


def processor():
    """Lights run along its pins, and a wave crosses its nine cores."""
    size, scale, count, time = 128, 6, 40, 50
    pins, green, grey, dim = 5, (52, 232, 158), (168, 176, 196), (24, 96, 74)

    def box(draw, left, top, width, height, radius, colour):
        place = [round(v * scale) for v in (left, top, left + width, top + height)]
        draw.rounded_rectangle([place[0], place[1], place[2] - 1, place[3] - 1], radius * scale, fill=colour)

    def light(colour, strength):
        return blend(colour, green, strength)

    for number in range(count):
        moment = number / count
        image = Image.new('RGBA', (size * scale, size * scale))
        glow = Image.new('RGBA', image.size)
        draw, halo = ImageDraw.Draw(image), ImageDraw.Draw(glow)
        # Clockwise from the top left, one light and its fading trail.
        for pin in range(4 * pins):
            behind = (moment - pin / (4 * pins)) % 1
            strength = max(0, 1 - behind * 4.5) if behind < 0.9 else (behind - 0.9) * 10
            side, rank = divmod(pin, pins)
            along = 33 + rank * 13
            back = 128 - along - 10
            place = ((along, 6, 10, 24), (98, along, 24, 10), (back, 98, 10, 24), (6, back, 24, 10))[side]
            box(draw, *place, 3.5, (*light(grey, strength), 255))
            if strength > 0.05:
                box(halo, *place, 3.5, (*green, round(130 * strength)))
        # Seen from above, lit from the top: a clear edge, the body, then the hollow of the cores.
        box(draw, 20, 20, 88, 88, 15, (92, 99, 124, 255))
        box(draw, 20, 22.5, 88, 85.5, 15, (34, 37, 52, 255))
        box(draw, 23, 22.5, 82, 81, 12.5, (52, 56, 76, 255))
        box(draw, 36, 36, 56, 56, 9, (22, 24, 35, 255))
        draw.ellipse([round(v * scale) for v in (28, 28, 33, 33)], fill=(120, 128, 154, 255))
        for core in range(9):
            row, column = divmod(core, 3)
            strength = (0.5 + 0.5 * math.cos(2 * math.pi * (moment - (row + column) / 7))) ** 1.6
            place = (41 + column * 16.5, 41 + row * 16.5, 13, 13)
            box(draw, *place, 3.5, (*light(dim, strength), 255))
            box(halo, *place, 3.5, (*green, round(120 * strength)))
        image.alpha_composite(glow.filter(ImageFilter.GaussianBlur(3.2 * scale)))
        # A reflection crosses the body once.
        if 0.5 < moment < 0.85:
            middle = (-30 + (moment - 0.5) / 0.35 * 270) * scale
            shine, body = Image.new('L', image.size), Image.new('L', image.size)
            height = size * scale
            ImageDraw.Draw(shine).polygon(
                [(middle, 0), (middle + 15 * scale, 0), (middle + 15 * scale - height * 0.6, height),
                 (middle - height * 0.6, height)], fill=62)
            box(ImageDraw.Draw(body), 23, 22.5, 82, 81, 12.5, 255)
            shine = ImageChops.multiply(shine.filter(ImageFilter.GaussianBlur(2 * scale)), body)
            white = Image.new('RGBA', image.size, (255, 255, 255, 0))
            white.putalpha(shine)
            image.alpha_composite(white)
        yield image.convert('RGBa').resize((size, size), Image.LANCZOS).convert('RGBA'), time


def save(name, frames, folder):
    pictures, times = zip(*frames)
    target = folder / f'emoji_{name}.webp'
    pictures[0].save(target, save_all=True, append_images=pictures[1:], duration=list(times),
                     loop=0, quality=82, alpha_quality=90, method=6, minimize_size=True)
    made = Image.open(target)
    print(f'{target.name}: {made.size}, {made.n_frames} frames, {sum(times)} ms, {target.stat().st_size} bytes')


def main():
    source, res = map(pathlib.Path, sys.argv[1:])
    folder = res / 'drawable-nodpi'
    for title, (name, largest) in NAMES.items():
        save(name, frames(source / f'{title}.gif', largest), folder)
    save('blocked', wagging_hand(source / 'index_pointing_up_3d_default.png'), folder)
    save('new', shining_button(source / 'new_button_3d.png'), folder)
    save('setup', processor(), folder)


if __name__ == '__main__':
    main()

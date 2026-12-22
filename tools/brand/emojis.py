# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Makes the animated emojis of the application from their GIF files.

usage: emojis.py <folder of the GIF files> <res folder of the application>

The pixels of a GIF are visible or not, which draws stairs around the shapes: the large
ones are made smaller, and their edges become smooth. Drawings, colours and times stay as they
are. Needs Pillow.
"""
import pathlib, sys
from PIL import Image

NAMES = {
    # Name in the application, then its largest size in pixels.
    'Aveertissement throttling': ('hot', 128),
    'Chargement en cours': ('loading', 256),
    'Detection de la Configuration': ('setup', 128),
    'Lancement iminent': ('launch', 256),
    'Non compatible': ('blocked', 96),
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


def main():
    source, res = map(pathlib.Path, sys.argv[1:])
    folder = res / 'drawable-nodpi'
    for title, (name, largest) in NAMES.items():
        pictures, times = zip(*frames(source / f'{title}.gif', largest))
        target = folder / f'emoji_{name}.webp'
        pictures[0].save(target, save_all=True, append_images=pictures[1:], duration=list(times),
                         loop=0, quality=82, alpha_quality=90, method=6, minimize_size=True)
        made = Image.open(target)
        print(f'{target.name}: {made.size}, {made.n_frames} frames, {sum(times)} ms, {target.stat().st_size} bytes')


if __name__ == '__main__':
    main()

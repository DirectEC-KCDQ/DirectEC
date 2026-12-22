# Brand of DirectEC

The official logo and animation, and how everything else is made from them.

| File | What it is |
| :--- | :--- |
| `DirectEC-logo.png` | The official logo, 2048 × 2048, as delivered. |
| `DirectEC-animation.mp4` | The official animation, 2560 × 1440, 10 s. The pictures are those delivered, bit for bit; the sound was repaired. |
| `banner-wide.webp`, `banner-tall.webp` | Banners of the front page, for wide windows and for phones. |
| `social-preview.png` | 1280 × 640, for the links to the project shared elsewhere (Settings, Social preview). |

## Rules

- The logo is only resized. Its colours never change, and nothing is added to it.
- The word "Direct" is dark: the whole logo needs a light background. On a dark one, only the
  robot and its tiles are shown, and the name is written next to them.
- One exception, required by Android: the icon of its bar and the icons with a theme are a plain
  shape, which Android paints itself.

## Sound of the animation

The sound delivered stops in the middle of the chime of the wink, at 5.48 s, and the rest of the
animation is silent. `tools/brand/sound.py` lets the chime ring to its end and gives the rest a
sound of the same instrument, in the same key. Nothing changes before 5.09 s. The animation as
delivered stays in the history of the repository (commit `63d8f69`).

## Made from these files

Needs Python with numpy, Pillow and OpenCV, ffmpeg, and Chrome for the banners.

```sh
cd tools/brand
# Icons and pictures of the application
python icons.py ../../brand/DirectEC-logo.png ../../android-app/app/src/main/res
# The opening of the application: the ten seconds told in 2.25 s, in portrait and in landscape
python opening.py ../../brand/DirectEC-animation.mp4 opening.wav ../../android-app/app/src/main/res/raw
# Banners of the front page, with the screens the tests of the application write in `pictures`
python banner.py ../../brand/DirectEC-logo.png ../../android-app/app/build/pictures ../../brand
```

`sound.py` takes the animation as delivered, and writes the repaired sound and `opening.wav`.

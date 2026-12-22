# SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
# Copyright (c) 2026 Spetnaz971. All rights reserved.
"""Makes the banners of the front page from the official logo and the screens of the application.

usage: banner.py <logo.png> <folder of the pictures of the screens> <folder of the banners>

The pictures come from the tests of the application (`ScreensTest`). Writes one banner for
wide windows, one for phones and one for links shared elsewhere. The logo is only resized.
Needs Chrome, whose path may be given in the variable CHROME, and Pillow.
"""
import base64, os, pathlib, shutil, subprocess, sys, tempfile
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[2]
FONT = ROOT / 'android-app/app/src/main/res/font/outfit.ttf'
CHROME = os.environ.get('CHROME') or shutil.which('google-chrome') or r'C:\Program Files\Google\Chrome\Application\chrome.exe'

STYLE = '''
@font-face { font-family: Outfit; src: url(FONT); font-weight: 100 900; }
* { margin: 0; box-sizing: border-box; }
html, body { width: 100%; height: 100%; overflow: hidden; background: transparent; }
body { font-family: Outfit; -webkit-font-smoothing: antialiased; }
.stage { position: relative; width: 100%; height: 100%; overflow: hidden; color: #1d1712;
  background: radial-gradient(90% 120% at 22% 0%, #ffffff 0%, #fbf8f5 38%, #efe8e2 72%, #e3d8cf 100%); }
.night { position: absolute; inset: 0; background:
  radial-gradient(60% 90% at 78% 40%, #ff7a1a 0%, #c24a00 26%, #4a1d04 58%, #0c0908 100%); }
.floor { position: absolute; background: radial-gradient(50% 50% at 50% 50%, rgba(74,29,4,.34), transparent); filter: blur(10px); }
.logo { position: absolute; }
h1 { position: absolute; font-weight: 700; letter-spacing: -.035em; line-height: 1.02; }
h1 b { color: #c24a00; font-weight: 700; }
p { position: absolute; font-weight: 400; color: #5f5148; line-height: 1.4; }
.set { position: absolute; inset: 0; }
.space { position: absolute; inset: 0; perspective: 2600px; }
.phone { position: absolute; border-radius: 3.1em; padding: .62em; transform-style: preserve-3d;
  background: linear-gradient(145deg, #5b5b61, #17171a 18%, #0b0b0c 60%, #3a3a40);
  box-shadow: 0 0 0 .07em rgba(255,255,255,.16) inset, -2.4em 3.6em 5em rgba(12,5,0,.55), -.6em .9em 1.4em rgba(12,5,0,.4); }
.phone img { display: block; width: 100%; border-radius: 2.55em; }
.phone::after { content: ''; position: absolute; inset: .62em; border-radius: 2.55em;
  background: linear-gradient(118deg, rgba(255,255,255,.2) 0%, rgba(255,255,255,.05) 26%, transparent 40%); }
'''

WIDE = '''
<div class="night" style="clip-path: polygon(65% 0, 100% 0, 100% 100%, 54% 100%)"></div>
<div class="set">
  <div class="floor" style="left:70px; top:478px; width:300px; height:40px"></div>
  <img class="logo" src="LOGO" style="left:76px; top:112px; height:380px">
  <h1 style="left:452px; top:180px; font-size:68px">Tes jeux PC.<br><b>Dans ta main.</b></h1>
  <p style="left:455px; top:344px; font-size:26px; width:400px">Windows sur Android, sans root, sans compte, sans pisteur.</p>
  <div class="space">
    <div class="phone" style="font-size:14px; width:700px; left:1040px; top:-24px; transform: rotateX(14deg) rotateY(-24deg) rotateZ(7deg)"><img src="BACK"></div>
    <div class="phone" style="font-size:14px; width:700px; left:978px; top:258px; transform: rotateX(14deg) rotateY(-24deg) rotateZ(7deg) translateZ(90px)"><img src="FRONT"></div>
  </div>
</div>
'''

TALL = '''
<div class="night" style="clip-path: polygon(0 61%, 100% 52%, 100% 100%, 0 100%); background: radial-gradient(80% 50% at 60% 78%, #ff7a1a 0%, #c24a00 26%, #4a1d04 62%, #0c0908 100%)"></div>
<div class="set">
  <div class="floor" style="left:226px; top:352px; width:268px; height:36px"></div>
  <img class="logo" src="LOGO" style="left:219px; top:30px; height:336px">
  <h1 style="left:0; width:100%; text-align:center; top:392px; font-size:54px">Tes jeux PC. <b>Dans ta main.</b></h1>
  <div class="space" style="perspective:2000px">
    <div class="phone" style="font-size:13px; width:610px; left:62px; top:556px; transform: rotateX(16deg) rotateY(-16deg) rotateZ(5deg)"><img src="FRONT"></div>
  </div>
</div>
'''

# Name, content, width, height, pixels for one of them, height above the content.
BANNERS = [
    ('banner-wide.webp', WIDE, 1600, 600, 2, 0),
    ('banner-tall.webp', TALL, 720, 880, 2, 0),
    ('social-preview.png', WIDE, 1600, 800, .8, 100),
]


def address(path, width=None):
    if width is None:
        kind = 'font/ttf' if path.suffix == '.ttf' else 'image/png'
        return f'data:{kind};base64,' + base64.b64encode(path.read_bytes()).decode()
    with tempfile.TemporaryDirectory() as folder:
        small = pathlib.Path(folder) / 'small.png'
        image = Image.open(path)
        if image.mode == 'RGBA':
            image = image.crop(image.getchannel('A').point(lambda a: 255 * (a > 8)).getbbox()).convert('RGBa')
        image.resize((width, round(image.height * width / image.width)), Image.LANCZOS).convert('RGBA').save(small)
        return address(small)


def main(logo, screens, folder):
    screens, folder = pathlib.Path(screens), pathlib.Path(folder)
    parts = {'LOGO': address(pathlib.Path(logo), 900), 'FRONT': address(screens / 'game-night.png', 1600),
             'BACK': address(screens / 'library-night.png', 1600)}
    style = STYLE.replace('FONT', address(FONT))
    for name, body, width, height, scale, above in BANNERS:
        for key, value in parts.items():
            body = body.replace(f'"{key}"', f'"{value}"')
        # Round corners on the page of the project; other sites cut the picture themselves.
        shape = '.stage { border-radius: 26px; }' if name.endswith('.webp') else ''
        with tempfile.TemporaryDirectory() as work:
            page, shot = pathlib.Path(work) / 'page.html', pathlib.Path(work) / 'shot.png'
            page.write_text(f'<!doctype html><meta charset="utf-8"><style>{style}{shape} .set {{ top: {above}px; }}</style>'
                            f'<div class="stage">{body}</div>', encoding='utf-8')
            subprocess.run([CHROME, '--headless=new', '--disable-gpu', '--hide-scrollbars', f'--user-data-dir={work}/profile',
                            '--default-background-color=00000000', f'--force-device-scale-factor={scale}',
                            f'--window-size={width},{height}', '--virtual-time-budget=4000',
                            f'--screenshot={shot}', page.as_uri()], check=True, capture_output=True)
            image = Image.open(shot)
            assert image.size == (width * scale, height * scale), image.size
            if name.endswith('.webp'):
                image.save(folder / name, quality=93, method=6)
            else:
                image.convert('RGB').save(folder / name, optimize=True)


if __name__ == '__main__':
    main(*sys.argv[1:])

#!/usr/bin/env python3
"""Google Play's two pictures beside the screenshots, in the look of `frame.py`.

- `screenshots/play/icon.png`: 512 x 512, the logo of `assets/icon.svg` filling the square (Play
  rounds the corners and adds the shadow itself, so the square is drawn full bleed).
- `screenshots/play/feature-graphic.png`: 1024 x 500, opaque, the logo, the name and a French line
  on the left, the first Android screen large and running off the bottom edge on the right.

Usage: play.py [icon|feature|all]. The feature graphic reads `screenshots/raw/android-phone/1.png`
(from `capture_android.sh`). Needs Pillow and the SF Pro Display fonts, as `frame.py`.
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

import frame

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE.parent / "scripts"))
import brand  # noqa: E402  (apps/mobile/scripts)

OUT = HERE / "screenshots" / "play"
TAGLINE = "Les tickets de votre équipe, même sans réseau"
# Drawn this many times larger, then reduced: Pillow draws shapes without smoothing.
SS = 4


def hex_rgb(colour: str):
    c = colour.lstrip("#")
    return tuple(int(c[i:i + 2], 16) for i in (0, 2, 4))


def logo(side: int, rounded: bool) -> Image.Image:
    """The logo at `side` pixels: the vertical gradient, then the white shapes over it."""
    mark = brand.read(ROOT / "assets/icon.svg")
    big = side * SS
    scale = big / mark.side
    top, bottom = hex_rgb(mark.top), hex_rgb(mark.bottom)
    ramp = Image.new("RGB", (1, big))
    for y in range(big):
        t = y / (big - 1)
        ramp.putpixel((0, y), tuple(round(a + (b - a) * t) for a, b in zip(top, bottom)))
    image = ramp.resize((big, big)).convert("RGBA")
    for shape in mark.shapes:
        layer = Image.new("L", (big, big), 0)
        box = (shape.x * scale, shape.y * scale,
               (shape.x + shape.width) * scale - 1, (shape.y + shape.height) * scale - 1)
        ImageDraw.Draw(layer).rounded_rectangle(box, shape.radius * scale,
                                                fill=round(255 * shape.alpha))
        image.paste((255, 255, 255, 255), (0, 0), layer)
    if rounded:
        mask = Image.new("L", (big, big), 0)
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, big - 1, big - 1), mark.corner * scale, fill=255)
        image.putalpha(mask)
    return image.resize((side, side), Image.LANCZOS)


def icon() -> Path:
    out = OUT / "icon.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    logo(512, rounded=False).convert("RGB").save(out, "PNG", optimize=True)
    return out


def feature() -> Path:
    w, h = 1024, 500
    canvas = frame.background((w, h))
    draw = ImageDraw.Draw(canvas)

    # Left: the logo, the name in bold, the line in the accent colour under it.
    side = 112
    canvas.paste(mark := logo(side, rounded=True), (72, 96), mark)
    name = frame.font("Bold", 84)
    draw.text((72, 236), "Tracklet", font=name, fill=frame.INK)
    line = frame.font("Semibold", 34)
    y = 344
    for row in frame.wrapped(draw, TAGLINE, line, 470):
        draw.text((72, y), row, font=line, fill=frame.ACCENT)
        y += 44

    # Right: the screen, large, rounded, edged and shadowed as in frame.py, off the bottom edge.
    shot = Image.open(HERE / "screenshots/raw/android-phone/1.png").convert("RGB")
    sw = 360
    sh = round(shot.height * sw / shot.width)
    shot = shot.resize((sw, sh), Image.LANCZOS)
    x0, top, r = w - sw - 80, 56, 44
    shadow = Image.new("L", (w, h), 0)
    ImageDraw.Draw(shadow).rounded_rectangle((x0, top + 14, x0 + sw, top + sh + 14), r, fill=90)
    canvas.paste(Image.new("RGB", (w, h), (70, 60, 140)), (0, 0), shadow.filter(ImageFilter.GaussianBlur(24)))
    canvas.paste(shot, (x0, top), frame.rounded((sw, sh), r))
    ImageDraw.Draw(canvas).rounded_rectangle((x0, top, x0 + sw - 1, top + sh - 1), r,
                                             outline=(255, 255, 255), width=2)

    out = OUT / "feature-graphic.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    canvas.convert("RGB").save(out, "PNG", optimize=True)
    return out


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "all"
    if what not in ("icon", "feature", "all"):
        sys.exit(__doc__)
    if what in ("icon", "all"):
        print(icon())
    if what in ("feature", "all"):
        print(feature())

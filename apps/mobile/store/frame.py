#!/usr/bin/env python3
"""App Store pictures: each raw simulator capture in a device frame, on Tracklet's accent, under
its French caption. Usage: frame.py <iphone-6.9|ipad-13>
Reads screenshots/raw/<device>/1-5.png (from capture.sh) and writes screenshots/<device>/1-5.png;
for the iPhone also screenshots/iphone-6.3/1-5.png, the size App Store Connect's iPhone slot takes.

The sizes are Apple's for the 6.9" iPhone and the 13" iPad; the output is an opaque PNG.
Needs Pillow and the SF Pro Display fonts (macOS, or Apple's download).
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ACCENT = (0x5F, 0x64, 0xD5)
HERE = Path(__file__).resolve().parent

# In the listing's order: the title, then the line under it.
CAPTIONS = [
    ("Mon travail", "Tout ce qui vous attend, au même endroit"),
    ("Un ticket", "Statut, priorité, commentaires en un geste"),
    ("Boîte de réception", "Mentions et changements, rien ne vous échappe"),
    ("Les agents", "Vos agents IA travaillent à vos côtés"),
    ("Hors ligne", "Lisez et écrivez même sans réseau"),
]
FONTS = [Path.home() / "Library/Fonts", Path("/Library/Fonts"), Path("/System/Library/Fonts")]

# Canvas, the screen's width in it, the bezel, the corners of the screen and where the device starts.
DEVICES = {
    "iphone-6.9": dict(size=(1320, 2868), screen=980, bezel=26, corner=122, top=560, title=104, line=54),
    "ipad-13": dict(size=(2064, 2752), screen=1500, bezel=30, corner=52, top=500, title=112, line=58),
}


# Copies at another size of the same shape (within 0.1%): the 6.3" iPhone, 1206 x 2622.
COPIES = {"iphone-6.9": ("iphone-6.3", (1206, 2622))}


def font(weight: str, size: int) -> ImageFont.FreeTypeFont:
    for folder in FONTS:
        path = folder / f"SF-Pro-Display-{weight}.otf"
        if path.exists():
            return ImageFont.truetype(str(path), size)
    sys.exit(f"SF-Pro-Display-{weight}.otf is not installed")


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def background(size):
    """A soft vertical gradient: the accent lightened at the top, the accent itself at the bottom."""
    w, h = size
    top, bottom = mix(ACCENT, (255, 255, 255), 0.28), mix(ACCENT, (40, 40, 110), 0.12)
    strip = Image.new("RGB", (1, h))
    for y in range(h):
        strip.putpixel((0, y), mix(top, bottom, y / (h - 1)))
    return strip.resize(size)


def wrapped(draw, text, face, width):
    """The fewest lines, as even as they can be: no word left alone on the last one."""
    lines = greedy(draw, text, face, width)
    low = 1
    while len(lines) > 1 and low < width:
        mid = (low + width) / 2
        if len(greedy(draw, text, face, mid)) == len(lines):
            width = mid
        else:
            low = mid + 1
    return greedy(draw, text, face, width)


def greedy(draw, text, face, width):
    lines, line = [], ""
    for word in text.split():
        trial = f"{line} {word}".strip()
        if line and draw.textlength(trial, font=face) > width:
            lines.append(line)
            line = word
        else:
            line = trial
    return lines + [line]


def rounded(size, radius):
    mask = Image.new("L", size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0] - 1, size[1] - 1), radius, fill=255)
    return mask


def frame(device: str, raw: Path, out: Path, title: str, line: str) -> None:
    d = DEVICES[device]
    w, h = d["size"]
    canvas = background(d["size"])
    draw = ImageDraw.Draw(canvas)

    # The caption: a large bold title, a lighter line under it, both centred.
    y = round(h * 0.06)
    for face, text, fill, gap in (
        (font("Bold", d["title"]), title, (255, 255, 255), 0.30),
        (font("Medium", d["line"]), line, (236, 237, 252), 0.35),
    ):
        for row in wrapped(draw, text, face, w * 0.84):
            draw.text((w / 2, y), row, font=face, fill=fill, anchor="mt")
            y += round(face.size * (1 + gap))
        y += round(d["line"] * 0.35)

    # The screen, scaled, inside a dark bezel with rounded corners and a light shadow.
    shot = Image.open(raw).convert("RGB")
    sw = d["screen"]
    sh = round(shot.height * sw / shot.width)
    shot = shot.resize((sw, sh), Image.LANCZOS)
    b = d["bezel"]
    bw, bh = sw + 2 * b, sh + 2 * b
    x0, y0 = (w - bw) // 2, d["top"]

    shadow = Image.new("L", (w, h), 0)
    ImageDraw.Draw(shadow).rounded_rectangle(
        (x0, y0 + 36, x0 + bw, y0 + bh + 36), d["corner"] + b, fill=90
    )
    shadow = shadow.filter(ImageFilter.GaussianBlur(48))
    canvas.paste(Image.new("RGB", (w, h), (24, 24, 60)), (0, 0), shadow)

    body = Image.new("RGB", (bw, bh), (22, 22, 26))
    body.paste(shot, (b, b), rounded((sw, sh), d["corner"]))
    canvas.paste(body, (x0, y0), rounded((bw, bh), d["corner"] + b))
    # A thin light edge on the bezel, as on the metal band.
    ImageDraw.Draw(canvas).rounded_rectangle(
        (x0, y0, x0 + bw - 1, y0 + bh - 1), d["corner"] + b, outline=(92, 92, 104), width=3
    )

    canvas.convert("RGB").save(out, "PNG", optimize=True)
    if device in COPIES:
        name, size = COPIES[device]
        copy = out.parent.parent / name / out.name
        copy.parent.mkdir(parents=True, exist_ok=True)
        canvas.resize(size, Image.LANCZOS).convert("RGB").save(copy, "PNG", optimize=True)


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in DEVICES:
        sys.exit(__doc__)
    device = sys.argv[1]
    for n, (title, line) in enumerate(CAPTIONS, 1):
        name = f"{n}.png"
        frame(device, HERE / "screenshots/raw" / device / name, HERE / "screenshots" / device / name,
              title, line)

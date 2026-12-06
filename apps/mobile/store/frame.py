#!/usr/bin/env python3
"""App Store and Google Play pictures: each raw simulator or emulator capture, large and running off the bottom edge, on a soft
pastel gradient under its French caption (a small accent label, then the sentence in bold).
Usage: frame.py <iphone-6.9|ipad-13|iphone-duo-inner|iphone-duo-outer|android-phone|
                 android-tablet-7|android-tablet-10|android-laptop>
Reads screenshots/raw/<device>/1-5.png (from capture.sh, or capture_android.sh) and writes screenshots/<device>/1-5.png;
for the iPhone also screenshots/iphone-6.3/1-5.png, the size App Store Connect's iPhone slot takes.

The sizes are Apple's for the 6.9" iPhone and the 13" iPad; Android's is 9:16 at 1080 px wide, what Play
asks of phone pictures it may promote. The output is an opaque PNG.
Needs Pillow and the SF Pro Display fonts (macOS, or Apple's download).
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ACCENT = (0x5F, 0x64, 0xD5)
INK = (17, 17, 24)
HERE = Path(__file__).resolve().parent

# In the listing's order: the label, then the sentence under it.
CAPTIONS = [
    ("Mon travail", "Tout ce qui vous attend, au même endroit"),
    ("Un ticket", "Statut, priorité, commentaires en un geste"),
    ("Boîte de réception", "Mentions et changements, rien ne vous échappe"),
    ("Les agents", "Vos agents IA travaillent à vos côtés"),
    ("Hors ligne", "Lisez et écrivez même sans réseau"),
]
FONTS = [Path.home() / "Library/Fonts", Path("/Library/Fonts"), Path("/System/Library/Fonts")]

# Canvas, the screen's width and corner radius, the lowest the screen starts, the type sizes.
DEVICES = {
    "iphone-6.9": dict(size=(1320, 2868), screen=1180, corner=148, top=640, label=42, sentence=92),
    "ipad-13": dict(size=(2064, 2752), screen=1800, corner=64, top=600, label=50, sentence=104),
    # The two displays of the iPhone Duo: unfolded (inner) and folded (outer).
    "iphone-duo-inner": dict(size=(2007, 2853), screen=1740, corner=110, top=600, label=48, sentence=100),
    "iphone-duo-outer": dict(size=(1398, 2034), screen=1180, corner=120, top=420, label=38, sentence=76),
    # Google Play: no side more than twice the other; 9:16 and 1080 px or more to be promoted. The
    # screen is narrower than on iOS so that a 20:9 phone shows down to its last comment.
    "android-phone": dict(size=(1080, 1920), screen=800, corner=84, top=420, label=32, sentence=70),
    # Play's tablet slots take any shape up to 2.3:1; its laptop ("Chromebook") slot exactly 16:9.
    # The tablets are a medium_tablet emulator (2560 x 1600), turned to portrait for the 7" one.
    "android-tablet-7": dict(size=(1600, 2560), screen=1360, corner=72, top=560, label=46, sentence=96),
    "android-tablet-10": dict(size=(2560, 1600), screen=2120, corner=56, top=300, label=44, sentence=88),
    "android-laptop": dict(size=(1920, 1080), screen=1580, corner=36, top=210, label=30, sentence=60),
}

# Copies at another size of the same shape (within 0.1%): the 6.3" iPhone, 1206 x 2622.
COPIES = {"iphone-6.9": ("iphone-6.3", (1206, 2622))}

# Blurred colour blobs over a pale lavender, as fractions of the canvas: x, y, radius, colour.
BASE = (236, 234, 252)
BLOBS = [
    (0.11, 0.09, 0.47, (196, 198, 255)),
    (0.95, 0.31, 0.42, (255, 214, 226)),
    (0.23, 0.70, 0.48, (204, 232, 255)),
    (0.91, 0.94, 0.45, (226, 210, 255)),
]


def font(weight: str, size: int) -> ImageFont.FreeTypeFont:
    for folder in FONTS:
        path = folder / f"SF-Pro-Display-{weight}.otf"
        if path.exists():
            return ImageFont.truetype(str(path), size)
    sys.exit(f"SF-Pro-Display-{weight}.otf is not installed")


def background(size):
    """A soft mesh gradient, drawn at a quarter of the size, blurred, then enlarged."""
    w, h = size
    q = 4
    small = Image.new("RGB", (w // q, h // q), BASE)
    draw = ImageDraw.Draw(small)
    for fx, fy, fr, colour in BLOBS:
        cx, cy, r = fx * w / q, fy * h / q, fr * w / q
        draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=colour)
    return small.filter(ImageFilter.GaussianBlur(w * 0.29 / q)).resize(size, Image.BICUBIC)


def wrapped(draw, text, face, width):
    """The fewest lines, as even as they can be: no word left alone on the last one."""
    lines = greedy(draw, text, face, width)
    low = 1
    while len(lines) > 1 and width - low > 1:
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


def caption(draw, d, label, sentence):
    """Draws the caption centred from the top; returns where it ends."""
    w, h = d["size"]
    y = round(h * 0.06)
    for face, text, fill, spacing in (
        (font("Semibold", d["label"]), label.upper(), ACCENT, 1.5),
        (font("Bold", d["sentence"]), sentence, INK, 1.14),
    ):
        for row in wrapped(draw, text, face, w * 0.84):
            draw.text((w / 2, y), row, font=face, fill=fill, anchor="mt")
            y += round(face.size * spacing)
        y += 18
    return y


def rounded(size, radius):
    mask = Image.new("L", size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0] - 1, size[1] - 1), radius, fill=255)
    return mask


def frame(device: str, raw: Path, out: Path, label: str, sentence: str) -> None:
    d = DEVICES[device]
    w, h = d["size"]
    canvas = background(d["size"])
    caption(ImageDraw.Draw(canvas), d, label, sentence)

    # The screen starts at the same height on all five: under the longest caption.
    scratch = ImageDraw.Draw(Image.new("RGB", (w, h)))
    top = max([d["top"]] + [caption(scratch, d, *c) + 60 for c in CAPTIONS])

    # The screen, large, with rounded corners, a thin white edge and a soft violet shadow.
    shot = Image.open(raw).convert("RGB")
    sw = d["screen"]
    sh = round(shot.height * sw / shot.width)
    shot = shot.resize((sw, sh), Image.LANCZOS)
    x0, r = (w - sw) // 2, d["corner"]
    shadow = Image.new("L", (w, h), 0)
    ImageDraw.Draw(shadow).rounded_rectangle((x0, top + 30, x0 + sw, top + sh + 30), r, fill=90)
    canvas.paste(Image.new("RGB", (w, h), (70, 60, 140)), (0, 0), shadow.filter(ImageFilter.GaussianBlur(50)))
    canvas.paste(shot, (x0, top), rounded((sw, sh), r))
    ImageDraw.Draw(canvas).rounded_rectangle((x0, top, x0 + sw - 1, top + sh - 1), r,
                                             outline=(255, 255, 255), width=3)

    out.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out, "PNG", optimize=True)
    if device in COPIES:
        name, size = COPIES[device]
        copy = out.parent.parent / name / out.name
        copy.parent.mkdir(parents=True, exist_ok=True)
        canvas.resize(size, Image.LANCZOS).save(copy, "PNG", optimize=True)


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in DEVICES:
        sys.exit(__doc__)
    device = sys.argv[1]
    for n, (label, sentence) in enumerate(CAPTIONS, 1):
        name = f"{n}.png"
        frame(device, HERE / "screenshots/raw" / device / name, HERE / "screenshots" / device / name,
              label, sentence)

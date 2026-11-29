"""The logo on every surface, from `assets/icon.svg`: the Compose drawing, Android's adaptive
icon (foreground, background, monochrome) and splash icon, and iOS' Icon Composer icon and launch
screen assets. Used by `gen_design.py`.

The drawing is a rounded square with a vertical gradient, and white shapes on it.
"""
from __future__ import annotations

import json
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path

SOURCE_NOTE = "Generated from assets/icon.svg by apps/mobile/scripts/gen_design.py. Do not edit."


@dataclass
class Shape:
    """A white shape in the square's own coordinates, `0..side`."""
    name: str
    x: float
    y: float
    width: float
    height: float
    radius: float
    alpha: float

    def path(self, scale: float = 1.0, dx: float = 0.0, dy: float = 0.0) -> str:
        return rounded(self.x * scale + dx, self.y * scale + dy,
                       self.width * scale, self.height * scale, self.radius * scale)


@dataclass
class Logo:
    side: float
    corner: float
    top: str
    bottom: str
    shapes: list[Shape]


def number(value: float) -> str:
    return f"{value:.3f}".rstrip("0").rstrip(".") or "0"


def rounded(x: float, y: float, w: float, h: float, r: float) -> str:
    r = min(r, w / 2, h / 2)
    arc = f"A{number(r)} {number(r)} 0 0 1"
    return (f"M{number(x + r)} {number(y)}H{number(x + w - r)}{arc} {number(x + w)} {number(y + r)}"
            f"V{number(y + h - r)}{arc} {number(x + w - r)} {number(y + h)}H{number(x + r)}"
            f"{arc} {number(x)} {number(y + h - r)}V{number(y + r)}{arc} {number(x + r)} {number(y)}Z")


def read(path: Path) -> Logo:
    root = ET.parse(path).getroot()
    left, top, side, _ = (float(v) for v in root.attrib["viewBox"].split())
    tag = lambda element: element.tag.split("}")[-1]
    stops = [e.attrib["stop-color"] for e in root.iter() if tag(e) == "stop"]
    background = next(e for e in root if tag(e) == "rect" and e.attrib["fill"].startswith("url("))
    group = next(e for e in root if tag(e) == "g")
    shapes = []
    for index, e in enumerate(group):
        a = lambda key, default=0.0: float(e.attrib.get(key, default))
        alpha = a("fill-opacity", 1)
        if tag(e) == "rect":
            shapes.append(Shape(f"lane{index + 1}", a("x") - left, a("y") - top,
                                a("width"), a("height"), a("rx"), alpha))
        elif tag(e) == "circle":
            r = a("r")
            shapes.append(Shape("dot", a("cx") - r - left, a("cy") - r - top, 2 * r, 2 * r, r, alpha))
        else:
            raise SystemExit(f"{path.name}: <{tag(e)}> is not supported")
    if len(stops) != 2 or not shapes:
        raise SystemExit(f"{path.name} is not a two-colour square with shapes on it")
    return Logo(side, float(background.attrib["rx"]), stops[0], stops[1], shapes)


def argb(colour: str) -> str:
    return "0xFF" + colour.lstrip("#").upper()


def compose(logo: Logo, package: str) -> str:
    tile = rounded(0, 0, logo.side, logo.side, logo.corner)
    shapes = "\n".join(
        f'        mark("{shape.path()}", {number(shape.alpha)}f)' for shape in logo.shapes
    )
    return f"""// {SOURCE_NOTE}
package {package}

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.dp

/** The app's icon, drawn in its own colours. */
val TrackletLogo: ImageVector by lazy {{
    val side = {number(logo.side)}f
    ImageVector.Builder("TrackletLogo", 128.dp, 128.dp, side, side).apply {{
        addPath(
            PathParser().parsePathString("{tile}").toNodes(),
            fill = Brush.linearGradient(
                listOf(Color({argb(logo.top)}), Color({argb(logo.bottom)})),
                start = Offset.Zero,
                end = Offset(0f, side),
            ),
        )
        fun mark(path: String, alpha: Float) =
            addPath(PathParser().parsePathString(path).toNodes(), fill = SolidColor(Color.White), fillAlpha = alpha)
{shapes}
    }}.build()
}}
"""


def vector(size: int, body: str) -> str:
    # The splash icon is larger than a vector icon usually is, as the system asks.
    ignore = '\n    xmlns:tools="http://schemas.android.com/tools"\n    tools:ignore="VectorRaster"' if size > 200 else ""
    return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- {SOURCE_NOTE} -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:aapt="http://schemas.android.com/aapt"{ignore}
    android:width="{size}dp"
    android:height="{size}dp"
    android:viewportWidth="{size}"
    android:viewportHeight="{size}">
{body}
</vector>
"""


def plain(data: str, alpha: float) -> str:
    return f"""    <path
        android:fillColor="#FFFFFF"
        android:fillAlpha="{number(alpha)}"
        android:pathData="{data}" />"""


def gradient(data: str, logo: Logo, top: float, bottom: float, x: float) -> str:
    return f"""    <path android:pathData="{data}">
        <aapt:attr name="android:fillColor">
            <gradient
                android:type="linear"
                android:startX="{number(x)}"
                android:startY="{number(top)}"
                android:endX="{number(x)}"
                android:endY="{number(bottom)}"
                android:startColor="{logo.top}"
                android:endColor="{logo.bottom}" />
        </aapt:attr>
    </path>"""


def marks(logo: Logo, canvas: int, tile: float, alphas: dict[float, float] | None = None) -> str:
    """The shapes as they sit on a square of `tile` units centred on the canvas."""
    scale, edge = tile / logo.side, (canvas - tile) / 2
    return "\n".join(
        plain(s.path(scale, edge, edge), (alphas or {}).get(s.alpha, s.alpha)) for s in logo.shapes
    )


def adaptive(name: str) -> str:
    return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- {SOURCE_NOTE} -->
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/{name}_background" />
    <foreground android:drawable="@drawable/{name}_foreground" />
    <monochrome android:drawable="@drawable/{name}_monochrome" />
</adaptive-icon>
"""


# An adaptive icon is 108dp, of which launchers show a mask within the middle 72dp.
ADAPTIVE, SHOWN = 108, 72
# A splash icon without a background is 288dp, shown within a 192dp circle.
SPLASH, SPLASH_TILE = 288, 128
# A themed icon has one colour, where the faint lanes of the full icon would be lost.
MONOCHROME = {0.72: 0.8, 0.46: 0.62}


def android(logo: Logo, res: Path, canvas: dict[str, str]) -> dict[Path, str]:
    edge = (ADAPTIVE - SHOWN) / 2
    square = f"M0 0H{ADAPTIVE}V{ADAPTIVE}H0Z"
    scale, margin = SPLASH_TILE / logo.side, (SPLASH - SPLASH_TILE) / 2
    tile = rounded(margin, margin, SPLASH_TILE, SPLASH_TILE, logo.corner * scale)
    splash = gradient(tile, logo, margin, margin + SPLASH_TILE, SPLASH / 2) + "\n" + marks(logo, SPLASH, SPLASH_TILE)

    def colours(mode: str) -> str:
        return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- Generated from crates/ui/src/theme.rs by apps/mobile/scripts/gen_design.py. Do not edit. -->
<resources>
    <color name="splash_background">#{canvas[mode][4:]}</color>
</resources>
"""

    icon = adaptive("ic_launcher")
    return {
        res / "drawable/ic_launcher_background.xml":
            vector(ADAPTIVE, gradient(square, logo, edge, edge + SHOWN, ADAPTIVE / 2)),
        res / "drawable/ic_launcher_foreground.xml": vector(ADAPTIVE, marks(logo, ADAPTIVE, SHOWN)),
        res / "drawable/ic_launcher_monochrome.xml":
            vector(ADAPTIVE, marks(logo, ADAPTIVE, SHOWN, MONOCHROME)),
        res / "drawable/ic_splash.xml": vector(SPLASH, splash),
        res / "mipmap-anydpi/ic_launcher.xml": icon,
        res / "mipmap-anydpi/ic_launcher_round.xml": icon,
        res / "values/brand.xml": colours("light"),
        res / "values-night/brand.xml": colours("dark"),
    }


def srgb(colour: str) -> str:
    c = colour.lstrip("#")
    return "srgb:" + ",".join(f"{int(c[i:i + 2], 16) / 255:.5f}" for i in (0, 2, 4)) + ",1.00000"


def pretty(value: object) -> str:
    return json.dumps(value, indent=2, separators=(",", " : ")) + "\n"


def layer_svg(logo: Logo, shape: Shape) -> str:
    """One shape on the whole icon canvas, so that every layer lines up without offsets."""
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" '
            f'viewBox="0 0 {number(logo.side)} {number(logo.side)}">\n'
            f'  <path fill="#ffffff" d="{shape.path()}"/>\n</svg>\n')


def icon_composer(logo: Logo, icon: Path) -> dict[Path, str]:
    """Liquid Glass makes its own light, shadow and dark and tinted looks from these layers."""
    layers = [
        {"glass": True, "image-name": f"{s.name}.svg", "name": s.name, "opacity": s.alpha}
        for s in logo.shapes
    ]
    document = {
        "fill": {
            "linear-gradient": [srgb(logo.top), srgb(logo.bottom)],
            "orientation": {"start": {"x": 0.5, "y": 0}, "stop": {"x": 0.5, "y": 1}},
        },
        "groups": [{
            "layers": layers,
            "shadow": {"kind": "neutral", "opacity": 0.5},
            "translucency": {"enabled": True, "value": 0.4},
        }],
        "supported-platforms": {"squares": "shared"},
    }
    files = {icon / "icon.json": pretty(document)}
    files |= {icon / "Assets" / f"{s.name}.svg": layer_svg(logo, s) for s in logo.shapes}
    return files


def launch_assets(logo: Logo, catalog: Path, canvas: dict[str, str]) -> dict[Path, str]:
    info = {"author": "xcode", "version": 1}
    side = number(logo.side)
    tile = rounded(0, 0, logo.side, logo.side, logo.corner)
    shapes = "\n".join(
        f'  <path fill="#ffffff" fill-opacity="{number(s.alpha)}" d="{s.path()}"/>' for s in logo.shapes
    )
    drawing = f"""<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 {side} {side}">
  <defs><linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{logo.top}"/><stop offset="1" stop-color="{logo.bottom}"/></linearGradient></defs>
  <path fill="url(#bg)" d="{tile}"/>
{shapes}
</svg>
"""

    def colour(mode: str) -> dict:
        c = canvas[mode][4:]
        parts = {k: f"0x{c[i:i + 2]}" for k, i in (("red", 0), ("green", 2), ("blue", 4))}
        return {"color-space": "srgb", "components": {"alpha": "1.000", **parts}}

    colours = {
        "colors": [
            {"color": colour("light"), "idiom": "universal"},
            {
                "appearances": [{"appearance": "luminosity", "value": "dark"}],
                "color": colour("dark"),
                "idiom": "universal",
            },
        ],
        "info": info,
    }
    image = {
        "images": [{"filename": "logo.svg", "idiom": "universal"}],
        "info": info,
        "properties": {"preserves-vector-representation": True},
    }
    return {
        catalog / "Contents.json": pretty({"info": info}),
        catalog / "LaunchBackground.colorset/Contents.json": pretty(colours),
        catalog / "LaunchLogo.imageset/Contents.json": pretty(image),
        catalog / "LaunchLogo.imageset/logo.svg": drawing,
    }


def files(mobile: Path, source: Path, kotlin: Path, package: str,
          canvas: dict[str, str]) -> dict[Path, str]:
    """`canvas` holds the screens' ground in each mode, as Kotlin ARGB literals."""
    logo = read(source)
    ios = mobile / "iosApp/Tracklet"
    return {
        kotlin / "Logo.kt": compose(logo, package),
        **android(logo, mobile / "androidApp/src/main/res", canvas),
        **icon_composer(logo, ios / "AppIcon.icon"),
        **launch_assets(logo, ios / "Assets.xcassets", canvas),
    }

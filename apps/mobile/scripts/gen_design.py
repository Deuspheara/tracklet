#!/usr/bin/env python3
"""Writes what the apps take from the desktop app's sources, as the web app's `tokens.css` is:
the design system's colours from `crates/ui/src/theme.rs` and icons from the SVGs in
`assets/icons`; the layout's breakpoints and the panes' widths; the logo, the launcher icons and the launch screens from `assets/icon.svg`
(see `brand.py`).

Run from anywhere. `--check` fails when a generated file is out of date.
"""
import math
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

import brand

MOBILE = Path(__file__).resolve().parent.parent
ROOT = MOBILE.parent.parent
THEME = ROOT / "crates/ui/src/theme.rs"
OUT = MOBILE / "core/designsystem/src/androidMain/kotlin/app/tavren/tracklet/designsystem/generated"
PACKAGE = "app.tavren.tracklet.designsystem.generated"

# Names kept only for older desktop code.
ALIASES = {"bg", "surface", "hover", "selected", "border", "muted", "faint"}

# Kotlin name to source file in `assets/icons`.
ICONS = {
    "Inbox": ROOT / "assets/icons/tracklet/inbox.svg",
    "MyIssues": ROOT / "assets/icons/tracklet/focus.svg",
    "Star": ROOT / "assets/icons/tracklet/star.svg",
    "Switcher": ROOT / "assets/icons/lucide/chevrons-up-down.svg",
    "Search": ROOT / "assets/icons/tracklet/search.svg",
    "Compose": ROOT / "assets/icons/tracklet/square-pen.svg",
    "More": ROOT / "assets/icons/tracklet/ellipsis.svg",
    "Plus": ROOT / "assets/icons/tracklet/plus.svg",
    "Close": ROOT / "assets/icons/tracklet/x.svg",
    "Send": ROOT / "assets/icons/tracklet/arrow-up.svg",
    "Back": ROOT / "assets/icons/tracklet/chevron-left.svg",
    "ChevronDown": ROOT / "assets/icons/tracklet/chevron-down.svg",
    "CaretDown": ROOT / "assets/icons/tracklet/caret-down-filled.svg",
    "Issue": ROOT / "assets/icons/lucide/circle-dot.svg",
    "Menu": ROOT / "assets/icons/lucide/menu.svg",
    "Settings": ROOT / "assets/icons/lucide/settings.svg",
    "Projects": ROOT / "assets/icons/tracklet/box.svg",
    "Views": ROOT / "assets/icons/tracklet/layers.svg",
    "Teams": ROOT / "assets/icons/tracklet/users.svg",
    "Workspace": ROOT / "assets/icons/lucide/building-2.svg",
    "LogOut": ROOT / "assets/icons/lucide/log-out.svg",
    "Check": ROOT / "assets/icons/tracklet/check.svg",
    "Calendar": ROOT / "assets/icons/tracklet/calendar.svg",
    "Label": ROOT / "assets/icons/tracklet/tag.svg",
    "Estimate": ROOT / "assets/icons/tracklet/target.svg",
    "Cycle": ROOT / "assets/icons/tracklet/refresh-cw.svg",
    "Person": ROOT / "assets/icons/tracklet/circle-user-round.svg",
    "Agent": ROOT / "assets/icons/lucide/bot.svg",
    "Sparkles": ROOT / "assets/icons/lucide/sparkles.svg",
    "Bell": ROOT / "assets/icons/tracklet/bell.svg",
    "Mention": ROOT / "assets/icons/lucide/at-sign.svg",
    "Quote": ROOT / "assets/icons/lucide/quote.svg",
    "Heading": ROOT / "assets/icons/lucide/heading.svg",
    "List": ROOT / "assets/icons/lucide/list.svg",
    "ListNumbered": ROOT / "assets/icons/lucide/list-ordered.svg",
    "ListChecks": ROOT / "assets/icons/lucide/list-checks.svg",
    "Code": ROOT / "assets/icons/lucide/code.svg",
    "Camera": ROOT / "assets/icons/lucide/camera.svg",
    "Image": ROOT / "assets/icons/lucide/image.svg",
    "Comment": ROOT / "assets/icons/lucide/mail.svg",
    "Smile": ROOT / "assets/icons/tracklet/smile-plus.svg",
    "Link": ROOT / "assets/icons/tracklet/link.svg",
    "Paperclip": ROOT / "assets/icons/tracklet/paperclip.svg",
    "Archive": ROOT / "assets/icons/lucide/archive.svg",
    "FilePdf": ROOT / "assets/icons/lucide/file-text.svg",
    "FileImage": ROOT / "assets/icons/lucide/file-image.svg",
    "FileVideo": ROOT / "assets/icons/lucide/file-video-camera.svg",
    "FileAudio": ROOT / "assets/icons/lucide/file-headphone.svg",
    "FileSheet": ROOT / "assets/icons/lucide/file-spreadsheet.svg",
    "FileCode": ROOT / "assets/icons/lucide/file-code.svg",
    "FileArchive": ROOT / "assets/icons/lucide/file-archive.svg",
    "FileWords": ROOT / "assets/icons/lucide/file-type.svg",
    "FileBlank": ROOT / "assets/icons/lucide/file.svg",
    "File": ROOT / "assets/icons/tracklet/file-text.svg",
    "Import": ROOT / "assets/icons/lucide/download.svg",
    "Clock": ROOT / "assets/icons/tracklet/clock.svg",
    "PullRequest": ROOT / "assets/icons/lucide/git-pull-request.svg",
    "SubIssue": ROOT / "assets/icons/tracklet/corner-down-right.svg",
    "Filter": ROOT / "assets/icons/tracklet/list-filter.svg",
    "Pin": ROOT / "assets/icons/lucide/pin.svg",
    "Offline": ROOT / "assets/icons/lucide/wifi-off.svg",
    "Trash": ROOT / "assets/icons/lucide/trash-2.svg",
    "ChevronRight": ROOT / "assets/icons/lucide/chevron-right.svg",
    "Design": ROOT / "assets/icons/lucide/pen-tool.svg",
    "Video": ROOT / "assets/icons/lucide/play.svg",
    "Board": ROOT / "assets/icons/lucide/layout-dashboard.svg",
    "StatusBacklog": ROOT / "assets/icons/tracklet/status-backlog.svg",
    "StatusTodo": ROOT / "assets/icons/tracklet/status-todo.svg",
    "StatusProgress": ROOT / "assets/icons/tracklet/status-progress.svg",
    "StatusDone": ROOT / "assets/icons/tracklet/status-done.svg",
    "StatusCanceled": ROOT / "assets/icons/tracklet/status-canceled.svg",
    "PriorityNone": ROOT / "assets/icons/tracklet/priority-none.svg",
    "PriorityUrgent": ROOT / "assets/icons/tracklet/priority-urgent.svg",
    "PriorityHigh": ROOT / "assets/icons/tracklet/priority-high.svg",
    "PriorityMedium": ROOT / "assets/icons/tracklet/priority-medium.svg",
    "PriorityLow": ROOT / "assets/icons/tracklet/priority-low.svg",
}


def camel(name: str) -> str:
    head, *rest = name.split("_")
    return head + "".join(part.title() for part in rest)


def palette(source: str, mode: str) -> dict[str, str]:
    """The colours of `pub fn dark()` or `pub fn light()`, as Kotlin ARGB literals."""
    body = source.split(f"pub fn {mode}() -> Theme {{")[1].split("spacing: SPACING")[0]
    local: dict[str, str] = {}

    def colour(expression: str) -> str:
        if m := re.fullmatch(r"c\(0x([0-9a-fA-F]+)\)", expression):
            return f"0xFF{m[1].upper():0>6}"
        if m := re.fullmatch(r"ca\(0x([0-9a-fA-F]+), ([0-9.]+)\)", expression):
            return f"0x{round(float(m[2]) * 255):02X}{m[1].upper():0>6}"
        if expression in local:
            return local[expression]
        raise SystemExit(f'cannot read the colour "{expression}" ({mode})')

    for name, value in re.findall(r"let (\w+) = (c\(0x[0-9a-fA-F]+\));", body):
        local[name] = colour(value)
    # `let (a, b) = (c(..), ca(..));`, however rustfmt broke it over lines.
    for names, values in re.findall(r"let \(([\w,\s]+)\) =\s*\(([\s\S]+?)\);", body):
        calls = re.findall(r"ca?\(0x[0-9a-fA-F]+(?:, [0-9.]+)?\)", values)
        named = [name.strip() for name in names.split(",") if name.strip()]
        for name, value in zip(named, calls):
            local[name] = colour(value)
    colours: dict[str, str] = {}
    for line in body.split("colors: Colors {")[1].split("},")[0].splitlines():
        if m := re.fullmatch(r"(\w+)(?:: (.+))?,", line.strip()):
            if m[1] not in ALIASES:
                colours[m[1]] = colour(m[2] or m[1])
    if len(colours) < 30:
        raise SystemExit(f"only {len(colours)} colours found ({mode})")
    return colours


def colours_file() -> str:
    source = THEME.read_text()
    light, dark = palette(source, "light"), palette(source, "dark")
    fields = "\n".join(f"    val {camel(name)}: Color," for name in light)

    def block(name: str, values: dict[str, str]) -> str:
        rows = "\n".join(f"    {camel(k)} = Color({v})," for k, v in values.items())
        return f"val {name} = TrackletColors(\n{rows}\n)"

    return f"""// Generated from crates/ui/src/theme.rs by apps/mobile/scripts/gen_design.py. Do not edit.
package {PACKAGE}

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

/** The desktop theme's colour roles. */
@Immutable
data class TrackletColors(
{fields}
)

{block("LightColors", light)}

{block("DarkColors", dark)}
"""


MOTION = ROOT / "crates/ui/src/motion/mod.rs"
DURATIONS = ("FAST", "BASE", "SLOW", "EXIT_FAST", "EXIT_BASE")


def motion_file() -> str:
    """The desktop's durations: how long a change takes should not depend on the device."""
    source = MOTION.read_text()
    rows = []
    for name in DURATIONS:
        found = re.search(rf"pub const {name}: Duration = Duration::from_millis\((\d+)\);", source)
        if not found:
            raise SystemExit(f"{MOTION.name}: no duration {name}")
        kotlin = "".join(part.title() for part in name.split("_"))
        rows.append(f"    const val {kotlin} = {found[1]}")
    body = "\n".join(rows)
    return f"""// Generated from crates/ui/src/motion/mod.rs by apps/mobile/scripts/gen_design.py. Do not edit.
package {PACKAGE}

/** How long things take to appear and leave, in milliseconds. */
object Motion {{
{body}
}}
"""


# Google's window size classes, in dp (points on the iPad):
# https://developer.android.com/develop/ui/compose/layouts/adaptive/use-window-size-classes
BREAKPOINTS = {"MEDIUM": 600, "EXPANDED": 840, "LARGE": 1200, "EXTRA_LARGE": 1600, "MEDIUM_HEIGHT": 480}
WINDOW_STATE = ROOT / "crates/desktop/src/services/window_state.rs"
# The panes' widths, from the desktop app: token, its source and its constant there.
PANES = {
    "SIDEBAR_MIN": (WINDOW_STATE, "SIDEBAR_MIN"),
    "SIDEBAR_WIDTH": (WINDOW_STATE, "SIDEBAR_DEFAULT"),
    "SIDEBAR_MAX": (WINDOW_STATE, "SIDEBAR_MAX"),
    "RAIL_MIN": (WINDOW_STATE, "RAIL_MIN"),
    "RAIL_WIDTH": (WINDOW_STATE, "RAIL_DEFAULT"),
    "RAIL_MAX": (WINDOW_STATE, "RAIL_MAX"),
    "LIST_WIDTH": (THEME, "INBOX_COL_W"),
    "CONTENT_MAX": (THEME, "CONTENT_MAX"),
    "PALETTE_WIDTH": (THEME, "PALETTE_W"),
}
LAYOUT_KT = MOBILE / "core/presentation/src/commonMain/kotlin/app/tavren/tracklet/presentation/generated/LayoutTokens.kt"


def layout_tokens() -> dict[str, float]:
    """The breakpoints, then the desktop's pane widths."""
    tokens: dict[str, float] = dict(BREAKPOINTS)
    for token, (path, name) in PANES.items():
        found = re.search(rf"pub const {name}: f32 = ([0-9.]+);", path.read_text())
        if not found:
            raise SystemExit(f"{path.name}: no constant {name}")
        tokens[token] = float(found[1])
    return tokens


LAYOUT_DOC = "Where a window's layout changes (Google's window size classes) and the panes' widths (the desktop app's)"


def layout_kotlin() -> str:
    rows = "\n".join(f"    const val {name} = {number(value)}f" for name, value in layout_tokens().items())
    return f"""// Generated from crates/desktop and crates/ui by apps/mobile/scripts/gen_design.py. Do not edit.
package app.tavren.tracklet.presentation.generated

/** {LAYOUT_DOC}, in dp or points. */
object LayoutTokens {{
{rows}
}}
"""


def layout_swift() -> str:
    def name(token: str) -> str:
        first, *rest = token.lower().split("_")
        return first + "".join(part.title() for part in rest)
    rows = "\n".join(f"    static let {name(token)}: CGFloat = {number(value)}" for token, value in layout_tokens().items())
    return f"""// Generated from crates/desktop and crates/ui by apps/mobile/scripts/gen_design.py. Do not edit.
import CoreGraphics

/// {LAYOUT_DOC}, in points.
enum LayoutTokens {{
{rows}
}}
"""


def number(value: float) -> str:
    return f"{value:.3f}".rstrip("0").rstrip(".") or "0"


def circle(cx: float, cy: float, r: float) -> str:
    return (f"M{number(cx - r)} {number(cy)}a{number(r)} {number(r)} 0 1 0 {number(2 * r)} 0"
            f"a{number(r)} {number(r)} 0 1 0 {number(-2 * r)} 0z")


def dashed_circle(cx: float, cy: float, r: float, dash: float, gap: float) -> str:
    """Compose strokes have no dash pattern, so each dash is its own arc."""
    around = 2 * math.pi * r
    count = max(1, round(around / (dash + gap)))
    step = 2 * math.pi / count
    sweep = step * dash / (dash + gap)
    parts = []
    for i in range(count):
        a, b = i * step, i * step + sweep
        parts.append(f"M{number(cx + r * math.cos(a))} {number(cy + r * math.sin(a))}"
                     f"A{number(r)} {number(r)} 0 0 1 {number(cx + r * math.cos(b))} {number(cy + r * math.sin(b))}")
    return "".join(parts)


def rect(x: float, y: float, w: float, h: float, r: float) -> str:
    r = min(r, w / 2, h / 2)
    if r <= 0:
        return f"M{number(x)} {number(y)}h{number(w)}v{number(h)}h{number(-w)}z"
    arc = f"a{number(r)} {number(r)} 0 0 1"
    return (f"M{number(x + r)} {number(y)}h{number(w - 2 * r)}{arc} {number(r)} {number(r)}"
            f"v{number(h - 2 * r)}{arc} {number(-r)} {number(r)}h{number(2 * r - w)}"
            f"{arc} {number(-r)} {number(-r)}v{number(2 * r - h)}{arc} {number(r)} {number(-r)}z")


def shapes(path: Path) -> tuple[list[float], list[str]]:
    """The view box of an SVG and one Kotlin `shape(...)` call per element."""
    root = ET.parse(path).getroot()
    box = [float(v) for v in root.attrib["viewBox"].split()]
    calls = []
    for element in root:
        tag = element.tag.split("}")[-1]
        a = {**root.attrib, **element.attrib}
        num = lambda key, default=0.0: float(element.attrib.get(key, default))
        if tag == "path":
            data = element.attrib["d"]
        elif tag == "circle":
            if dash := element.attrib.get("stroke-dasharray"):
                on, off = (float(v) for v in dash.split())
                data = dashed_circle(num("cx"), num("cy"), num("r"), on, off)
            else:
                data = circle(num("cx"), num("cy"), num("r"))
        elif tag == "rect":
            data = rect(num("x"), num("y"), num("width"), num("height"), num("rx"))
        elif tag == "line":
            data = f"M{number(num('x1'))} {number(num('y1'))}L{number(num('x2'))} {number(num('y2'))}"
        elif tag in ("polyline", "polygon"):
            points = element.attrib["points"].split()
            data = f"M{points[0]} {points[1]}L" + " ".join(points[2:]) + ("z" if tag == "polygon" else "")
        else:
            raise SystemExit(f"{path.name}: <{tag}> is not supported")
        args = [f'"{data}"']
        if a.get("fill", "none") != "none":
            args.append(f"fill = {float(a.get('fill-opacity', 1))}f")
        if a.get("stroke", "none") != "none":
            args.append(f"stroke = {float(a.get('stroke-width', 1))}f")
        if a.get("fill-rule") == "evenodd":
            args.append("evenOdd = true")
        calls.append(f"shape({', '.join(args)})")
    return box, calls


def icons_file() -> str:
    entries = []
    for name, path in ICONS.items():
        (left, top, size, _), calls = shapes(path)
        origin = f", left = {number(left)}f, top = {number(top)}f" if left or top else ""
        body = "\n".join(f"            {call}" for call in calls)
        entries.append(f"""    val {name}: ImageVector by lazy {{
        icon("{name}", {number(size)}f{origin}) {{
{body}
        }}
    }}""")
    joined = "\n\n".join(entries)
    return f"""// Generated from assets/icons by apps/mobile/scripts/gen_design.py. Do not edit.
package {PACKAGE}

import androidx.compose.ui.graphics.vector.ImageVector
import app.tavren.tracklet.designsystem.icon
import app.tavren.tracklet.designsystem.shape

/** The product's glyphs, tinted where they are drawn. */
object TrackletIcons {{
{joined}
}}
"""


IOS = MOBILE / "iosApp/Tracklet/Generated"
# The glyphs that are Tracklet's own; the iOS app takes everything else from SF Symbols.
IOS_ICONS = [name for name in ICONS if name.startswith(("Status", "Priority"))]


def swift_palette() -> str:
    source = THEME.read_text()
    light, dark = palette(source, "light"), palette(source, "dark")
    rows = "\n".join(f"    static let {camel(name)} = Color(light: {light[name]}, dark: {dark[name]})" for name in light)
    return f"""// Generated from crates/ui/src/theme.rs by apps/mobile/scripts/gen_design.py. Do not edit.
import SwiftUI

/// The desktop theme's colour roles, each in the light or dark of where it is drawn.
enum Palette {{
{rows}
}}
"""


def ios_files() -> dict[Path, str]:
    catalog = IOS / "Glyphs.xcassets"
    info = '{\n  "info" : { "author" : "xcode", "version" : 1 }\n}\n'
    files = {IOS / "Palette.swift": swift_palette(), IOS / "LayoutTokens.swift": layout_swift(), catalog / "Contents.json": info}
    for name in IOS_ICONS:
        asset = catalog / f"{name}.imageset"
        files[asset / "glyph.svg"] = ICONS[name].read_text()
        files[asset / "Contents.json"] = """{
  "images" : [ { "filename" : "glyph.svg", "idiom" : "universal" } ],
  "info" : { "author" : "xcode", "version" : 1 },
  "properties" : { "preserves-vector-representation" : true, "template-rendering-intent" : "template" }
}
"""
    return files


def main() -> None:
    source = THEME.read_text()
    canvas = {mode: palette(source, mode)["canvas"] for mode in ("light", "dark")}
    files = {OUT / "Colors.kt": colours_file(), OUT / "Icons.kt": icons_file(), OUT / "Motion.kt": motion_file(),
             LAYOUT_KT: layout_kotlin()}
    files |= brand.files(MOBILE, ROOT / "assets/icon.svg", OUT, PACKAGE, canvas)
    files |= ios_files()
    if "--check" in sys.argv:
        stale = [p for p, text in files.items() if not p.exists() or p.read_text() != text]
        if stale:
            raise SystemExit("out of date, run apps/mobile/scripts/gen_design.py: "
                             + ", ".join(str(p.relative_to(ROOT)) for p in stale))
        return
    for path, text in files.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        print("wrote", path.relative_to(ROOT))


if __name__ == "__main__":
    main()

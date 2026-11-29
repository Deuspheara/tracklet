#!/usr/bin/env python3
"""Makes assets/fonts/Inter-{Regular,Italic}450.ttf from the Inter 4.0 release.

Needs fontTools and the unpacked release (https://github.com/rsms/inter/releases/tag/v4.0):

    python3 scripts/inter_450.py <release dir> assets/fonts

The instance at weight 450 takes the names, weight class and style bits of the 400 static cut
(`extras/ttf` of the release), so that the text system picks it for weight 400.
"""
import pathlib
import sys

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

release, out = (pathlib.Path(a) for a in sys.argv[1:3])
for variable, static, name in [
    ("InterVariable.ttf", "Inter-Regular.ttf", "Inter-Regular450.ttf"),
    ("InterVariable-Italic.ttf", "Inter-Italic.ttf", "Inter-Italic450.ttf"),
]:
    font = instancer.instantiateVariableFont(TTFont(release / variable), {"wght": 450, "opsz": 14})
    ref = TTFont(release / "extras" / "ttf" / static)
    font["name"] = ref["name"]
    font["OS/2"].usWeightClass = ref["OS/2"].usWeightClass
    font["OS/2"].fsSelection = ref["OS/2"].fsSelection
    font["head"].macStyle = ref["head"].macStyle
    if "STAT" in font:
        del font["STAT"]
    font.recalcTimestamp = False
    font.save(out / name)
    print(out / name)

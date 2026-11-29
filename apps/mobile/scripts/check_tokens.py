#!/usr/bin/env python3
"""Fails on a raw colour or duration outside the design system: screens take both from its tokens,
as the desktop's `scripts/lint_tokens.sh` asks of the desktop."""
import re
import sys
from pathlib import Path

MOBILE = Path(__file__).resolve().parent.parent
NAMED = "Black|White|Red|Green|Blue|Gray|Yellow|Cyan|Magenta|DarkGray|LightGray"
RULES = [
    (re.compile(rf"\bColor\(0x|\bColor\.({NAMED})\b"), "a raw colour: use Tracklet.colors"),
    (re.compile(r"\btween(<[^>]*>)?\(\s*\d|\bdurationMillis\s*=\s*\d"), "a raw duration: use Motion"),
]


def main() -> None:
    found = []
    for folder in ("feature", "shared/src", "androidApp/src"):
        for path in sorted((MOBILE / folder).rglob("*.kt")):
            if "build" in path.parts or any(part.endswith("Test") for part in path.parts):
                continue
            for number, line in enumerate(path.read_text().splitlines(), 1):
                found += [f"{path.relative_to(MOBILE)}:{number}: {why}" for rule, why in RULES if rule.search(line)]
    if found:
        sys.exit("\n".join(found))


if __name__ == "__main__":
    main()

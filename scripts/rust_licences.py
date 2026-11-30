#!/usr/bin/env python3
"""Writes the licence texts of the Rust libraries a program is built from, for the ones that ask
that a copy travel with it. scripts/bundle.sh puts the result in the Mac app.

usage: python3 -I scripts/rust_licences.py <package> <target triple> <out.txt>
"""
import json
import os
import subprocess
import sys

NAMES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")


def main(package, target, out):
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target]))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    own = set(meta["workspace_members"])
    roots = [i for i in own if packages[i]["name"] == package]
    if not roots:
        sys.exit(f"no package named {package}")
    seen, todo = set(), roots[:]
    while todo:
        current = todo.pop()
        if current in seen:
            continue
        seen.add(current)
        for dep in nodes[current]["deps"]:
            # What the program contains: not what only builds or tests it.
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                todo.append(dep["pkg"])

    # The same text is printed once, under everything it covers.
    texts, silent = {}, []
    libraries = sorted((packages[i] for i in seen - own), key=lambda p: (p["name"], p["version"]))
    for p in libraries:
        folder = os.path.dirname(p["manifest_path"])
        named = f'{p["name"]} {p["version"]} ({p.get("license") or "see below"})'
        files = sorted(f for f in os.listdir(folder)
                       if f.upper().startswith(NAMES) and os.path.isfile(os.path.join(folder, f)))
        if not files:
            authors = ", ".join(p.get("authors") or [])
            silent.append(named + (f", by {authors}" if authors else ""))
        for name in files:
            with open(os.path.join(folder, name), encoding="utf-8", errors="replace") as f:
                texts.setdefault(f.read().strip(), []).append(named)

    with open(out, "w", encoding="utf-8") as f:
        f.write(f"Libraries in this program ({len(libraries)}) and their licences.\n")
        for text, covered in sorted(texts.items(), key=lambda item: item[1][0]):
            f.write("\n" + "=" * 78 + "\n" + "\n".join(dict.fromkeys(covered)) + "\n\n" + text + "\n")
        if silent:
            f.write("\n" + "=" * 78 + "\nPublished without a licence file, under the licence named:\n")
            f.write("\n".join(silent) + "\n")
    print(f"{out}: {len(libraries)} libraries, {len(texts)} texts, {len(silent)} without a file")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])

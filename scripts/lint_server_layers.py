#!/usr/bin/env python3
"""Layer lint for the server (see docs/CODE_STRUCTURE.md, "Server").

- A file that registers routes or takes a request holds no SQL: queries live in a `store`.
- Only `authz` tests a role.
- A `store` or `pg` module knows nothing about routes.
- Crates depend one way: model <- sync_server <- server <- worker.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SERVER = ROOT / "crates/server/src"

HANDLER = re.compile(r"\.route\(|routes!\(|State\(\w+\): State<|\bws: Workspace\b|\b\w+: Authed,")
SQL = re.compile(r"\bsqlx::query")
ROLE = re.compile(r"\bctx\.role\b|\bRole::|\brole\s*(==|!=|<=|>=|<|>)\s*\d")
ROUTING = re.compile(r"\baxum::|\bcrate::web\b")
# What each crate may depend on among these four.
CHAIN = ["model", "sync_server", "server", "worker"]


def is_store(path: Path) -> bool:
    return path.stem in ("store", "pg") or "store" in path.parts


def check_sources() -> list[str]:
    bad = []
    for path in sorted(SERVER.rglob("*.rs")):
        text = path.read_text()
        name = path.relative_to(ROOT)
        if HANDLER.search(text) and SQL.search(text):
            bad.append(f"SQL in a route file, move it to a store: {name}")
        if path != SERVER / "authz.rs" and ROLE.search(text):
            bad.append(f"role test outside authz: {name}")
        if is_store(path.relative_to(SERVER)) and ROUTING.search(text):
            bad.append(f"a store knows about routes: {name}")
    return bad


def dependencies(crate: str) -> set[str]:
    """The names in a crate's `[dependencies]` (the python of a Mac has no `tomllib`)."""
    used, inside = set(), False
    for line in (ROOT / "crates" / crate / "Cargo.toml").read_text().splitlines():
        if line.startswith("["):
            inside = line.strip() == "[dependencies]"
            if line.startswith("[dependencies."):
                used.add(line.strip()[len("[dependencies.") : -1])
        elif inside and (name := re.match(r"[\w-]+", line)):
            used.add(name.group())
    return used


def check_crates() -> list[str]:
    bad = []
    for at, crate in enumerate(CHAIN):
        used = dependencies(crate)
        for above in CHAIN[at + 1 :]:
            if above in used:
                bad.append(f"crate {crate} must not depend on {above}")
    return bad


if __name__ == "__main__":
    found = check_sources() + check_crates()
    for line in found:
        print(line)
    sys.exit(1 if found else 0)

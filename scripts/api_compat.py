#!/usr/bin/env python3
"""Fail when an API stops understanding what its callers already know (ADR 0024, ADR 0027).

    scripts/api_compat.py --base <git ref>     compare each description with that commit's
    scripts/api_compat.py --self-test          check the rules themselves

The descriptions: apps/web/openapi.json (`/api/web`, what installed apps call) and
docs/api/v1.openapi.json (`/api/v1`, what agents, scripts and connected apps call). One that the
base commit does not have yet has nothing to keep.

Breaking, in what an app sends: an operation or parameter that is gone, one that became required,
a body field that is gone or newly required, a narrower type, an accepted value that is gone.
Breaking, in what it receives: an operation, status or field that is gone, a field no longer
always sent or now possibly null, a type it has not seen. Adding is not breaking: apps ignore
fields and values they do not know.

A deliberate retirement is written, one finding per line, in scripts/api_retired.txt: as printed
for apps/web/openapi.json, and prefixed with "docs/api/v1.openapi.json: " for the public API.
"""
from __future__ import annotations

import argparse
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DESCRIPTION = "apps/web/openapi.json"
PUBLIC = "docs/api/v1.openapi.json"
# Each description, and what goes before its findings (in scripts/api_retired.txt too).
DESCRIPTIONS = ((DESCRIPTION, ""), (PUBLIC, f"{PUBLIC}: "))
RETIRED = ROOT / "scripts" / "api_retired.txt"
METHODS = ("get", "put", "post", "delete", "patch", "head", "options")


class Comparison:
    def __init__(self, old: dict, new: dict):
        self.old = old
        self.new = new
        self.found: list[str] = []
        self.seen: set[tuple] = set()

    def say(self, where: str, what: str) -> None:
        line = f"{where}: {what}"
        if line not in self.found:
            self.found.append(line)

    def run(self) -> list[str]:
        for path, item in self.old.get("paths", {}).items():
            for method in METHODS:
                if method not in item:
                    continue
                where = f"{method.upper()} {path}"
                now = self.new.get("paths", {}).get(path, {}).get(method)
                if now is None:
                    self.say(where, "removed")
                else:
                    self.operation(where, item[method], now)
        return self.found

    def operation(self, where: str, old: dict, new: dict) -> None:
        before = {(p["in"], p["name"]): p for p in old.get("parameters", [])}
        after = {(p["in"], p["name"]): p for p in new.get("parameters", [])}
        for key, parameter in before.items():
            name = f"{where} {key[0]} parameter {key[1]}"
            if key not in after:
                self.say(name, "removed")
                continue
            if after[key].get("required") and not parameter.get("required"):
                self.say(name, "now required")
            self.schema(name, parameter.get("schema", {}), after[key].get("schema", {}), sent=True)
        for key, parameter in after.items():
            if key not in before and parameter.get("required"):
                self.say(f"{where} {key[0]} parameter {key[1]}", "new and required")

        sent, now_sent = old.get("requestBody"), new.get("requestBody")
        if now_sent and now_sent.get("required") and not (sent or {}).get("required"):
            self.say(f"{where} body", "now required")
        if sent:
            self.content(f"{where} body", sent, now_sent or {}, sent=True)

        for status, answer in old.get("responses", {}).items():
            if not status.startswith(("2", "3")):
                continue
            now = new.get("responses", {}).get(status)
            if now is None:
                self.say(f"{where} {status}", "no longer answered")
            else:
                self.content(f"{where} {status}", answer, now, sent=False)

    def content(self, where: str, old: dict, new: dict, sent: bool) -> None:
        for media, body in old.get("content", {}).items():
            now = new.get("content", {}).get(media)
            if now is None:
                self.say(where, f"no longer {media}")
            else:
                self.schema(where, body.get("schema", {}), now.get("schema", {}), sent)

    def resolve(self, document: dict, schema: dict) -> tuple[dict, bool, str]:
        """The schema meant, whether it may be null, and the component it came from."""
        nullable, name = False, ""
        while True:
            if "$ref" in schema:
                name = schema["$ref"].rsplit("/", 1)[-1]
                schema = document["components"]["schemas"][name]
                continue
            variants = schema.get("oneOf") or schema.get("anyOf")
            if variants:
                others = [v for v in variants if v.get("type") != "null"]
                if len(others) < len(variants):
                    nullable = True
                if len(others) == 1:
                    schema = others[0]
                    continue
                schema = {**schema, "oneOf": others}
            if "allOf" in schema:
                merged: dict = {"type": "object", "properties": {}, "required": []}
                for part in schema["allOf"]:
                    part, _, _ = self.resolve(document, part)
                    merged["properties"].update(part.get("properties", {}))
                    merged["required"] += part.get("required", [])
                    if "oneOf" in part:
                        merged["oneOf"] = part["oneOf"]
                schema = merged
            types = schema.get("type")
            if isinstance(types, list) and "null" in types:
                nullable = True
                rest = [t for t in types if t != "null"]
                schema = {**schema, "type": rest[0] if len(rest) == 1 else rest}
            return schema, nullable, name

    def schema(self, where: str, old: dict, new: dict, sent: bool) -> None:
        old, old_null, old_name = self.resolve(self.old, old)
        new, new_null, new_name = self.resolve(self.new, new)
        if old_name and new_name:
            key = (old_name, new_name, sent)
            if key in self.seen:
                return
            self.seen.add(key)
            where = f"{old_name} ({'sent' if sent else 'received'})"

        if sent and old_null and not new_null:
            self.say(where, "may no longer be null")
        if not sent and new_null and not old_null:
            self.say(where, "may now be null")

        kinds = lambda s: set([s["type"]] if isinstance(s.get("type"), str) else s.get("type", []))
        before, after = kinds(old), kinds(new)
        # What is accepted may widen, what is answered may narrow; no type means anything.
        wider, narrower = (after, before) if sent else (before, after)
        if (wider and not narrower) or (wider and not narrower <= wider):
            self.say(where, f"type {sorted(before) or 'any'} became {sorted(after) or 'any'}")
            return
        if old.get("format") != new.get("format"):
            self.say(where, f"format {old.get('format')} became {new.get('format')}")

        if sent and "enum" in new:
            gone = [v for v in old.get("enum", []) if v not in new["enum"]]
            if gone:
                self.say(where, f"no longer accepts {gone}")
            if "enum" not in old and before:
                self.say(where, "now accepts only listed values")

        self.properties(where, old, new, sent)
        if "items" in old:
            self.schema(f"{where}[]", old["items"], new.get("items", {}), sent)
        if isinstance(old.get("additionalProperties"), dict):
            self.schema(
                f"{where}{{}}",
                old["additionalProperties"],
                new.get("additionalProperties") or {},
                sent,
            )
        self.variants(where, old, new, sent)

    def properties(self, where: str, old: dict, new: dict, sent: bool) -> None:
        before, after = old.get("properties", {}), new.get("properties", {})
        required, now_required = set(old.get("required", [])), set(new.get("required", []))
        for name, property_ in before.items():
            if name not in after:
                self.say(f"{where}.{name}", "removed")
                continue
            if not sent and name in required and name not in now_required:
                self.say(f"{where}.{name}", "no longer always sent")
            self.schema(f"{where}.{name}", property_, after[name], sent)
        if sent:
            for name in sorted(now_required - required):
                self.say(f"{where}.{name}", "now required")

    def variants(self, where: str, old: dict, new: dict, sent: bool) -> None:
        if "oneOf" not in old:
            return
        before = self.tagged(self.old, old["oneOf"])
        after = self.tagged(self.new, new.get("oneOf", [new]))
        for tag, variant in before.items():
            if tag in after:
                self.schema(f"{where}<{tag}>", variant, after[tag], sent)
            elif sent:
                self.say(f"{where}<{tag}>", "no longer accepted")

    def tagged(self, document: dict, variants: list) -> dict:
        """Each variant under the value that tells it apart, else its place in the list."""
        named = {}
        for place, variant in enumerate(variants):
            schema, _, name = self.resolve(document, variant)
            tags = [
                f"{key}={prop['enum'][0]}"
                for key, prop in schema.get("properties", {}).items()
                if len(prop.get("enum", [])) == 1
            ]
            if not tags and len(schema.get("enum", [])) >= 1:
                tags = [",".join(map(str, schema["enum"]))]
            if not tags and len(schema.get("required", [])) == 1:
                tags = [schema["required"][0]]
            named[tags[0] if tags else name or str(place)] = variant
        return named


def compare(old: dict, new: dict) -> list[str]:
    return Comparison(old, new).run()


def self_test() -> None:
    def api(request: dict, response: dict, parameters: list | None = None) -> dict:
        body = lambda s: {"content": {"application/json": {"schema": s}}}
        return {
            "paths": {
                "/a": {
                    "post": {
                        "parameters": parameters or [],
                        "requestBody": {**body(request), "required": True},
                        "responses": {"200": body(response)},
                    }
                }
            }
        }

    def obj(required: list, **properties: dict) -> dict:
        return {"type": "object", "properties": properties, "required": required}

    text, number = {"type": "string"}, {"type": "integer"}
    maybe = {"type": ["string", "null"]}
    base = api(obj(["a"], a=text, b=maybe), obj(["x"], x=text, y=text))
    allowed = [
        api(obj(["a"], a=text, b=maybe, c=text), obj(["x"], x=text, y=text, z=number)),
        api(obj([], a=maybe, b=maybe), obj(["x", "y"], x=text, y=text)),
    ]
    refused = {
        "now required": api(obj(["a", "b"], a=text, b=maybe), obj(["x"], x=text, y=text)),
        "removed": api(obj(["a"], a=text, b=maybe), obj(["x"], x=text)),
        "may now be null": api(obj(["a"], a=text, b=maybe), obj(["x"], x=maybe, y=text)),
        "may no longer be null": api(obj(["a"], a=text, b=text), obj(["x"], x=text, y=text)),
        "no longer always sent": api(obj(["a"], a=text, b=maybe), obj([], x=text, y=text)),
        "type": api(obj(["a"], a=number, b=maybe), obj(["x"], x=text, y=text)),
        "new and required": api(
            obj(["a"], a=text, b=maybe),
            obj(["x"], x=text, y=text),
            [{"in": "query", "name": "q", "required": True, "schema": text}],
        ),
    }
    for new in allowed:
        assert compare(base, new) == [], compare(base, new)
    for words, new in refused.items():
        found = compare(base, new)
        assert any(words in line for line in found), (words, found)
    assert compare(base, {"paths": {}}) == ["POST /a: removed"]
    colour = lambda *v: api({"type": "string", "enum": list(v)}, text)
    assert compare(colour("red", "blue"), colour("red")) != []
    assert compare(colour("red"), colour("red", "blue")) == []
    print("api_compat: the rules hold")


def described_at(ref: str, description: str) -> dict | None:
    resolved = subprocess.run(
        ["git", "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    if resolved.returncode != 0:
        sys.exit(f"api_compat: no commit {ref!r}")
    shown = subprocess.run(
        ["git", "show", f"{resolved.stdout.strip()}:{description}"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    return json.loads(shown.stdout) if shown.returncode == 0 else None


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--base", help="the commit whose description apps were built against")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
    if not args.base:
        if args.self_test:
            return
        parser.error("--base is needed")
    # A branch pushed for the first time names no commit before it.
    ref = "HEAD^" if set(args.base) == {"0"} else args.base
    retired = set()
    if RETIRED.exists():
        retired = {
            line.strip()
            for line in RETIRED.read_text().splitlines()
            if line.strip() and not line.startswith("#")
        }
    failed = False
    for description, prefix in DESCRIPTIONS:
        old = described_at(ref, description)
        if old is None:
            print(f"api_compat: {ref} has no {description}: nothing to keep")
            continue
        new = json.loads((ROOT / description).read_text())
        found = [prefix + line for line in compare(old, new)]
        breaking = [line for line in found if line not in retired]
        if breaking:
            failed = True
            print(f"api_compat: {description} breaks callers built against {ref} (docs/adr/0024):")
            for line in breaking:
                print(f"  {line}")
        else:
            print(f"api_compat: {description}: nothing its callers know is gone since {ref}")
    if failed:
        sys.exit(1)


if __name__ == "__main__":
    main()

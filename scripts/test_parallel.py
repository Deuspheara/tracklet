#!/usr/bin/env python3
"""`cargo test`, with the desktop and ui tests spread over several processes.

Their tests boot a whole window and take turns on one lock inside a process, so one binary runs
them one at a time. Their files are per process or per run, so several processes can run side by
side. Tests that assert how long something takes run afterwards, one at a time. Every other test
binary runs alone, as under `cargo test`; doc tests run at the end. Each process gets a temporary
folder of its own, removed afterwards: the tests leave databases behind, and a later process with
the same id would find them.

Usage: scripts/test_parallel.py [--jobs N] [--filter NAME] [cargo package args]
       scripts/test_parallel.py --workspace
       scripts/test_parallel.py -p desktop -p ui
"""

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

SPREAD = {"desktop", "ui"}
# Binaries with fewer tests are not worth the extra processes.
SPREAD_FROM = 60
# Tests that assert a duration: a busy machine fails them. Add new ones here.
TIMED = {
    "ui_thread_work_at_10k_issues",
    "ten_thousand_rows_stay_responsive",
    "a_large_view_is_analysed_off_the_ui_thread",
    "ten_thousand_issues_aggregate_quickly",
}
RESULT = re.compile(r"^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", re.M)


def build(cargo_args):
    """The test executables as (package, directory, path)."""
    cmd = ["cargo", "test", "--no-run", "--message-format=json-render-diagnostics", *cargo_args]
    done = subprocess.run(cmd, stdout=subprocess.PIPE, text=True)
    if done.returncode != 0:
        sys.exit(done.returncode)
    found = []
    for line in done.stdout.splitlines():
        message = json.loads(line)
        if message.get("reason") != "compiler-artifact" or not message["profile"]["test"]:
            continue
        if not message.get("executable"):
            continue
        directory = os.path.dirname(message["manifest_path"])
        found.append((os.path.basename(directory), directory, message["executable"]))
    return found


def names(binary):
    _, directory, path = binary
    listed = subprocess.run(
        [path, "--list", "--format", "terse"], cwd=directory, capture_output=True, text=True
    )
    if listed.returncode != 0:
        sys.exit(f"could not list the tests of {path}\n{listed.stderr}")
    return [l.removesuffix(": test") for l in listed.stdout.splitlines() if l.endswith(": test")]


def run(binary, args):
    _, directory, path = binary
    with tempfile.TemporaryDirectory(prefix="tracklet-tests-") as scratch:
        env = {**os.environ, "CARGO_MANIFEST_DIR": directory, "TMPDIR": scratch}
        done = subprocess.run(
            [path, *args], cwd=directory, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT
        )
    return path, done.returncode, done.stdout.decode(errors="replace")


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--jobs", type=int, default=max(2, (os.cpu_count() or 4) * 3 // 5))
    parser.add_argument("--filter", default="")
    options, cargo_args = parser.parse_known_args()
    started = time.monotonic()
    binaries = build(cargo_args)

    alone, batches, timed = [], [], []
    for binary in binaries:
        tests = [n for n in names(binary) if options.filter in n]
        if binary[0] in SPREAD and len(tests) >= SPREAD_FROM:
            slow = [n for n in tests if n.rsplit("::", 1)[-1] in TIMED]
            if slow:
                timed.append((binary, ["--test-threads=1", "--exact", *slow]))
                tests = [n for n in tests if n not in slow]
            # Several small batches per process slot, so one slow batch does not hold the rest.
            count = options.jobs * 4
            batches += [(binary, ["--exact", *tests[i::count]]) for i in range(count) if tests[i::count]]
        else:
            alone.append((binary, [options.filter] if options.filter else []))

    results = [run(*job) for job in alone]
    with ThreadPoolExecutor(options.jobs) as pool:
        results += list(pool.map(lambda job: run(*job), batches))
    results += [run(*job) for job in timed]

    totals, failed = [0, 0, 0], False
    for path, code, output in results:
        for counts in RESULT.findall(output):
            totals = [t + int(c) for t, c in zip(totals, counts)]
        if code != 0:
            failed = True
            print(f"\n--- {path} exited {code}\n{output}")

    if not options.filter:
        docs = subprocess.run(["cargo", "test", "--doc", *cargo_args])
        failed = failed or docs.returncode != 0

    passed, broken, ignored = totals
    print(
        f"\n{passed} passed, {broken} failed, {ignored} ignored "
        f"in {time.monotonic() - started:.0f} s"
    )
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""`cargo test`, with the desktop and ui tests spread over several processes.

Their tests boot a whole window and take turns on one lock inside a process, so one binary runs
them one at a time. Their files are per process or per run, so several processes can run side by
side. Tests that assert how long something takes run afterwards, one at a time. Every other test
binary runs alone, as under `cargo test`; doc tests run at the end. Each process gets a temporary
folder of its own, removed afterwards: the tests leave databases behind, and a later process with
the same id would find them.

`--shard K/N` runs every N-th test from the K-th on, so N machines share one run (CI). `--timed
skip` leaves out the tests that assert a duration and `--timed only` runs just them (the nightly
run). `--times FILE` writes how long each test took, slowest first, and prints the slowest; the
tests then run one at a time inside each process, so a test's time is its own.

Usage: scripts/test_parallel.py [--jobs N] [--filter NAME] [--shard K/N] [--timed with|skip|only]
                                [--no-doc] [--times FILE] [cargo package args]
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
# libtest's JSON output with each test's duration: unstable, so it needs RUSTC_BOOTSTRAP.
REPORT = ["-Z", "unstable-options", "--format", "json", "--report-time", "--test-threads=1"]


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


def run(binary, args, report):
    _, directory, path = binary
    with tempfile.TemporaryDirectory(prefix="tracklet-tests-") as scratch:
        env = {**os.environ, "CARGO_MANIFEST_DIR": directory, "TMPDIR": scratch}
        if report:
            env["RUSTC_BOOTSTRAP"] = "1"
            args = [*REPORT, *args]
        done = subprocess.run(
            [path, *args], cwd=directory, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT
        )
    return path, done.returncode, done.stdout.decode(errors="replace")


def read_report(output, times):
    """The counts of a JSON report, its durations added to `times`, and what failed said."""
    counts, said = [0, 0, 0], []
    for line in output.splitlines():
        try:
            event = json.loads(line)
        except ValueError:
            said.append(line)
            continue
        if event.get("type") == "suite" and "passed" in event:
            counts = [counts[0] + event["passed"], counts[1] + event["failed"], counts[2] + event["ignored"]]
        elif event.get("type") == "test" and "exec_time" in event:
            times.append((event["exec_time"], event["name"]))
        if event.get("event") == "failed" and event.get("type") == "test":
            said.append(f"---- {event['name']} ----\n{event.get('stdout', '')}")
    return counts, "\n".join(said)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--jobs", type=int, default=max(2, (os.cpu_count() or 4) * 3 // 5))
    parser.add_argument("--filter", default="")
    parser.add_argument("--shard", default="1/1")
    parser.add_argument("--timed", choices=["with", "skip", "only"], default="with")
    parser.add_argument("--no-doc", action="store_true")
    parser.add_argument("--times", metavar="FILE")
    options, cargo_args = parser.parse_known_args()
    shard, shards = (int(n) for n in options.shard.split("/"))
    if not 1 <= shard <= shards:
        sys.exit(f"--shard {options.shard}: K/N with 1 <= K <= N")
    report = options.times is not None
    started = time.monotonic()
    binaries = build(cargo_args)

    alone, batches, timed = [], [], []
    for binary in binaries:
        tests = [n for n in names(binary) if options.filter in n]
        slow = [n for n in tests if n.rsplit("::", 1)[-1] in TIMED]
        tests = [n for n in tests if n not in slow]
        spread = binary[0] in SPREAD and len(tests) >= SPREAD_FROM
        # Every machine takes every N-th test: neighbours share a file and often a cost.
        tests, slow = tests[shard - 1 :: shards], slow[shard - 1 :: shards]
        if options.timed != "skip" and slow:
            timed.append((binary, ["--test-threads=1", "--exact", *slow]))
        if options.timed == "only" or not tests:
            continue
        if spread:
            # Several small batches per process slot, so one slow batch does not hold the rest.
            count = options.jobs * 4
            batches += [(binary, ["--exact", *tests[i::count]]) for i in range(count) if tests[i::count]]
        elif shards > 1 or options.filter or slow:
            alone.append((binary, ["--exact", *tests]))
        else:
            alone.append((binary, []))

    results = [run(*job, report) for job in alone]
    with ThreadPoolExecutor(options.jobs) as pool:
        results += list(pool.map(lambda job: run(*job, report), batches))
    results += [run(*job, report) for job in timed]

    totals, failed, times = [0, 0, 0], False, []
    for path, code, output in results:
        if report:
            counts, said = read_report(output, times)
            totals = [t + c for t, c in zip(totals, counts)]
        else:
            said = output
            for counts in RESULT.findall(output):
                totals = [t + int(c) for t, c in zip(totals, counts)]
        if code != 0:
            failed = True
            print(f"\n--- {path} exited {code}\n{said}")

    if not options.filter and not options.no_doc and options.timed != "only" and shard == 1:
        docs = subprocess.run(["cargo", "test", "--doc", *cargo_args])
        failed = failed or docs.returncode != 0

    if report:
        times.sort(reverse=True)
        with open(options.times, "w") as out:
            out.writelines(f"{seconds:.3f}\t{name}\n" for seconds, name in times)
        print(f"\nslowest of {len(times)} tests ({sum(t for t, _ in times):.0f} s in all):")
        for seconds, name in times[:15]:
            print(f"{seconds:8.2f} s  {name}")

    passed, broken, ignored = totals
    print(
        f"\n{passed} passed, {broken} failed, {ignored} ignored "
        f"in {time.monotonic() - started:.0f} s"
    )
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()

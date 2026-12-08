#!/usr/bin/env python3
"""Hovers then right-clicks a point of an emulator's screen with a virtual USB mouse (uinput).

Usage: mouse_check.py ADB SERIAL X Y OUTPUT_DIR (resize_check.sh MODE=mouse runs it).
Exits 1 when nothing changes under the pointer.
"""

import json
import struct
import subprocess
import sys
import time

ADB = [sys.argv[1], "-s", sys.argv[2]]
X, Y, OUT = int(sys.argv[3]), int(sys.argv[4]), sys.argv[5]

mouse = subprocess.Popen(ADB + ["shell", "uinput", "-"], stdin=subprocess.PIPE, text=True)


def send(command, **fields):
    mouse.stdin.write(json.dumps({"id": 1, "command": command, **fields}) + "\n")
    mouse.stdin.flush()


def events(*data):
    send("inject", events=[*data, "EV_SYN", "SYN_REPORT", 0])


def move(dx, dy):
    events("EV_REL", "REL_X", dx, "EV_REL", "REL_Y", dy)
    time.sleep(0.05)


def go(x, y):
    """Moves are relative: push into the top left corner, then walk in small steps."""
    for _ in range(14):
        move(-300, -300)
    time.sleep(0.4)
    # About two pixels a step unit at these speeds; a row is far taller than the error.
    cx, cy = x // 2, y // 2
    steps = max(1, -(-max(cx, cy) // 10))
    for i in range(steps):
        move(cx * (i + 1) // steps - cx * i // steps, cy * (i + 1) // steps - cy * i // steps)
    time.sleep(1.2)


def screen():
    raw = subprocess.run(ADB + ["exec-out", "screencap"], capture_output=True, check=True).stdout
    width, height = struct.unpack_from("<II", raw)
    return width, raw[len(raw) - width * height * 4 :]


def picture(name):
    with open(f"{OUT}/{name}.png", "wb") as file:
        subprocess.run(ADB + ["exec-out", "screencap", "-p"], stdout=file, check=True)


send(
    "register",
    name="Test mouse",
    vid=0x18D1,
    pid=0x4321,
    bus="usb",
    configuration=[
        {"type": "UI_SET_EVBIT", "data": ["EV_KEY", "EV_REL"]},
        {"type": "UI_SET_KEYBIT", "data": ["BTN_LEFT", "BTN_RIGHT"]},
        {"type": "UI_SET_RELBIT", "data": ["REL_X", "REL_Y"]},
    ],
)
time.sleep(2)

# Far from the row first, then on it.
go(X, max(2, Y // 8))
width, before = screen()
go(X, Y)
_, after = screen()
picture("m1-hover")

# Pixels of the row's line that changed, right of the pointer's own picture.
line = slice((Y * width + X + 80) * 4, (Y * width + min(width, X + 480)) * 4)
changed = sum(before[line][i : i + 4] != after[line][i : i + 4] for i in range(0, len(before[line]), 4))
hovered = changed > 100
print(("PASS" if hovered else "FAIL") + f" the row answers the pointer ({changed} pixels changed)")

for value in (1, 0):
    events("EV_KEY", "BTN_RIGHT", value)
    time.sleep(0.1)
time.sleep(2)
picture("m2-right-click")
mouse.stdin.close()
mouse.wait(timeout=10)
sys.exit(0 if hovered else 1)

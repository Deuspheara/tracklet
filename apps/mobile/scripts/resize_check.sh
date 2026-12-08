#!/bin/bash
# Resizing and rotation check (TRK-223), on a headless tablet emulator with a seeded dev server.
# Opens an issue, types a comment without sending it, then resizes the display (as a window
# resize or a rotation does: the activity is made again) and checks that the issue and the typed
# words are still there at each size. Pictures go to $OUT.
#
# Run it inside the build slot, after building the server (cargo build -p server) and the app
# (./gradlew :androidApp:assembleDebug):
#   build-slot apps/mobile/scripts/resize_check.sh [avd] [output dir]
# With MODE=keys it checks the keyboard instead (Ctrl+K, g i, j/k, Tab, Esc); the pictures show each step.
# With MODE=mouse it checks a mouse (hover and right click on a row), with a virtual USB mouse.
# With MODE=split it checks that the issue and the typed words stay through split screen.
# AVD defaults to Store_Tablet_API36 (medium_tablet, 1280 x 800 dp). The emulator and the dev
# server are stopped, and the database dropped, when it ends, however it ends.
export PATH=/opt/homebrew/bin:$PATH ANDROID_HOME=${ANDROID_HOME:-$HOME/Library/Android/sdk}
ADB=$ANDROID_HOME/platform-tools/adb
avd=${1:-Store_Tablet_API36}
out=${2:-/tmp/resize-check}
tree=${TREE:-$(cd "$(dirname "$0")/../../.." && pwd)}
serial=emulator-5602
log=/tmp/resize-check-log; mkdir -p "$out" "$log"
app=app.tavren.tracklet
db=tracklet_store_resize
port=8098
adb() { "$ADB" -s "$serial" "$@"; }
stopall() {
    adb emu kill >/dev/null 2>&1
    pkill -f "$tree/target/debug/server" 2>/dev/null
    docker exec tracklet-postgres-1 psql -q -U tracklet -d postgres -c "drop database if exists $db" >/dev/null 2>&1
}
trap stopall EXIT
set -u
docker exec tracklet-postgres-1 psql -q -U tracklet -d postgres -c "drop database if exists $db" -c "create database $db" || exit 1
( DATABASE_URL=postgres://tracklet:tracklet@localhost:5432/$db DEV_AUTH=1 BIND_ADDR=127.0.0.1:$port PUBLIC_URL=http://10.0.2.2:$port \
  nohup perl -MPOSIX -e 'setsid; exec @ARGV' "$tree/target/debug/server" > "$log/server.log" 2>&1 & )
until curl -fsS http://127.0.0.1:$port/healthz >/dev/null 2>&1; do sleep 1; done
python3 -I "$tree/apps/mobile/store/seed_store.py" http://127.0.0.1:$port > "$log/seeded.json" || { echo SEED-FAIL; exit 1; }
( nohup perl -MPOSIX -e 'setsid; exec @ARGV' "$ANDROID_HOME/emulator/emulator" -avd "$avd" -port 5602 -memory 2048 -no-window -no-audio -no-snapshot -no-boot-anim > "$log/emulator.log" 2>&1 & )
"$ADB" wait-for-device
until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do sleep 2; done
apk=$(ls "$tree"/apps/mobile/androidApp/build/outputs/apk/debug/*.apk | head -1)
adb uninstall $app >/dev/null 2>&1 || true
adb install -r "$apk" >/dev/null || { echo INSTALL-FAIL; exit 1; }
adb shell pm grant $app android.permission.POST_NOTIFICATIONS 2>/dev/null
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 0
adb shell cmd uimode night yes >/dev/null
# Finds what shows `$1` (its text or its accessibility label; `~` before it: contains; `#N`: the
# Nth text field, from 0) in the screen's hierarchy and prints its centre, or nothing.
find_node() {
    adb shell uiautomator dump /sdcard/store-ui.xml >/dev/null 2>&1 || true
    adb pull /sdcard/store-ui.xml "$log/ui.xml" >/dev/null 2>&1 || return 0
    python3 -I - "$log/ui.xml" "$1" <<'PY'
import re, sys, xml.etree.ElementTree as ET
want = sys.argv[2]
contains = want.startswith("~")
field = int(want[1:]) if want.startswith("#") else None
want = want.lstrip("~")
fields = 0
for node in ET.parse(sys.argv[1]).iter("node"):
    if field is not None:
        if node.get("class", "").endswith("EditText"):
            fields += 1
            if fields - 1 == field:
                x1, y1, x2, y2 = map(int, re.findall(r"\d+", node.get("bounds")))
                print((x1 + x2) // 2, (y1 + y2) // 2)
                sys.exit()
        continue
    for key in ("text", "content-desc"):
        value = node.get(key, "")
        if value == want or (contains and want in value):
            x1, y1, x2, y2 = map(int, re.findall(r"\d+", node.get("bounds")))
            if x2 > x1 and y2 > y1:
                print((x1 + x2) // 2, (y1 + y2) // 2)
                sys.exit()
PY
}
wait_for() { # what, seconds
    n=0
    while [ $n -lt "$2" ]; do
        at=$(find_node "$1")
        [ -n "$at" ] && { echo "$at"; return 0; }
        sleep 1
        n=$((n + 1))
    done
    adb exec-out screencap -p >"$out/failed.png"
    echo "not found: $1 (see $out/failed.png)" >&2
    exit 1
}
tap() { # what, [seconds]
    at=$(wait_for "$1" "${2:-45}") || exit 1
    # shellcheck disable=SC2086
    adb shell input tap $at
    sleep 1
}
# Types `$2` into the field found by `$1` a few letters at a time (a busy emulator drops keys),
# then reads the field back; clears it and starts again until it holds `$2`.
type_into() { # field, text
    try=0
    while [ $try -lt 4 ]; do
        tap "$1"
        adb shell input keyevent KEYCODE_MOVE_END
        adb shell input keyevent $(i=0; while [ $i -lt 48 ]; do printf '67 '; i=$((i + 1)); done)
        rest=$2
        while [ -n "$rest" ]; do
            chunk=$(printf '%s' "$rest" | cut -c1-4)
            rest=$(printf '%s' "$rest" | cut -c5-)
            adb shell input text "$(printf '%s' "$chunk" | sed 's/ /%s/g')"
            sleep 0.3
        done
        sleep 1
        [ -n "$(find_node "$2")" ] && return 0
        try=$((try + 1))
    done
    echo "could not type: $2" >&2
    exit 1
}

fails=0
shot() { adb exec-out screencap -p > "$out/$1.png"; }
# The issue and the typed words are on the screen.
holds() { # step
    sleep 4
    shot "$1"
    issue=$(find_node "~Afficher la date de livraison"); typed=$(find_node "~brouillon")
    if [ -n "$issue" ] && [ -n "$typed" ]; then echo "PASS $1"; else echo "FAIL $1 (issue: ${issue:-missing}, typed words: ${typed:-missing})"; fails=$((fails + 1)); fi
}

adb shell am start -W -n "$app/.android.MainActivity" >/dev/null
tap "Get started" 60
type_into "#0" "camille@exemple.test"
adb shell input keyevent KEYCODE_ESCAPE 2>/dev/null || true
adb shell dumpsys input_method | grep -q 'mInputShown=true' && adb shell input keyevent KEYCODE_BACK && sleep 1
tap "Sign in without a code"
wait_for "~BTQ-" 60 >/dev/null
at=$(find_node "Not now"); [ -n "$at" ] && adb shell input tap $at && sleep 1
# Keyboard: each key must change the screen, and Esc must put it back.
if [ "${MODE:-}" = keys ]; then
    key() { adb shell input keyevent "$@"; sleep 2; }
    combo() { adb shell input keycombination "$@"; sleep 2; }
    step() { # name, expectation (changes|same-as <name>)
        shot "$1"
    }
    moved() { cmp -s "$out/$1.png" "$out/$2.png" && { echo "FAIL $3 (the screen did not change)"; fails=$((fails + 1)); } || echo "PASS $3"; }
    same() { cmp -s "$out/$1.png" "$out/$2.png" && echo "PASS $3" || { echo "FAIL $3 (the screen is not as before)"; fails=$((fails + 1)); }; }
    sleep 3; shot k0-list
    combo KEYCODE_CTRL_LEFT KEYCODE_K
    if [ -n "$(find_node "Command or search")" ]; then echo "PASS Ctrl+K opens the palette"; else echo "FAIL Ctrl+K opens the palette"; fails=$((fails + 1)); fi
    shot k1-palette
    key KEYCODE_ESCAPE; shot k2-after-esc
    [ -z "$(find_node "Command or search")" ] && echo "PASS Esc closes the palette" || { echo "FAIL Esc closes the palette"; fails=$((fails + 1)); }
    key KEYCODE_G KEYCODE_I; shot k3-inbox
    moved k0-list k3-inbox "g i goes to the Inbox"
    key KEYCODE_G KEYCODE_M; shot k4-my-issues
    moved k3-inbox k4-my-issues "g m goes back to My issues"
    key KEYCODE_J; shot k5-j
    key KEYCODE_J; shot k6-jj
    moved k5-j k6-jj "j moves the cursor down"
    key KEYCODE_K; shot k7-k
    same k5-j k7-k "k moves it back up"
    key KEYCODE_TAB; shot k8-tab
    moved k7-k k8-tab "Tab moves the focus"
    key KEYCODE_ENTER; sleep 2; shot k9-enter
    [ -n "$(find_node "Activity")" ] && echo "PASS Enter opens the issue under the cursor" || { echo "FAIL Enter opens the issue"; fails=$((fails + 1)); }
    key KEYCODE_ESCAPE; shot k10-esc-back
    echo "failures: $fails"
    exit $fails
fi
# Mouse: a row answers the pointer, and a right click opens its menu.
if [ "${MODE:-}" = mouse ]; then
    sleep 3
    at=$(wait_for "~BTQ-2" 30) || exit 1
    # shellcheck disable=SC2086
    python3 -I "$tree/apps/mobile/scripts/mouse_check.py" "$ADB" "$serial" $at "$out" || fails=1
    sleep 2
    if [ -n "$(find_node "Assign to me")" ]; then echo "PASS right click opens the row's menu"; else echo "FAIL right click opens the row's menu"; fails=$((fails + 1)); fi
    echo "failures: $fails"
    exit $fails
fi
tap "~BTQ-1"
wait_for "Activity" 60 >/dev/null
type_into "Comment" "brouillon"
adb shell input keyevent KEYCODE_BACK >/dev/null; sleep 1
holds 1-start

# Split screen, entered with the system's keys (Meta+Ctrl+arrow) and left with Meta+Ctrl+Up.
if [ "${MODE:-}" = split ]; then
    in_split() { adb shell dumpsys activity activities | grep -q "mWindowingMode=multi-window"; }
    adb shell input keycombination KEYCODE_META_LEFT KEYCODE_CTRL_LEFT KEYCODE_DPAD_RIGHT; sleep 3
    tap "Photos" 20 # the system asks for the other half's app; Photos stays in the dock
    sleep 3
    if in_split; then echo "PASS split screen entered"; else echo "FAIL split screen entered"; fails=$((fails + 1)); fi
    holds 2-split
    adb shell input keycombination KEYCODE_META_LEFT KEYCODE_CTRL_LEFT KEYCODE_DPAD_UP; sleep 3
    # The whole width again: the sidebar shows the workspace's name, which half a screen does not.
    # (The system still lists the other app's task as multi-window, so it cannot be asked.)
    if [ -n "$(find_node "Atelier Lune")" ]; then echo "PASS split screen left"; else echo "FAIL split screen left"; fails=$((fails + 1)); fi
    holds 3-full-again
    echo "failures: $fails"
    exit $fails
fi

native=$(adb shell wm size | tail -1 | tr -d '\r' | sed 's/.*: //')
w=${native%x*}; h=${native#*x}
adb shell wm size ${h}x${w};   holds 2-portrait
adb shell wm size $((h * 3 / 4))x$((w * 5 / 4)); holds 3-narrow-600
adb shell wm size $((w * 2 / 5))x$((h * 3 / 4 * 3 / 2)); holds 4-phone-width
adb shell wm size reset;       holds 5-back-to-landscape
adb shell settings put system user_rotation 1; holds 6-rotated
adb shell settings put system user_rotation 0; holds 7-rotated-back
echo "failures: $fails"
exit $fails

#!/bin/sh
# The five raw Google Play pictures on a running Android emulator, then framed with frame.py, as
# capture.sh does for iOS: fresh made-up data in its own database, the online four, then the
# offline one with the server stopped. Usage: apps/mobile/store/capture_android.sh <adb serial>
# (an emulator already booted, e.g. emulator-5584). Needs the server built (cargo build -p server;
# SERVER=<path> for another build), the compose Postgres, NATS and MinIO, Pillow. The debug app is
# built, and reinstalled on the emulator, which is left running. The emulator reaches the server
# at 10.0.2.2:$PORT; PORT (8098, the debug build's default) may be another when 8098 is taken,
# and the sign-in screen is then told the address. BUILD_SLOT=<command> runs the app build through
# it, on a machine that limits builds at once; APK=<file> installs that build instead.
# DEVICE names the pictures (frame.py's device; android-phone by default): android-tablet-7 turns
# the screen to portrait, android-tablet-10 and android-laptop keep it in landscape. Phone:
# Phone_Pixel8_API36; tablets: an AVD of the medium_tablet profile; laptop: desktop_large.
set -eu
serial=$1
store=$(cd "$(dirname "$0")" && pwd)
tree=$(cd "$store/../../.." && pwd)
server_bin=${SERVER:-$tree/target/debug/server}
device=${DEVICE:-android-phone}
out=$store/screenshots/raw/$device
port=${PORT:-8098}
db=tracklet_store_android
url=http://127.0.0.1:$port
log=${TMPDIR:-/tmp}/tracklet-store-android
app=app.tavren.tracklet
mkdir -p "$out" "$log"
rm -f "$out"/[1-5].png "$out"/failed.png
adb() { command adb -s "$serial" "$@"; }

server() { # stop | fresh
    pkill -f "$server_bin" 2>/dev/null || true
    while pgrep -f "$server_bin" >/dev/null; do sleep 0.5; done
    [ "$1" = stop ] && return
    (cd "$tree" && docker compose exec -T postgres psql -q -U tracklet -d postgres \
        -c "drop database if exists $db" -c "create database $db")
    # PUBLIC_URL as the emulator sees it: avatars and files load from there.
    (cd "$tree" && DATABASE_URL=postgres://tracklet:tracklet@localhost:5432/$db DEV_AUTH=1 \
        BIND_ADDR=127.0.0.1:$port PUBLIC_URL=http://10.0.2.2:$port \
        nohup perl -MPOSIX -e 'setsid; exec @ARGV' "$server_bin" >"$log/server.log" 2>&1 &)
    until curl -fsS "$url/healthz" >/dev/null 2>&1; do sleep 0.5; done
}

# The pictures' look: light appearance, and a status bar at 09:41, full battery, no notification icons.
demo() { adb shell am broadcast -a com.android.systemui.demo -e command "$@" >/dev/null; }
bars() { # online | offline
    adb shell cmd uimode night no >/dev/null
    adb shell settings put global sysui_demo_allowed 1
    demo enter
    demo clock -e hhmm 0941
    demo battery -e level 100 -e plugged false
    demo notifications -e visible false
    if [ "$1" = online ]; then
        demo network -e wifi show -e level 4 -e fully true
        demo network -e mobile show -e level 4 -e datatype none
    else
        demo network -e wifi hide
        demo network -e mobile hide
        demo network -e airplane show
    fi
}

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
# A tab. On a phone, the bottom bar's icons are not always in the hierarchy while the app is busy,
# so the bar's own places are touched (Phone_Pixel8_API36, 1080 x 2400); the rail and the side bar
# of larger screens name their items.
tab() { # Inbox | My issues
    if [ "$device" = android-phone ]; then
        case $1 in
            Inbox) adb shell input tap 154 2232 ;;
            "My issues") adb shell input tap 347 2232 ;;
        esac
    else
        at=$(find_node "$1")
        [ -n "$at" ] || at=$(wait_for "~$1," 30) || exit 1
        # shellcheck disable=SC2086
        adb shell input tap $at
    fi
    sleep 2
}
# The screen's size as it is turned now, for gestures.
size() { adb shell wm size | tail -1 | tr -d '\r' | sed 's/.*: //'; }
# Scrolls the page up a little at a time until `$1` shows; stops with failed.png when it does not.
reveal() {
    n=0
    while [ -z "$(find_node "$1")" ]; do
        [ $n -ge 8 ] && { wait_for "$1" 1 >/dev/null; return; }
        # In the right half of the screen: the issue, also when it stands beside its list.
        w=${screen%x*} h=${screen#*x}
        [ "$turned" = portrait ] && { t=$w; w=$h; h=$t; }
        adb shell input swipe $((w * 3 / 4)) $((h * 3 / 4)) $((w * 3 / 4)) $((h / 2)) 400
        sleep 2
        n=$((n + 1))
    done
}
settle() { sleep 2; }
shot() { adb exec-out screencap -p >"$out/$1.png"; }
back() { adb shell input keyevent KEYCODE_BACK; sleep 1; }

slot=${BUILD_SLOT:-}
apk=${APK:-}
if [ -z "$apk" ]; then
    (cd "$tree/apps/mobile" && $slot ./gradlew -q :androidApp:assembleDebug >"$log/build.log" 2>&1) ||
        { tail -20 "$log/build.log"; exit 1; }
    apk=$(ls "$tree"/apps/mobile/androidApp/build/outputs/apk/debug/*.apk | head -1)
fi
adb uninstall "$app" >/dev/null 2>&1 || true
adb install -r "$apk" >/dev/null
adb shell pm grant "$app" android.permission.POST_NOTIFICATIONS 2>/dev/null || true

server fresh
python3 -I "$store/seed_store.py" "$url" >/dev/null
bars online
# Turned as the pictures are: a tablet's natural way is landscape.
screen=$(size)
turned=natural
adb shell settings put system accelerometer_rotation 0
if [ "$device" = android-tablet-7 ]; then
    adb shell settings put system user_rotation 1
    turned=portrait
else
    adb shell settings put system user_rotation 0
fi
adb shell am start -W -n "$app/.android.MainActivity" >/dev/null

# Sign in as the viewer, without a code.
tap "Get started" 30
if [ "$port" != 8098 ]; then
    # The first touch only closes the keyboard; the field then shows the address itself.
    tap "~Server:"
    [ -n "$(find_node "~http://10.0.2.2")" ] || tap "~Server:"
    type_into "#1" "http://10.0.2.2:$port"
fi
type_into "#0" "camille@exemple.test"
adb shell input keyevent KEYCODE_ESCAPE 2>/dev/null || true
# In landscape the keyboard covers the button: close it first.
adb shell dumpsys input_method | grep -q 'mInputShown=true' && adb shell input keyevent KEYCODE_BACK && sleep 1
tap "Sign in without a code"
wait_for "~BTQ-" 45 >/dev/null
at=$(find_node "Not now"); [ -n "$at" ] && adb shell input tap $at && sleep 1

# 1: My issues. 2: a conversation. 3: the inbox. 4: the issue an agent works on.
tab "My issues"
wait_for "~BTQ-1" 45 >/dev/null
settle; shot 1
tap "~BTQ-1"
wait_for "Activity" 45 >/dev/null
settle; shot 2
back
# Opened once here, so that the phone keeps it for the offline picture.
tap "~BTQ-3"
wait_for "Activity" 45 >/dev/null
back
tab Inbox; sleep 4
settle; shot 3
tab "My issues"
tap "~BTQ-7"
wait_for "Branches" 45 >/dev/null
settle; shot 4
back

# 5: offline, a comment waiting to be sent.
server stop
bars offline
tap "~BTQ-3"
wait_for "Comment" 45 >/dev/null
# `input text` takes no accents: the sentence is written without them.
type_into "#0" "Je relis dans le train et je corrige la couleur des totaux."
tap "Send comment"
# The waiting comment sits under the keyboard: close it, then scroll the page up to it.
back
reveal "Not sent"
back
tap "~BTQ-3"
wait_for "Activity" 45 >/dev/null
reveal "Not sent"
settle; shot 5

demo exit
server stop
python3 "$store/frame.py" "$device"
echo "raw: $out; framed: $store/screenshots/$device (database $db is left for a look; drop it when done)"

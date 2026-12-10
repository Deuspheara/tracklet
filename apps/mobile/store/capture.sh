#!/bin/sh
# The five raw App Store pictures on one booted-or-bootable simulator, then framed with frame.py:
# fresh made-up data in its own database, the online four, then the offline one with the server
# stopped. Usage: apps/mobile/store/capture.sh <iphone-6.9|ipad-13|iphone-duo-outer> <simulator id>
# Needs the release server (cargo build --release -p server), the compose Postgres, a stable Xcode
# (DEVELOPER_DIR), Pillow. The app is uninstalled from the simulator first. SERVER=<path> and
# DB=<name> use another server build and another database.
set -eu
device=$1 sim=$2
store=$(cd "$(dirname "$0")" && pwd)
tree=$(cd "$store/../../.." && pwd)
out=$store/screenshots/raw/$device
db=${DB:-tracklet_store}
url=http://127.0.0.1:8098
# SERVER=<path> runs another build of the server.
server_bin=${SERVER:-$tree/target/release/server}
log=${TMPDIR:-/tmp}/tracklet-store
mkdir -p "$out" "$log"
rm -f "$out"/[1-5].png "$out"/failed.png

server() { # stop | fresh | keep
    pkill -f "$server_bin" 2>/dev/null || true
    while pgrep -f "$server_bin" >/dev/null; do sleep 0.5; done
    [ "$1" = stop ] && return
    if [ "$1" = fresh ]; then
        (cd "$tree" && docker compose exec -T postgres psql -q -U tracklet -d postgres \
            -c "drop database if exists $db" -c "create database $db")
    fi
    (cd "$tree" && DATABASE_URL=postgres://tracklet:tracklet@localhost:5432/$db DEV_AUTH=1 \
        BIND_ADDR=127.0.0.1:8098 PUBLIC_URL=$url \
        nohup perl -MPOSIX -e 'setsid; exec @ARGV' "$server_bin" >"$log/server.log" 2>&1 &)
    until curl -fsS "$url/healthz" >/dev/null 2>&1; do sleep 0.5; done
}
bars() {
    xcrun simctl status_bar "$sim" override --time 9:41 --batteryState charged --batteryLevel 100 "$@"
}
run() {
    (cd "$tree/apps/mobile/iosApp" && TEST_RUNNER_SHOTS_DIR=$out TEST_RUNNER_STORE_PHASE=$1 \
        xcodebuild test-without-building -project Tracklet.xcodeproj -scheme Tracklet \
        -destination "platform=iOS Simulator,id=$sim" -derivedDataPath ../build/ios-store \
        -only-testing:TrackletUITests/StoreShots -collect-test-diagnostics never >"$log/$1.log" 2>&1) ||
        { grep -E ': error' "$log/$1.log"; echo "see $log/$1.log and $out/failed.png"; exit 1; }
}

xcrun simctl boot "$sim" 2>/dev/null || true
xcrun simctl bootstatus "$sim" -b >/dev/null
(cd "$tree/apps/mobile/iosApp" && xcodegen generate -q && xcodebuild build-for-testing -project Tracklet.xcodeproj \
    -scheme Tracklet -destination "platform=iOS Simulator,id=$sim" -derivedDataPath ../build/ios-store \
    -quiet >"$log/build.log" 2>&1) || { tail -20 "$log/build.log"; exit 1; }
xcrun simctl uninstall "$sim" app.tavren.tracklet 2>/dev/null || true

# Another server on the port would answer for this one.
if curl -fsS "$url/healthz" >/dev/null 2>&1 && ! pgrep -f "$server_bin" >/dev/null; then
    echo "something else answers on $url: stop it first"; exit 1
fi
server fresh
python3 -I "$store/seed_store.py" "$url" >/dev/null
bars --dataNetwork wifi --wifiMode active --wifiBars 3 --cellularMode active --cellularBars 4
run online
server stop
bars --dataNetwork hide --wifiMode failed --wifiBars 0 --cellularMode notSupported
run offline
xcrun simctl status_bar "$sim" clear
python3 "$store/frame.py" "$device"
echo "raw: $out; framed: $store/screenshots/$device (database $db is left for a look; drop it when done)"

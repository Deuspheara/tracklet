#!/usr/bin/env bash
# Build the browser version of the app into target/web-dist (static files; serve them from the same
# origin as the server). Needs a Rust toolchain with the wasm32 target, wasm-bindgen 0.2.130,
# wasm-opt and a clang that targets wasm32:
#   RUSTUP_HOME=~/.tracklet-web/rustup CARGO_HOME=~/.tracklet-web/cargo rustup-init -y \
#     --no-modify-path --profile minimal --default-toolchain 1.100.0 --target wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version =0.2.130 --locked --root ~/.tracklet-web
#   brew install binaryen llvm
# Usage: scripts/web_build.sh [build|dev|check]
#   build   the one to publish: optimised for size, compressed
#   dev     rebuilds quickly, with function names in stack traces
#   check   type-check only
set -euo pipefail
cd "$(dirname "$0")/.."

WEB_HOME=${TRACKLET_WEB_HOME:-$HOME/.tracklet-web}
TOOLCHAIN=${TRACKLET_WEB_TOOLCHAIN:-$WEB_HOME/rustup/toolchains/1.100.0-$(uname -m | sed 's/arm64/aarch64/')-apple-darwin/bin}
LLVM=${TRACKLET_WEB_LLVM:-/opt/homebrew/opt/llvm/bin}
export RUSTC=$TOOLCHAIN/rustc
export CARGO_TARGET_DIR=target/web
export CC_wasm32_unknown_unknown=$LLVM/clang AR_wasm32_unknown_unknown=$LLVM/llvm-ar
flags=(-p desktop --no-default-features --target wasm32-unknown-unknown)

mode=${1:-build}
case $mode in
  check) exec "$TOOLCHAIN/cargo" check "${flags[@]}" ;;
  build) profile=web ;;
  dev) profile=web-dev ;;
  *) sed -n '9,12p' "$0" >&2; exit 1 ;;
esac

"$TOOLCHAIN/cargo" build --profile "$profile" "${flags[@]}"
out=target/web-dist
rm -rf "$out"
mkdir -p "$out"
"$WEB_HOME/bin/wasm-bindgen" --target web --no-typescript --out-dir "$out" --out-name tracklet \
  "target/web/wasm32-unknown-unknown/$profile/tracklet.wasm"
if [ "$mode" = build ]; then
  # Only what current browsers run (rustc's own defaults for this target): `--all-features` lets
  # the optimiser emit proposals no browser accepts yet.
  wasm-opt -Oz --enable-bulk-memory --enable-bulk-memory-opt --enable-call-indirect-overlong \
    --enable-multivalue --enable-mutable-globals --enable-nontrapping-float-to-int \
    --enable-reference-types --enable-sign-ext --strip-debug --strip-producers \
    "$out/tracklet_bg.wasm" -o "$out/tracklet_bg.wasm.opt"
  mv "$out/tracklet_bg.wasm.opt" "$out/tracklet_bg.wasm"
fi

# File names carry the content hash, so a new build is never mixed with a cached old one. The
# page's own files count too.
hash=$(cat "$out/tracklet_bg.wasm" "$out/tracklet.js" web/boot.js web/index.html web/sw.js \
  assets/icon.svg | shasum -a 256 | cut -c1-12)
mv "$out/tracklet_bg.wasm" "$out/tracklet-$hash.wasm"
mv "$out/tracklet.js" "$out/tracklet-$hash.js"
wasm_bytes=$(wc -c < "$out/tracklet-$hash.wasm" | tr -d ' ')
sed "s/__HASH__/$hash/g; s/__WASM_BYTES__/$wasm_bytes/g" web/boot.js > "$out/boot-$hash.js"
sed "s/__HASH__/$hash/g" web/index.html > "$out/index.html"
sed "s/__HASH__/$hash/g" web/sw.js > "$out/sw.js"
cp assets/icon.svg "$out/favicon.svg"
if [ "$mode" = build ]; then
  # Compressed once here; Caddy serves these as they are.
  for f in "$out/tracklet-$hash.wasm" "$out/tracklet-$hash.js"; do
    gzip -9 -k "$f"
    if command -v brotli >/dev/null; then brotli -q 11 -k "$f"; fi
  done
fi
ls -l "$out"

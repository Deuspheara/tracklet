#!/usr/bin/env bash
# Fails when colours or animation durations are hard-coded outside the token files.
set -u
cd "$(dirname "$0")/.."
bad=$(grep -rnE 'rgb\(0x|rgba\(|hsla\(|parse_hex\("#|"#[0-9a-fA-F]{6}"|gpui::(white|black)\(\)|Duration::from_millis' crates/ui/src crates/desktop/src \
  | grep -vE 'theme\.rs|motion\.rs|ui/src/motion/|app\.rs|desktop/src/screens/auth/|desktop/src/harness/|desktop/src/root/|assets_gen|tests\.rs|input\.rs:.*hsla')
if [ -n "$bad" ]; then echo "hard-coded colour/duration outside tokens:"; echo "$bad"; exit 1; fi

#!/bin/bash
# Usage (inside pc-sh): bash tools/mem/open_check_pc.sh <before commit>
set -e
bin=$TMP/open-check
rm -rf "$bin"
mkdir -p "$bin"
cargo build --profile perf -p kelvin-cli --bin kelvin
cp "$CARGO_TARGET_DIR/perf/kelvin.exe" "$bin/after.exe"
git checkout -q "$1" -- crates/ax/src crates/cli/src crates/engine/src
cargo build --profile perf -p kelvin-cli --bin kelvin
cp "$CARGO_TARGET_DIR/perf/kelvin.exe" "$bin/before.exe"
git checkout -q HEAD -- crates/ax/src crates/cli/src crates/engine/src
for run in 1 2 3 4 5; do
  for which in before after; do
    rm -rf "$bin/board"
    cp -r C:/kelvin-build/perf-boards/jetson-agx-thor-baseboard "$bin/board"
    echo "$which run $run: $(C:/Python314/python.exe tools/mem/open_check.py "$bin/$which.exe" "$bin/board/jetson-agx-thor-baseboard.kicad_pro")"
  done
done
rm -rf "$bin/board"

#!/bin/sh
# Prints the accessibility tree that a Kelvin build exposes on macOS, asked from inside the
# process, so no Accessibility grant is needed. It opens a window: run it on a spare Mac.
# Usage: scripts/mac-ax-probe.sh <path to kelvin-app, not hardened>
set -eu
app=$1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
clang -dynamiclib -fobjc-arc -framework AppKit "$(dirname "$0")/mac-ax-probe.m" -o "$work/probe.dylib"
HOME="$work" KELVIN_OFFLINE=1 DYLD_INSERT_LIBRARIES="$work/probe.dylib" "$app" 2>&1 | grep '^ax:'

#!/bin/sh
# Prints the accessibility tree that a Kelvin build exposes on macOS, asked from inside the
# process, so no Accessibility grant is needed. It opens a window: run it on a spare Mac.
# Usage: scripts/mac-ax-probe.sh <Kelvin.app or path to kelvin-app, not hardened> [project]
set -eu
app=$1
shift
case $app in *.app | *.app/) app=${app%/}/Contents/MacOS/kelvin-app ;; esac
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
clang -dynamiclib -fobjc-arc -framework AppKit "$(dirname "$0")/mac-ax-probe.m" -o "$work/probe.dylib"
echo "probed: $app"
echo "sha256: $(shasum -a 256 "$app" | cut -d' ' -f1)  size: $(stat -f %z "$app")"
codesign -dv "$app" 2>&1 | grep -E '^(Identifier|Format|CodeDirectory|Signature)' || true
HOME="$work" KELVIN_OFFLINE=1 DYLD_INSERT_LIBRARIES="$work/probe.dylib" "$app" "$@" 2>&1 | grep '^ax:'

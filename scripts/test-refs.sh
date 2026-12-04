#!/bin/sh
# Builds the reference layout that kelvin-app tests expect ("D:/kelvin/...", relative to
# crates/app on a system without a D: drive) from copy-on-write clones of $KELVIN_REF.
# Tests may write into the layout; every run starts from a fresh copy.
set -eu
: "${KELVIN_REF:?KELVIN_REF names the KiCad reference directory}"
root="$(cd "$(dirname "$0")/.." && pwd)/crates/app/D:/kelvin"
rm -rf "$root"
mkdir -p "$root/shell/projects" "$root/symbol-editor/ui" "$root/tmp" "$root/snaps/board"
clone() {
    if [ "$(uname)" = Darwin ]; then cp -cR "$1" "$2"; else cp -R --reflink=auto "$1" "$2"; fi
}
clone "$KELVIN_REF" "$root/ref"
for demo in "$KELVIN_REF"/kicad/demos/*/; do
    clone "${demo%/}" "$root/shell/projects/$(basename "$demo")"
done
clone "$KELVIN_REF/kicad/demos/pic_programmer" "$root/symbol-editor/ui/pic_programmer"

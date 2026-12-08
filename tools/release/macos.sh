#!/bin/bash
# usage, from a clean checkout of the release commit: bash tools/release/macos.sh [lane]
# SKIP_BUILD=1 packages the programs that are already in ~/kelvin-build/target-<lane>/release.
set -euo pipefail
lane=${1:-install}
root=$HOME/kelvin-build
target=$root/target-$lane/release
out=$root/release-0.2.0
work=$out/macos
stock=$work/stock
dmg=$out/Kelvin-macos-arm64.dmg
export KELVIN_KICAD_CONFIG=$work/kicad-config KELVIN_REF=$HOME/kelvin-ref KELVIN_OFFLINE=1
t() { local name=$1 s; shift; s=$(date +%s); "$@" || return; echo "== $name: $(($(date +%s) - s)) s"; }

git log --oneline -1
git status --short
[ -n "${SKIP_BUILD:-}" ] || t build "$root/lane-cargo" "$lane" build --release --locked --bin kelvin-app --bin kelvin --bin xtask

rm -rf "$work" "$dmg"
mkdir -p "$stock/share" "$stock/lib" "$work/dmg" "$work/tmp" "$work/home" "$work/kicad-config"
ln -s "$root/install-stock/share/kicad" "$stock/share/kicad"
ln -s "$root/stock/lib/libngspice.dylib" "$stock/lib/libngspice.dylib"
ln -s "$root/stock/lib/ngspice" "$stock/lib/ngspice"
export TMPDIR=$work/tmp
t package env KICAD_CLI="$root/kicad-install/bin/kicad-cli" "$target/xtask" package "$work/pkg" --stock-from "$stock/share/kicad"
app=$work/pkg/Kelvin.app
t package-check "$target/xtask" package-check "$work/pkg"
codesign --verify --deep --strict "$app"
lipo -archs "$app/Contents/MacOS/kelvin-app"

cp -R "$HOME/kelvin-ref/kicad/demos/pic_programmer" "$work/project"
chmod -R u+w "$work/project"
snap() { local name=$1; shift; env -i HOME="$work/home" TMPDIR="$TMPDIR" KELVIN_OFFLINE=1 "$app/Contents/MacOS/kelvin-app" "$@" --size 1440x900 --scale 1 --snap "$out/mac-$name.png" > "$work/$name.log" 2>&1 || { tail -20 "$work/$name.log"; return 1; }; }
t snap-wizard snap wizard --scene start-wizard-kicad --at 1
t snap-intro snap intro --scene intro --at 6
t snap-board snap board --at 3 "$work/project/pic_programmer.kicad_pro"

cp -Rc "$app" "$work/dmg/"
ln -s /Applications "$work/dmg/Applications"
t dmg hdiutil create -quiet -volname Kelvin -srcfolder "$work/dmg" -format UDZO -o "$dmg"
t dmg-verify hdiutil verify -quiet "$dmg"
du -sm "$app"
ls -l "$dmg"
shasum -a 256 "$dmg"

#!/bin/bash
# usage, from a clean checkout of the release commit: bash tools/release/macos.sh [lane]
# SKIP_BUILD=1 packages the programs that are already in ~/kelvin-build/target-<lane>/release.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
identity="Developer ID Application: Mukesh Agrawal (DV6NC6KRYL)"
lane=${1:-install}
root=$HOME/kelvin-build
target=$root/target-$lane/release
out=$root/release-0.2.0
work=$out/macos
stock=$work/stock
ngspice=$root/ngspice-47/stage/lib
final=$out/Kelvin-macos-arm64.dmg
dmg=$work/Kelvin-macos-arm64.dmg
export RUSTFLAGS="--remap-path-prefix=$HOME=~" CFLAGS="-ffile-prefix-map=$HOME=~" CXXFLAGS="-ffile-prefix-map=$HOME=~"
export KELVIN_KICAD_CONFIG=$work/kicad-config KELVIN_REF=$HOME/kelvin-ref KELVIN_OFFLINE=1
t() { local name=$1 s; shift; s=$(date +%s); "$@" || return; echo "== $name: $(($(date +%s) - s)) s"; }

git log --oneline -1
git status --short
[ -n "${SKIP_BUILD:-}" ] || t build "$root/lane-cargo" "$lane" build --release --locked --bin kelvin-app --bin kelvin --bin xtask

[ -f "$ngspice/libngspice.dylib" ] || t ngspice bash "$here/ngspice-macos.sh"

rm -rf "$work" "$final" "$out"/mac-*.png
mkdir -p "$stock/share" "$stock/lib" "$work/dmg" "$work/tmp" "$work/home" "$work/kicad-config"
ln -s "$root/install-stock/share/kicad" "$stock/share/kicad"
ln -s "$ngspice/libngspice.dylib" "$stock/lib/libngspice.dylib"
ln -s "$ngspice/ngspice" "$stock/lib/ngspice"
export TMPDIR=$work/tmp
t package env KICAD_CLI="$root/kicad-install/bin/kicad-cli" "$target/xtask" package "$work/pkg" --stock-from "$stock/share/kicad"
app=$work/pkg/Kelvin.app

sign() { codesign --force --timestamp --options runtime --entitlements "$here/macos-entitlements.plist" --sign "$identity" "$1"; }
sign_app() {
  local files file
  files=$(find "$app/Contents" -type f ! -path "$app/Contents/MacOS/kelvin-app" -print0 | xargs -0 file | sed -n 's/^\(.*\): *Mach-O.*/\1/p' | sed 's/ (for architecture [^)]*)$//' | sort -u) || return 1
  while IFS= read -r file; do
    echo "sign ${file#"$app"/}"
    sign "$file" || return 1
  done <<< "$files"
  sign "$app"
}
t sign sign_app
codesign --verify --deep --strict "$app"
t package-check "$target/xtask" package-check "$work/pkg"
lipo -archs "$app/Contents/MacOS/kelvin-app"

cp -R "$HOME/kelvin-ref/kicad/demos/pic_programmer" "$work/project"
chmod -R u+w "$work/project"
snap() { local name=$1; shift; env -i HOME="$work/home" TMPDIR="$TMPDIR" KELVIN_OFFLINE=1 "$app/Contents/MacOS/kelvin-app" "$@" --size 1440x900 --scale 1 --snap "$out/mac-$name.png" > "$work/$name.log" 2>&1 || { tail -20 "$work/$name.log"; return 1; }; }
t snap-wizard snap wizard --scene start-wizard-kicad --at 1
t snap-intro snap intro --scene intro --at 6
t snap-board snap board --at 3 "$work/project/pic_programmer.kicad_pro"
codesign --verify --deep --strict "$app"

notarize() {
  xcrun notarytool submit "$1" --keychain-profile notary --wait --timeout 40m 2>&1 | tee "$2" || return 1
  grep -q "status: Accepted" "$2" || { echo "not accepted: xcrun notarytool log <id above> --keychain-profile notary"; return 1; }
}
gatekeeper() {
  local said
  said=$(spctl --assess --verbose=4 "$@" 2>&1) || { echo "$said"; return 1; }
  echo "$said"
  [[ $said == *"source=Notarized Developer ID"* ]]
}

t zip ditto -c -k --keepParent "$app" "$work/Kelvin.zip"
t notarize-app notarize "$work/Kelvin.zip" "$work/notary-app.log"
rm "$work/Kelvin.zip"
t staple-app xcrun stapler staple "$app"
gatekeeper --type execute "$app"

cp -Rc "$app" "$work/dmg/"
ln -s /Applications "$work/dmg/Applications"
t dmg hdiutil create -quiet -volname Kelvin -srcfolder "$work/dmg" -format UDZO -o "$dmg"
codesign --force --timestamp --sign "$identity" "$dmg"
t notarize-dmg notarize "$dmg" "$work/notary-dmg.log"
t staple-dmg xcrun stapler staple "$dmg"
t dmg-verify hdiutil verify -quiet "$dmg"
gatekeeper --type open --context context:primary-signature "$dmg"

mkdir "$work/mnt" "$work/copied"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/mnt" "$dmg"
accepted=0
gatekeeper --type execute "$work/mnt/Kelvin.app" && ditto "$work/mnt/Kelvin.app" "$work/copied/Kelvin.app" || accepted=1
hdiutil detach -quiet "$work/mnt"
[ "$accepted" = 0 ]
xcrun stapler validate "$work/copied/Kelvin.app"
rm -rf "$work/copied"
mv "$dmg" "$final"
du -sm "$app"
ls -l "$final"
shasum -a 256 "$final"

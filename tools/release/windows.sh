#!/bin/bash
# usage, from the Mac: ~/kelvin-build/pc-sh <lane> 'bash tools/release/windows.sh'
set -euo pipefail
export CARGO_INCREMENTAL=0
export RUSTFLAGS="--remap-path-prefix=$USERPROFILE=~"
out=C:/kelvin-build/release-0.2.0
scratch=$TMP/release
exe=Kelvin-windows-x64.exe
sevenzip="/c/Program Files/7-Zip/7z.exe"
t() { local name=$1 s; shift; s=$(date +%s); "$@" || return; echo "== $name: $(($(date +%s) - s)) s"; }

git log --oneline -1
t build cargo build --release --locked --bin kelvin-app --bin kelvin --bin xtask
rm -rf "$out/Kelvin" "$out/$exe" "$out"/win-*.png "$scratch"
mkdir -p "$out" "$scratch"
t package cargo run -q --release --locked --bin xtask -- package "$out/Kelvin" --stock-from C:/kelvin-build/kicad-stock/share/kicad
printf '@echo off\r\nstart "" "%%~dp0bin\\kelvin-app.exe"\r\n' > "$out/Kelvin/Start Kelvin.cmd"
t package-check cargo run -q --release --locked --bin xtask -- package-check "$out/Kelvin"

cp -r D:/kelvin/ref/kicad/demos/pic_programmer "$scratch/pic_programmer"
snap() { local name=$1; shift; timeout 180 "$out/Kelvin/bin/kelvin-app.exe" "$@" --size 1440x900 --scale 1 --snap "$out/win-$name.png" > "$scratch/$name.log" 2>&1 || { tail -20 "$scratch/$name.log"; return 1; }; }
t snap-wizard snap wizard --scene start-wizard-kicad --at 1
t snap-intro snap intro --scene intro --at 6
t snap-board snap board --at 3 "$scratch/pic_programmer/pic_programmer.kicad_pro"

cd "$out"
echo "signing: none, waiting on a decision"
t archive "$sevenzip" a -bso0 -bsp0 -t7z -mx=5 -mmt=8 -sfx7z.sfx "$exe" Kelvin
t unpack "$sevenzip" x -bso0 -bsp0 -y "-o$scratch/unpacked" "$exe"
"$scratch/unpacked/Kelvin/bin/kelvin.exe" version
du -sm Kelvin
ls -l "$exe"
sha256sum "$exe"
rm -rf "$scratch"

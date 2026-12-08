#!/bin/bash
# Runs in the PC's WSL "Ubuntu" (22.04, so the package needs glibc 2.35 and no later one).
# usage: see docs/release/0.2.0.md
set -euo pipefail
export PATH=$HOME/.cargo/bin:$PATH
work=/dev/shm/kelvin-rel
export CARGO_HOME=$work/cargo-home CARGO_TARGET_DIR=$work/target CARGO_INCREMENTAL=0
export OPENSSL_STATIC=1 OPENSSL_LIB_DIR=$HOME/kelvin-sysroot/usr/lib/x86_64-linux-gnu OPENSSL_INCLUDE_DIR=$HOME/kelvin-sysroot/usr/include
export RUSTFLAGS="--remap-path-prefix=$HOME=~" CFLAGS="-ffile-prefix-map=$HOME=~" CXXFLAGS="-ffile-prefix-map=$HOME=~"
export KELVIN_OFFLINE=1 KELVIN_REF=/mnt/d/kelvin/ref KELVIN_KICAD_CONFIG=$HOME/kelvin-rel-config
src=$work/src
pkg=$work/pkg
out=/mnt/c/kelvin-build/release-0.2.0
archive=Kelvin-linux-x86_64.tar.xz
t() { local name=$1 s; shift; s=$(date +%s); "$@" || return; echo "== $name: $(($(date +%s) - s)) s"; }

mkdir -p "$work" "$out"
rm -f "$out/$archive" "$out"/linux-*.png
df -h /dev/shm | tail -1
[ -d "$src/.git" ] || git init -q "$src"
cd "$src"
t source git -c safe.directory='*' fetch -q --depth 1 file:///mnt/c/kelvin-build/v02.git refs/snap/rel-linux
git checkout -q -f FETCH_HEAD
git clean -fdq
git log --oneline -1
t fetch cargo fetch --locked -q
t build cargo build --release --locked --bin kelvin-app --bin kelvin --bin xtask

rm -rf "$pkg"
mkdir -p "$pkg" "$out"
t package cargo run -q --release --locked --bin xtask -- package "$pkg/Kelvin" --stock-from /mnt/c/kelvin-build/kicad-stock/share/kicad
printf '#!/bin/sh\nexec "$(dirname "$0")/bin/kelvin-app" "$@"\n' > "$pkg/Kelvin/kelvin.sh"
chmod +x "$pkg/Kelvin/kelvin.sh"
if ! t package-check cargo run -q --release --locked --bin xtask -- package-check "$pkg/Kelvin" > "$pkg/check.log"; then
  cat "$pkg/check.log"
  grep -q "^sim_run: failed.*ngspice, was not found" "$pkg/check.log" || exit 1
  ! grep -E "failed|not in the package|answers" "$pkg/check.log" | grep -v -E "^sim_ngspice: not in the package|^sim_run: failed.*ngspice, was not found" || exit 1
  echo "package-check: only the simulator failed, and the Linux package holds no ngspice"
else
  cat "$pkg/check.log"
fi

cd "$pkg"
t archive tar -I "xz -T0 -6" -cf "$archive" Kelvin
mkdir unpacked
t unpack tar -xf "$archive" -C unpacked
missing=$(ldd unpacked/Kelvin/bin/kelvin-app unpacked/Kelvin/bin/kelvin | grep "not found" || true)
echo "libraries not found: ${missing:-none}"
ldd unpacked/Kelvin/bin/kelvin-app | awk '{print $1}' | tr '\n' ' '
echo
echo "newest glibc symbol: $(objdump -T unpacked/Kelvin/bin/kelvin-app unpacked/Kelvin/bin/kelvin | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)"

unpacked/Kelvin/bin/kelvin version
cp -r /mnt/d/kelvin/ref/kicad/demos/pic_programmer project
mkdir home
snap() { local name=$1; shift; env -i PATH=/usr/bin:/bin HOME="$pkg/home" KELVIN_OFFLINE=1 timeout 600 xvfb-run -a unpacked/Kelvin/kelvin.sh "$@" --size 1440x900 --scale 1 --snap "$pkg/linux-$name.png" > "$name.log" 2>&1 || { tail -20 "$name.log"; return 1; }; }
t snap-wizard snap wizard --scene start-wizard-kicad --at 1
t snap-board snap board --at 3 "$pkg/project/pic_programmer.kicad_pro"

cp "$archive" linux-wizard.png linux-board.png "$out/"
du -sm Kelvin
ls -l "$archive"
sha256sum "$archive"
du -sm "$CARGO_TARGET_DIR" "$CARGO_HOME"

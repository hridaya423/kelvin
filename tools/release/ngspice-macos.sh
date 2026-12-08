#!/bin/bash
# Builds libngspice and its code models for macOS 11.0 into ~/kelvin-build/ngspice-47/stage/lib.
set -euo pipefail
dir=$HOME/kelvin-build/ngspice-47
sha=894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f
export MACOSX_DEPLOYMENT_TARGET=11.0
flags="-O2 -mmacosx-version-min=11.0"
mkdir -p "$dir"
cd "$dir"
[ -f ngspice-47.tar.gz ] || curl -fsSL -o ngspice-47.tar.gz https://downloads.sourceforge.net/project/ngspice/ng-spice-rework/47/ngspice-47.tar.gz
echo "$sha  ngspice-47.tar.gz" | shasum -a 256 -c -
rm -rf ngspice-47 root stage
tar -xzf ngspice-47.tar.gz
(
  cd ngspice-47
  ./configure --with-ngshared --enable-cider --disable-openmp --disable-debug --disable-dependency-tracking --prefix=/usr/local CFLAGS="$flags" CXXFLAGS="$flags" LDFLAGS="-mmacosx-version-min=11.0" > ../configure.log 2>&1
  make -j8 > ../make.log 2>&1
  make DESTDIR="$dir/root" install > ../install.log 2>&1
)
mkdir -p stage/lib/ngspice
cp root/usr/local/lib/libngspice.0.dylib stage/lib/libngspice.dylib
install_name_tool -id @rpath/libngspice.dylib stage/lib/libngspice.dylib
cp root/usr/local/lib/ngspice/*.cm stage/lib/ngspice/
for file in stage/lib/libngspice.dylib stage/lib/ngspice/*.cm; do
  strip -S "$file"
  codesign --force --sign - "$file"
done
cp -R "$HOME/kelvin-build/stock/lib/ngspice/scripts" stage/lib/ngspice/
chmod -R u+w stage
rm -rf ngspice-47 root

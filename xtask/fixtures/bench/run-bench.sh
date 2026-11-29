#!/bin/sh
cd "$(dirname "$0")/../../.." || exit 1
eval "$(sed -n '/^\[env\]/,/^\[/s/^\([A-Z_][A-Z0-9_]*\) = \(".*"\)$/export \1=\2/p' .cargo/config.toml)"
export TMP=C:/kelvin-build/tmp-bench TEMP=C:/kelvin-build/tmp-bench CARGO_TARGET_DIR=C:/kelvin-build/target-bench
exec "$CARGO_TARGET_DIR/debug/xtask.exe" bench "$@"

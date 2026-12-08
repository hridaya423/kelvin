#!/bin/bash
# Usage: bash tools/ax/bench-ax.sh <label> <task>...
# Runs on the Windows PC from the repository checkout: each task in both arms, one agent run at a time, each check
# in the background beside the next run. Build first (cargo build --profile perf -p kelvin-cli -p xtask) and copy
# kelvin.exe and xtask.exe to BENCH_AX_BIN. Records stay in C:/kelvin-build/tmp-v02-bench/runs/<label>/<arm>/tNN.
set -u
label=$1; shift
bin=${BENCH_AX_BIN:-C:/kelvin-build/bench-v02/bin}
root=C:/kelvin-build/tmp-v02-bench/runs/$label
export TMP=C:/kelvin-build/tmp-v02-bench/tmp/$label
export TEMP=$TMP
mkdir -p "$TMP" "$root"
eval "$(sed -n '/^\[env\]/,/^\[alias/p' .cargo/config.toml | grep ' = ' | sed 's/ = /=/; s/^/export /')"
export BENCH_AX_CLAUDE=${BENCH_AX_CLAUDE:-C:/Users/mukes/bin/npm-global/node_modules/@anthropic-ai/claude-code/bin/claude.exe}
for task in "$@"; do
  dir=$(printf 't%02d' "$task")
  for arm in kelvin kicad; do
    "$bin/xtask.exe" bench-ax run "$task" "$arm" --root "$root" --kelvin "$bin/kelvin.exe" > "$root/$arm-$dir-run.log" 2>&1
    echo "$(date '+%H:%M:%S') $label ran $arm $dir exit $?"
    ( "$bin/xtask.exe" bench-ax check "$task" "$root/$arm/$dir" > "$root/$arm-$dir-check.log" 2>&1
      echo "$(date '+%H:%M:%S') $label checked $arm $dir: $(grep -E '^task ' "$root/$arm-$dir-check.log")" ) &
  done
done
wait
sh C:/kelvin-build/user-files-check
echo "$label done"

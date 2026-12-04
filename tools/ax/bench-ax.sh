#!/bin/zsh
# Usage: tools/ax/bench-ax.sh <label> <kelvin|kicad|check-kelvin|check-kicad> <task>...
# Both arms run and are checked on the Windows PC (the Mac disk is at its floor, orchestrator's note of 2026-12-04 16:10).
# The PC keeps each run in D:/kelvin/build/bench-ax/runs/<label>/<arm>/tNN; records come back to ~/kelvin-build/tmp-bench/runs.
set -u
label=$1; mode=$2; shift 2
lane=bench
wt=/Users/hridyaagrawal/Honey/kelvin-wt/$lane
root=$HOME/kelvin-build/tmp-$lane/runs/$label
pc_root=D:/kelvin/build/bench-ax/runs/$label
pc_root_sh=/d/kelvin/build/bench-ax/runs/$label
kelvin=${BENCH_AX_KELVIN:-D:/kelvin/build/target-v02-$lane/release/kelvin.exe}
pc_claude=C:/Users/mukes/bin/npm-global/node_modules/@anthropic-ai/claude-code/bin/claude.exe
mkdir -p $root

from_pc() {
  mkdir -p $root/$1/$2
  ssh -o BatchMode=yes win-pc "bash -c 'cd $pc_root_sh/$1/$2 && tar -cf - $3'" | tar -C $root/$1/$2 -xf -
}

pc_check() {
  ~/kelvin-build/pc-sh $lane "cargo xtask bench-ax check $2 $pc_root/$1/$3; sh C:/kelvin-build/user-files-check"
}

for task in "$@"; do
  dir=$(printf 't%02d' $task)
  case $mode in
    kelvin|kicad)
      ~/kelvin-build/pc-sh $lane "BENCH_AX_CLAUDE=$pc_claude cargo xtask bench-ax run $task $mode --root $pc_root --kelvin $kelvin; sh C:/kelvin-build/user-files-check"
      pc_check $mode $task $dir; from_pc $mode $dir 'run.json check.json prompt.txt transcript.jsonl stderr.txt' ;;
    check-kelvin|check-kicad)
      arm=${mode#check-}
      pc_check $arm $task $dir; from_pc $arm $dir 'run.json check.json' ;;
    *) echo "unknown mode $mode" >&2; exit 2 ;;
  esac
done

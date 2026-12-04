#!/bin/zsh
# Usage: tools/ax/bench-ax.sh <label> <kelvin|kicad|check-kelvin|check-kicad> <task>...
# kelvin: runs the Kelvin arm on this Mac, then checks it on the PC. kicad: runs and checks the KiCad arm on the PC.
# Runs land in ~/kelvin-build/tmp-bench/runs/<label>/<arm>/tNN (the PC keeps its copy in D:/kelvin/build/bench-ax/runs).
set -u
label=$1; mode=$2; shift 2
lane=bench
wt=/Users/hridyaagrawal/Honey/kelvin-wt/$lane
root=$HOME/kelvin-build/tmp-$lane/runs/$label
pc_root=D:/kelvin/build/bench-ax/runs/$label
pc_root_sh=/d/kelvin/build/bench-ax/runs/$label
xtask=$HOME/kelvin-build/target-$lane/debug/xtask
kelvin=${BENCH_AX_KELVIN:-$HOME/kelvin-build/target-$lane/release/kelvin}
pc_claude=C:/Users/mukes/bin/npm-global/node_modules/@anthropic-ai/claude-code/bin/claude.exe
mkdir -p $root

to_pc() {
  tar -C $root/$1 -cf - $2 | ssh -o BatchMode=yes win-pc "bash -c 'mkdir -p $pc_root_sh/$1 && rm -rf $pc_root_sh/$1/$2 && tar -C $pc_root_sh/$1 -xf -'"
}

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
    kelvin)
      (cd $wt && KELVIN_REF=$HOME/kelvin-ref KELVIN_KICAD_CONFIG=$HOME/kelvin-build/kicad-config KICAD_STOCK_DATA_HOME=$HOME/kelvin-build/stock/share/kicad \
        KELVIN_OFFLINE=1 TMPDIR=$HOME/kelvin-build/tmp-$lane $xtask bench-ax run $task kelvin --root $root --kelvin $kelvin)
      to_pc kelvin $dir && pc_check kelvin $task $dir && from_pc kelvin $dir check.json ;;
    check-kelvin)
      to_pc kelvin $dir && pc_check kelvin $task $dir && from_pc kelvin $dir check.json ;;
    kicad)
      ~/kelvin-build/pc-sh $lane "BENCH_AX_CLAUDE=$pc_claude cargo xtask bench-ax run $task kicad --root $pc_root; sh C:/kelvin-build/user-files-check"
      pc_check kicad $task $dir && from_pc kicad $dir 'run.json check.json prompt.txt transcript.jsonl stderr.txt' ;;
    check-kicad)
      pc_check kicad $task $dir && from_pc kicad $dir 'run.json check.json' ;;
    *) echo "unknown mode $mode" >&2; exit 2 ;;
  esac
done

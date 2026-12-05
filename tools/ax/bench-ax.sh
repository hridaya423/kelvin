#!/bin/zsh
# Usage: tools/ax/bench-ax.sh <label> <kelvin|kicad|both|check-kelvin|check-kicad> <task>...
# Both arms run and are checked on the Windows PC (the Mac disk is at its floor, orchestrator's note of 2026-12-04 16:10).
# Build first: pc-sh bench 'cargo xtask tasks && cargo build --release -p kelvin-cli --bin kelvin' (binaries and boards on drive C).
# To build while a pass runs, give the pass its own copies: BENCH_AX_KELVIN=<kelvin.exe> BENCH_AX_XTASK=<xtask.exe>.
# Agent runs go one at a time; each check runs in the background beside the next agent run.
# The PC keeps each run in C:/kelvin-build/tmp-v02-bench/runs/<label>/<arm>/tNN; records come back to ~/kelvin-build/tmp-bench/runs.
set -u
label=$1; mode=$2; shift 2
root=$HOME/kelvin-build/tmp-bench/runs/$label
pc_root=C:/kelvin-build/tmp-v02-bench/runs/$label
kelvin=${BENCH_AX_KELVIN:-C:/kelvin-build/target-v02-bench/release/kelvin.exe}
xtask=${BENCH_AX_XTASK:-cargo xtask}
mkdir -p $root

pc() {
  ssh -o BatchMode=yes win-pc bash -s <<EOF 2>&1 | grep -v -E "mux_client|ControlSocket"
cd /d/kelvin/build/v02-bench
export CARGO_TARGET_DIR=C:/kelvin-build/target-v02-bench CARGO_HOME=D:/kelvin/build/cargo-home CARGO_INCREMENTAL=0
mkdir -p /c/kelvin-build/tmp-v02-bench/tmp
export TMP=C:/kelvin-build/tmp-v02-bench/tmp TEMP=C:/kelvin-build/tmp-v02-bench/tmp
eval "\$(sed -n '/^\[env\]/,/^\[alias/p' .cargo/config.toml | grep ' = ' | sed 's/ = /=/; s/^/export /')"
export BENCH_AX_CLAUDE=C:/Users/mukes/bin/npm-global/node_modules/@anthropic-ai/claude-code/bin/claude.exe
$1
sh C:/kelvin-build/user-files-check
EOF
}

fetch() {
  mkdir -p $root/$1/$2
  ssh -o BatchMode=yes win-pc "cd /c/kelvin-build/tmp-v02-bench/runs/$label/$1/$2 && tar -cf - $3" 2>/dev/null | tar -C $root/$1/$2 -xf -
}

check() {
  pc "$xtask bench-ax check $2 $pc_root/$1/$3" > $root/$1-$3-check.log
  fetch $1 $3 'run.json check.json prompt.txt transcript.jsonl stderr.txt'
  grep -E "^task " $root/$1-$3-check.log
}

for task in "$@"; do
  dir=$(printf 't%02d' $task)
  arms=$mode
  [[ $mode == both ]] && arms="kelvin kicad"
  for arm in ${=arms}; do
    case $arm in
      kelvin|kicad)
        pc "$xtask bench-ax run $task $arm --root $pc_root --kelvin $kelvin"
        check $arm $task $dir & ;;
      check-kelvin|check-kicad) check ${arm#check-} $task $dir ;;
      *) echo "unknown mode $arm" >&2; exit 2 ;;
    esac
  done
done
wait

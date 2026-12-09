#!/bin/sh
# Engine-only replay of bench_ax tasks: seed each task, run the replay tests once on the seeded copies, run each task's checker.
# Usage: docs/ax/bench-replay.sh <task number>...    (no model call; needs the environment of the build machine; BENCH_CARGO replaces `cargo` with a wrapper)
root=${TMP:-/tmp}/bench-replay
cargo=${BENCH_CARGO:-cargo}
rm -rf "$root" && mkdir -p "$root"
for task in "$@"; do
  name=t$(printf %02d "$task")
  mkdir -p "$root/$name"
  $cargo xtask bench-ax prepare "$task" kelvin "$root/$name" >/dev/null || exit 1
done
KELVIN_BENCH_RUN=$root $cargo test -p kelvin-cli --bin kelvin replay:: -- --nocapture --test-threads=1 --include-ignored
tests=$?
for task in "$@"; do
  name=t$(printf %02d "$task")
  if [ "$task" = 7 ]; then
    work=$root/$name/work
    $cargo run -q -p kelvin-cli -- pcb export pos --format csv --units mm --side both -o "$work/fab/positions.csv" "$work/pic_programmer.kicad_pcb"
    $cargo run -q -p kelvin-cli -- sch export bom -o "$work/fab/bom-plain.csv" "$work/pic_programmer.kicad_sch"
  fi
  if [ "$task" = 12 ]; then
    work=$root/$name/work
    $cargo run -q -p kelvin-cli -- pcb render --side top --width 1600 --height 900 -o "$work/render.png" "$work/StickHub.kicad_pcb"
  fi
  $cargo xtask bench-ax check "$task" "$root/$name"
done
exit $tests

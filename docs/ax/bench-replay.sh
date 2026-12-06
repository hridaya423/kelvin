#!/bin/sh
# Engine-only replay of a bench_ax task: seed the task, run the replay test on the seeded copy, run the task's checker.
# Usage: docs/ax/bench-replay.sh <task number>...    (no model call; needs KELVIN_REF and KICAD_CLI as on the build machine)
for task in "$@"; do
  case $task in
    1) test=a_part_is_placed_routed_and_checked_in_three_calls;;
    3) test=a_footprint_is_swapped_and_checked_in_one_script;;
    4) test=stitching_vias_are_one_edit_call;;
    7) test=a_fabrication_package_is_one_script;;
    *) test=replay_t$task;;
  esac
  dir=${TMP:-/tmp}/bench-replay-t$task
  rm -rf "$dir" && mkdir -p "$dir"
  cargo xtask bench-ax prepare "$task" kelvin "$dir" >/dev/null || exit 1
  KELVIN_BENCH_RUN=$dir cargo test -p kelvin-cli "$test" -- --nocapture --test-threads=1 || exit 1
  cargo xtask bench-ax check "$task" "$dir"
done

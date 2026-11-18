# Lane `views`

Brief: `docs/briefs/lane-views.md`. Branch `t3/views-lane-implementation`. Build directory `C:/kelvin-build/target-views`.

## Round

Round 0: step 0 (merge the old branches), in work.

## Scope in work

Step 0. Merged in order: `t3/sch-scene-2` (`c2b09f6`), `t3/gerbview-ui` (`e0519cc`), `t3/drawing-sheet-editor`
(`5d18b92`), `t3/calculator-ui` (`fb25f00`).

## Next three steps

1. Build `kelvin-app` (release) and fix what the merges broke.
2. Run the tests: `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` (debug) and
   `cargo test --release -j 4 --no-fail-fast -p kelvin-app`.
3. Judge the snapshots of the four merged scopes on the merged head, and report "lane base".

## Last report

None yet.

# Progress: the pick off the frame (stream `speed-click-3`, item A1c)

Branch `speed/click-3` (from `dev` `846ebadec`), worktree `orch-work`. Build directory `C:/kelvin-build/target-bench-app` (profile `perf`), scratch `C:/kelvin-build/tmp-bench-app`. The small cut is `C:/kelvin-build/tmp-bench-app/click/run.sh` (see `docs/progress/speed-click.md`).

`cargo check --workspace --all-targets` passed on `dev` `846ebadec` (the merges `speed/connectivity`, `speed/click-2`, `speed/uhd-gpu`, `speed/bench` together) before any edit: no repair was needed.

## The change

1. **The guess runs on a thread.** `tools::board::point` is split into `gather` (the collector: scene hit test, text hits, footprint boxes, filters, hierarchy, the footprint covers and the obscured prune; it reads the scene and `Pcb`), `decide` (`guess` and the menu labels; it reads only the board snapshot, the pick geometry and plain data) and `finish` (the footprint handles and the candidates). `point` runs the three in a row, as before; the tests and every other caller use it. At the release, the select tool runs `gather` on the frame and, when the heuristics run (more than one hit), hands `decide` to a thread (`shell::pcb::spawn_pick_job`, board snapshot and `PickGeometry` behind `Arc`). A later frame applies the result (`take_pick`, `choose`) when no newer press or Escape came and the board is the same (`Pcb::holds`); else it picks again.
2. **The guess needs no `Design`.** The engine's `coverage` and `coverage_ratios` take the board and a table of the flash state of each plated-through pad candidate on each of its layers (`pad_flashes`, read on the frame from the design's connectivity). `Scope::of_board` builds a scope from a board; `Scope::with_design` calls it. The map of the scope's items is built on first use (`OnceLock`); before, each `coverage` call built it over the whole board.
3. **`text_hits` lays out only the texts under the cursor.** It filters the cached hit boxes first and then resolves the text of each hit, in place of listing every text of the board on each click.
4. **The owner map of the footprints** (`single_footprint_of`) is built by the fill thread after each board load, not on the first click with a selection.
5. **Memory:** the fill no longer renders every text with the inside error (`rendered` held both errors). The text area of a text candidate renders its inside shape when needed and caches only the area.
6. **Headless waits:** a headless frame that waits for the pick thread prints `kelvin: headless pick wait <ms> ms at <t> ms`.

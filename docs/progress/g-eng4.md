# g-eng4: Pengine-14 split of core/design.rs

Done: pure move, no body edits, no renames. `crates/engine/src/core/design.rs` 1587 -> 853 lines.
New files, all under 1000 lines: `core/design/types.rs` 229 (BoardSettings..Held),
`core/design/index.rs` 222 (SheetLink, LiveConnectivity, UuidIndex, BoardSlots, scan_rank,
plus the contiguous helpers between them: connectivity_from_board, ratsnest_pool,
board_connectivity, board_child_counts, forget_child, UuidSlots, SHIFTS_KEPT),
`core/design/libraries.rs` 220 (symbol_library..save_library_footprint plus
lib_symbol/swap_lib_symbol/update_pins), `core/design/swap.rs` 124 (every remaining
swap_* and swap). `design.rs` re-exports the types with `pub use types::{...}`, re-exports
board_connectivity/board_child_counts as `pub(super) use index::{...}`, so no caller
outside core/design changes. `design.rs` has no port line, so no new file has one.

Decisions recorded here, as the brief requires:
- swap_library_file/swap_library_symbol/swap_library_target sit inside the contiguous
  libraries block and stay there; swap_lib_symbol was named for libraries.rs in the
  task text. swap.rs therefore holds the swap_* methods outside that block, plus swap.
- Visibility widened only where the move needs it: moved pub(super) Design methods that
  core siblings call became pub(crate) in libraries.rs/swap.rs; SheetLink fields,
  LiveConnectivity methods and its computing field (read by design_tests.rs),
  UuidIndex/BoardSlots fields and methods, forget_child and UuidSlots became pub(super)
  in index.rs; board_connectivity/board_child_counts became pub(crate) in index.rs with
  the pub(super) re-export above; Held::into_board/into_footprint became pub(super) in
  types.rs (swap.rs calls them).
- One follow-through outside the package file list: core/effects.rs SITES line
  "design.rs 3" -> "design/libraries.rs 3". The effects test counts write/start marks
  per file under src/core; all 3 marks moved to libraries.rs. Recomputed with the
  test's own logic: that is the only delta in the whole core tree.
- Unused imports pruned in design.rs (AssertUnwindSafe, PageInfo, TitleBlock,
  LibraryKind, SymbolLibrary, BoardVariant, LayerDescr, EmbeddedFiles, Lset,
  PlotParams, DesignSettings, SchematicVariants, PoisonError) and imports in the
  four new files are theirs alone.

Proof of a pure move: /tmp/proof_design.py extracts each moved block from the original
file and from its new file, strips pub(super)/pub(crate) qualifiers, and compares.
Result: "proof: 17/17 moved blocks identical (modulo pub(super)/pub(crate) qualifiers), 0 failed"

Verify on the PC (lane g-eng4, build dir C:/kelvin-build/target-v02-g-eng4; disk 51-87 GB
free on C throughout, above the 25 GB start floor):
- cargo check --workspace --all-targets: exit 0 before and after. Warnings 154 lines
  starting with "warning" before and after; per-crate totals equal (kelvin-engine lib 36,
  lib test 14). One intermediate run failed on a transient rustc 0xc0000142
  (STATUS_DLL_INIT_FAILED) in kelvin-render; rerun passed.
- cargo xtask comments: exit 0 before and after, "0 forbidden in 0 files".
- cargo xtask pcb-open-save: exit 1 before and after (pre-existing KiCad Python oracle
  differences). Numbers identical: with project file 153 equal 0 different, without 61
  equal 0 different, legacy kept 4 lost 0, Python oracle .kicad_pro equal 60,
  .kicad_prl equal 60, different 300, without oracle 4. Sorted summary lines
  (including every NO PROJECT ORACLE line) diff-identical before/after.
- cargo xtask sch-open-save: exit 1 before and after. Numbers identical: with project
  file 106 equal 55 different, without 20 equal 174 different, known list new 77.
  Sorted summary lines (including every LOST line) diff-identical before/after.
- cargo te (after only; no baseline run was taken): 3334 running, 3302 passed, 2 failed,
  30 ignored, 1506 s under PC contention. The effects failure is the SITES line above;
  after the SITES fix the single test passes. The pcm_libraries failure is in
  project/pcm_libraries_tests.rs (untouched by this diff): remove_dir_all failed with
  Windows code 123 InvalidFilename at line 119 under the full parallel run; the single
  test passes alone. Reported as a pre-existing parallel-run flake, not hidden.
- cargo ti (after only): 20 test binaries, 144 passed, 0 failed.
- Test list count after: cargo test -p kelvin-engine --lib -- --list | grep -c ': test$'
  = 3334, matching the te run's "running 3334 tests". No before --list count was taken;
  the diff adds and removes zero #[test] items (the only test-code change is the
  effects.rs SITES string).
- No tests kept or strengthened by this package (pure move), so no mutation lines.

Remaining: none for Pengine-14. PC build dir deleted after verification.

# Lane `board`

Brief: `docs/briefs/lane-board.md` (rules: `docs/briefs/lanes.md`). Branch `t3/board-lane-port`. Build directory `C:/kelvin-build/target-board`. Every cargo command:

```
CARGO_TARGET_DIR=C:/kelvin-build/target-board TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask
```

## State

- Round: 1.
- pcb-edit slice 2 is reported (point editing, graphic expansion, lasso selection, barcode hit tests, two panics fixed; the 2,000-sequence oracle). router-board slice 2 is reported; router-board no longer blocks (generators can start, and lane `shell` has the session steps).
- Built and tested, not yet gated: zones (knockouts of text boxes, tables, targets, barcodes, their DRC bounding boxes; `zone.auto_assign_priorities` with six KiCad QA tests), sync (`kelvin pcb update`, `xtask sync-compare` no-op part), footprint-editor (`xtask fp-edit-oracle`).
- Drafted in the scratchpad, not in the tree: `board.swap_pad_nets` and `board.swap_gate_nets` (`edit_tool_move_fct.cpp`).

## Step 0

Merged into the lane branch with `git merge --no-ff`, in the brief's order:

| Scope | Branch | Head | Conflicts and their resolution |
| --- | --- | --- | --- |
| router-board | `t3/route-board-track` | `992fbc7` | `xtask/src/main.rs`: both modules and both subcommands kept (`model3d`, `router`). `xtask/src/pns/mod.rs` merged without a conflict: router-logs' body with router-board's two constructor lines, as `docs/progress/router-logs.md` asks. |
| pcb-edit | `t3/pcb-edit-commands` | `ebd469b` | `core/commands.rs`: both `use` lines and the union of the module list. `PAD::TransformHoleToPolygon` had two copies: pcb-edit's in `pcb/footprint_hull.rs` stays, the copy in `pcb/drc/annular_width.rs` is gone, and `zone_fill/copper.rs` and `items.rs` import the kept one. `PCB_TEXT::TransformTextToPolySet` had two copies (`text_to_poly_set`): the one with the `knockout` argument (zones, vrml) stays; `pcb_select_point.rs` and `footprint_hull.rs` pass `text.knockout`. |
| zones | `t3/implement-zone-fill` | `b535031` | `pcb/expr/mod.rs`: router-board and zones both split `ExprBoard` into a borrowed view and its owned state (`ExprState`, `into_state`, `with_state` against `ExprCaches`, `into_caches`, `with_caches`). One copy stays, `ExprState`; `pcb/teardrop/mod.rs` uses it. |
| sync | `t3/sync-pcb-schematic` | `3851ba8` | `core/commands.rs` (module list, the `zone.fill` row and `sync::UPDATE_FROM_SCHEMATIC` both kept), `core/mod.rs` (`pub mod sync;` beside `mod vcs;`), `kiid.rs` (zones' `increment` and `combine` beside sync's `from_name` and SHA-1). |
| footprint-editor | `t3/footprint-editor-commands` | `b8f30e2` | `core/commands.rs` (all rows kept), `core/commit.rs` (the `Picker` arms: `BoardVariants` of sync beside `Target` and `PadMaster` of footprint-editor). |
| pcb-io-2 | `t3/pcb-io-2-implementation` | `0fae02c` | none |

The WIP commit `3851ba8` of sync ("uncommitted work at the stop of 2026-11-17") removed the write-only counter `new_footprints_count` of the netlist updater and its unused getter. Kept: nothing read the counter. KiCad reads `m_newFootprintsCount` in one place, `m_commit.Push( ..., m_newFootprintsCount ? ZONE_FILL_OP : 0 )`, to refill zones after an update that added footprints; Kelvin's `Commit` has no such flag. Recorded in `docs/progress/sync.md` under "Remains".

The merged head built at once: no compile error and no warning, so no merge fix was needed.

## Next three steps

1. Release build of xtask; `xtask zones-compare` (teardrops and knockouts) and `xtask sync-compare`; record and report the zones and sync slices.
2. `xtask fp-edit-oracle 1 10`; record and report footprint-editor; then the swap commands into `core/pcb_swap_nets.rs` with their tests.
3. The kept-connectivity difference: `item.move` of a filled zone off a pad on `issue25521_zone_names` (oracle #1005, one call) leaves the pad joined to the zone in the kept connectivity, while a fresh build splits them.

## Last report

router-board slice 2, 2026-11-18: tested head `130feab` after `git merge dev-next` (`ad61fa4`, the schematic lane base; 47 conflict hunks in 12 files, two merge fixes).

- Gates (release of `249b540`): `pns-regressions` 2 of 4, strict 0 of 4 (unchanged). `route-oracle 1 1`: attempted 10, completed 9, failed 0, broken 1 (`One-Air-Max` `/RX_CE`, the known zone split).
- Tests (debug, merged head): 1,220 run, 1,219 passed, 1 failed. The failure is `core::sch_connection::tests::a_junction_ends_the_first_stage_and_the_pin_stage_passes_it` (lane `schematic`): its two tests write the same file `kelvin-sch-connection-<pid>/t.kicad_sch` from parallel threads, and one read an empty file (`NoRootList` at offset 0). Alone, the module passes 2 of 2. Before the merge: 1,072 passed, 0 failed.
- Needs of other lanes: lane `shell`, scope `actions`: 13 router-local actions of `router_tool.cpp` are missing from `action::table` (list in `docs/progress/router-board.md`, slice 2 decisions). Lane `schematic`: the test race above.

Lane base, 2026-11-18: head `43175f2` (the six merges, then `dev-next` `1ce6cb6`, documents only). `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` (debug) on `21e5673` (same code): 1,065 passed, 0 failed, 0 warnings (engine library 1,013; engine integration 12, 12, 6, 3; cli 14, 1, MCP 1; xtask 3).

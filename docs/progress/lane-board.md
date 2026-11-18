# Lane `board`

Brief: `docs/briefs/lane-board.md` (rules: `docs/briefs/lanes.md`). Branch `t3/board-lane-port`. Build directory `C:/kelvin-build/target-board`. Every cargo command:

```
CARGO_TARGET_DIR=C:/kelvin-build/target-board TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask
```

## State

- Round: 1.
- Scope in work: router-board (slice 2: code and tests done; gates `pns-regressions` and `route-oracle` running).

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

1. router-board slice 2: gates `pns-regressions` (release, expect 2/4) and `route-oracle 1 1` (release, 10 demo boards), then `git merge dev-next`, tests, slice report.
2. pcb-edit: the oracle of slice 1 (it was at board 7 of 30).
3. zones: teardrops in `zones-compare` (the 11 boards).

## Last report

Lane base, 2026-11-18: head `43175f2` (the six merges, then `dev-next` `1ce6cb6`, documents only). `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` (debug) on `21e5673` (same code): 1,065 passed, 0 failed, 0 warnings (engine library 1,013; engine integration 12, 12, 6, 3; cli 14, 1, MCP 1; xtask 3).

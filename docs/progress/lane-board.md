# Lane `board`

Brief: `docs/briefs/lane-board.md` (rules: `docs/briefs/lanes.md`). Branch `t3/board-lane-port`. Build directory `C:/kelvin-build/target-board`. Every cargo command:

```
CARGO_TARGET_DIR=C:/kelvin-build/target-board TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask
```

## State

- Round: 1.
- pcb-edit slice 2 is reported (point editing, graphic expansion, lasso selection, barcode hit tests, two panics fixed; the 2,000-sequence oracle). router-board slice 2 is reported; router-board no longer blocks (generators can start, and lane `shell` has the session steps).
- zones slice and sync slice reported (2026-11-18, head `9bb0adf`). The swap commands `board.swap_pad_nets` and `board.swap_gate_nets` (`core/pcb_swap_nets.rs`) are in and tested. The kept-connectivity class of `issue25521_zone_names` is KiCad's own anchor asymmetry, not a defect (`pcb-edit.md`).
- footprint-editor slice reported (2026-11-18, head `c8bf574`): `fp-edit-oracle` seeds 1 and 2, 0 different.
- pcb-io-2 has no workable item this round: item 3 waits for the `cleanup` scope, item 6 needs FreeType hinting, and the stock-library upgrade run is too long for a slice (`pcb-io-2.md`).
- generators (`docs/progress/generators.md`): slice 1, the rebuild of tuning patterns and the gate `generators-compare`; slice 2, the delete of tuning patterns alone (`genRemove`) and the pattern's Layer moving its members; slice 3, `board.move_tuning_pattern`; slice 4, the query `board.generators` (the Generators Manager table); slice 5, the point editor on a pattern; slice 6, `board.place_tuning_pattern` (the tuning tools, `CreateNew`, `initBaseLines`). Slices 1 to 6 are reported (2026-11-19 02:12, head `3103b514` plus the progress commit).
- 2026-11-19: the orchestrator merged head `e643a174` into `dev-next`; `dev` and `dev-next` are at `8ec3e9ef`, and the lane branch fast-forwarded to it. The orchestrator's three changes in lane code: `unsafe impl Send for ToolBase` (`router/pns_tool_base.rs`), `library_dir` in `core/footprint_edit/library.rs` reads `design.library_manager`, and `DocId::Footprint(_)` arms in three schematic files. Every footprint library lookup goes through `design.library_manager`.
- `unsafe impl Send for ToolBase` (`router/pns_tool_base.rs`), checked on 2026-11-19 (orchestrator note 3 of 05:20). The types do not make it hold. It holds only by a convention that the compiler does not check.
  - `Rc`: the cell holds `Rc` values. `DrcEngine` holds the compiled rule closures and constants (`libeval` `FuncCall`, `Rc<Value>`, and the `Rc<dyn Comparison>` of a `Value`). `ExprState` holds `Rc<NetClass>`, `Rc<ComponentClass>`, `Rc<LayerChoices>` and the zone outline caches. The DRC cache holds the `Rc<DrcRtree>` trees.
  - A reference leaves the cell. This safe call compiles and returns an `Rc` clone to the caller: `tool.iface().rules().with(|expr| expr.layer_choices.clone())`. The reasons: `ToolBase::iface` gives `&KicadIface`, `KicadIface::rules` gives `&BoardRules`, `BoardRules::with` puts no `Send` bound on its result, and the `net_classes`, `component_classes` and `layer_choices` fields of `ExprBoard` are public. The `R: Send` bound of `ToolBase::with` and `RouterTool::with` (`44c0844c`) closes only the result. The closure can still push a clone into a captured `&mut Vec<Rc<_>>` or into a `thread_local!`. When the `Engine` then moves to another thread, two threads change one non-atomic count.
  - Thread-local: the engine has one, `DISABLE_ARC_CORRECTION` (`geom/geometry_utils.rs:33`). It is a `Cell<bool>` that a scoped guard sets and clears. It holds no `Rc` and no part of the cell, so it does not break the impl. The earlier note "the engine has no `thread_local!`" was wrong.
  - Today no caller keeps an `Rc`. Each `rules().with` and `tool.with` in the engine returns plain values (`i32`, `bool`, `Constraint`, lists of `PatternChange`, `SizeChoice`). No code in `crates/app` or `crates/cli` reaches `ToolBase`: `RouteSession` (`core/route_steps.rs`) keeps its `RouterTool` private. Thus no data race occurs today.
  - What must change: replace `Rc` with `Arc` in each value that the cell holds. In `libeval`: `FuncCall` becomes `Arc<dyn Fn(..) + Send + Sync>`, the VM stack holds `Arc<Value>`, and `Value` holds `Arc<dyn Comparison + Send + Sync>`. In `pcb/expr`: the two class vectors, `layer_choices` and the three zone caches of `ExprBoard`. In `pcb/drc`: the trees of `cache.rs`, `ParentShape` in `rtree.rs`, and the outlines of `geometry.rs`. After that change the cell holds no non-atomic count. The `unsafe impl` must stay, because the dependents hold references into their owner (`&BoardRules`, which its `RefCell` fields make not `Sync`). That part is sound by the structure of the cell: the references point only into the owner, `iface` borrows `&self`, and `ToolBase` is not `Sync`. The cost is one atomic count change for each push and pop of the rule VM. These files are lane `checks` code (`libeval`, DRC) or shared code, so this lane does not change them; reported to the orchestrator.
  - A smaller change keeps `Rc`: make the `Rc` fields of `ExprBoard` private and put a `Send` bound on the result of `BoardRules::with`. It closes the example above, but not the captured-closure and thread-local paths. It is not sound alone.
- 2026-11-19 03:40: the orchestrator merged head `b45d8d24` into `dev-next` (`72dbd027`) and fixed `lines_apart` in `xtask/src/pcb_edit.rs`, which did not compile (E0004: the pair `(Some(_), None)` was covered only by a guarded arm). The lane branch merged `dev-next` at `62e86da5`. From now on a commit that changes code follows a build of its crate.
- 2026-11-19 04:37 (orchestrator): drive C must keep 40 GB free. When no cargo process of the lane runs, delete the workspace artifacts that no build wrote for 3 hours: `cd C:/kelvin-build/target-board && find debug/deps release/deps debug/examples release/examples -maxdepth 1 -type f ! -newermt "$(date -d '3 hours ago' '+%Y-%m-%d %H:%M')" \( -name '*.exe' -o -name '*.pdb' -o -name '*kelvin*' -o -name '*xtask*' \) -delete`. Repeat it after each merge of `dev-next` that changes `Cargo.lock` and at the start of each slice; delete a release test binary that no gate uses; delete nothing outside this directory. Done at 04:40: 3.3 GB to 2.1 GB, drive C 44.6 GB free; `release` holds only `xtask.exe`.
- Rule 14 (parity ledger): rows set with each report from now on. 2026-11-19: 101 rows of scopes router, router-board, pcb-edit, zones and footprint-editor set (65 done, 32 partial, 4 in progress). The scripts that map rows to commands and tests were session files; the rule they follow: a row is done when every command it names has a unit test or a gate, partial when the row is a tool loop (app, M or L) or a part is open, and in progress when no test names a command.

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

1. footprint-editor UI (item 5 of the brief; the orchestrator opened it on 2026-11-19 05:07 because slice 1 of `app-tools` is on `dev-next`): brief `ui.md`, section `footprint-editor`, on the shell's tool loop, keymap and view registry in `crates/app/src/shell/` (no second one); rule 13 of `lanes.md` for placement; gate 4 (`cargo test -j 4 -p kelvin-app`, snapshots with `--snap`, judged by eye). The same rule makes an app action row `done` only when its interactive tool works in the app (router, board editing tools). App builds (orchestrator, 2026-11-19 06:08): release profile only (`cargo test -j 4 --release -p kelvin-app`, `cargo build -j 4 --release -p kelvin-app`), never debug, because a `kelvin-app` build costs 1.5 to 2.6 GB per profile and drive C had 43.8 GB free; run the cleanup of rule 15 before the first app build. Plan of the slice: `footprint-editor.md`.
2. After footprint-editor UI slice 1, the tool slices by ledger weight (orchestrator, 05:20): interactive router, then move and drag, then the drawing tools, then the rest.
3. The cost of one rebuild of a tuning pattern (6.7 s a pattern on jetson; note below).

Note on the rebuild cost: each rebuild makes a new `ToolBase` (`pcb_tuning_pattern::regenerate`): two board clones (`ToolBase::new` and `BoardRules::new`), a full `ConnectivityData::build` when a pad or via removes unused layers (466 such items on jetson; `needs_connectivity`), the rule compile of `DrcEngine::new`, and the world sync. KiCad's `EditStart` also syncs the world for each pattern; its rules read the board's live connectivity, and `GENERATOR_TOOL::RegenerateAllOfType` pushes the commit after each generator, so each pattern sees the connectivity that the previous ones left. A cheaper setup must keep that: the engine's one commit for all patterns recalculates its connectivity only in `Commit::finish`.

## For the orchestrator

- `unsafe impl Send for ToolBase` (`router/pns_tool_base.rs`), the need of lane `checks`: the impl is not sound by types (see "State": a safe `tool.iface().rules().with(|e| e.layer_choices.clone())` returns an `Rc` clone out of the cell). The fix is `Arc` in each value that the cell holds, and these are files of lane `checks`: in `libeval`, `FuncCall` becomes `Arc<dyn Fn(..) + Send + Sync>`, the rule VM stack holds `Arc<Value>`, and `Value` holds `Arc<dyn Comparison + Send + Sync>`; in `pcb/expr`, the two class vectors, `layer_choices` and the three zone caches of `ExprBoard`; in `pcb/drc`, the trees of `cache.rs`, `ParentShape` in `rtree.rs` and the outlines of `geometry.rs`. After it the cell holds no non-atomic count. The `unsafe impl` stays, because the dependents hold references into their owner (`&BoardRules`, which is not `Sync` through its `RefCell` fields); that part is sound by the structure of the cell. Cost: one atomic count change for each push and pop of the rule VM. Lane `board` changes none of these files.
- Shared file `crates/engine/src/action/table.rs` (lane `shell`, scope `actions`): lane `board` appended the 13 router-local actions of `router_tool.cpp` (`PlaceVia`, `PlaceBlindVia`, `PlaceMicroVia`, `SelLayerAndPlaceVia`, `SelLayerAndPlaceBlindVia`, `SelLayerAndPlaceMicroVia`, `CustomTrackViaSize`, `SwitchPosture`, `SwitchRoundingToNext`, `SwitchRounding45`, `SwitchRounding90`, `SwitchRoundingArc45`, `SwitchRoundingArc90`) after `UndoLastSegment`, with KiCad's hotkeys, scopes and texts, because the routing tool needs their rows. The count test of `action/mod.rs` moved from 353 to 366 for `Pcbnew` and from 893 to 906 in all. If lane `shell` added the same rows, keep one copy.
- Keymap test `no_two_rows_of_one_view_share_a_key` got one exception: `pcbnew.Control.layerToggle` and `pcbnew.InteractiveRouter.PlaceVia` both have V in KiCad's default table. `ACTION_MANAGER::RunHotKey` runs the context action of the tool on the stack first, so the routing tool takes V while it is active; `route::action` does the same.

## Reports

lane takeover, 2026-11-19 16:52: session model `claude-sonnet-5-5`, branch `t3/footprint-editor-tools` (this worktree; the lane branch from now on), head `e7ab8dac`.

- Merge: `git merge --no-ff t3/board-lane-port` (`959b2409`) in this worktree: `43aa9f16`, no conflict (7 files: `footprint_editor/mod.rs`, `shell/mod.rs`, `shell/stage.rs`, `core/footprint_edit.rs`, `core/footprint_edit/tests.rs`, `core/mod.rs`, `docs/progress/footprint-editor.md`). The old worktree `t3-749a7840-...` has no uncommitted file (checked by the orchestrator; left untouched).
- Tests before new work (debug, `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`, merged head `43aa9f16`): 1,512 passed, 0 failed, 2 ignored (engine library 1,387 in 304.6 s; 2 dead-code warnings in `import/altium`, not lane code). App (release, `cargo test -j 4 --release -p kelvin-app`, on `e7ab8dac`): 88 passed, 0 failed.
- Step 6a: the footprint editor menu bar is the `FOOTPRINT` table in `shell/palette/menubar.rs` (`menubar_footprint_editor.cpp`: File, Edit, View, Place, Inspect, Tools, Preferences, Help; 83 actions, tested for existence and count), and `View::Footprint` reads it instead of `BOARD`. `View as PNG...` is a menu row without an action, as `Close` and `Set Language` are (`ViewAsPng`). `pcbnew.EditorControl.EditLibFpInFpEditor` (Ctrl+Shift+E in KiCad's keys) opens the library footprint of the first selected board footprint in the editor (`LoadFootprintFromLibrary( fp->GetFPID() )`); in the footprint view it is disabled ("The open footprint is a library footprint."), because KiCad enables it there only for a footprint loaded from the board (`footprintFromBoardCond`), and Kelvin's editor holds library footprints alone. Open: `EditFpInFpEditor` (Ctrl+E, edit the board's own footprint) needs `LoadFootprintFromBoard`.
- Step 6b started: the router's preview. `KicadIface` records `DisplayItem`, `HideItem` and `EraseView` (`pns_kicad_iface/preview.rs`; `Engine::route_preview`), and the app's routing tool (`shell/tools/route.rs`) runs the engine's routing steps. Built, not yet judged on snapshots.
- Step 6b, router mode: step `route.set_mode`, mode actions in the app (`RouteModeShove`, `RouteModeWalkaround`, `RouteModeHighlight`, `RouteModeCycle`), `Emphasis::Hidden` for items a preview replaces. Ledger rows updated in `docs/parity/02-actions-pcb.md` (68, 321, 325 to 328, 334 to 336). Tests: engine library route and action tests 152 passed (151 plus `a_mode_change_applies_to_the_route_in_progress`), app release 88 passed. Snapshots judged: `footprint-menu`, `footprint-menu-file`, `route-head`, `route-commit`, `route-zoom`, `route-shove` (head draws; the script cannot send Shift+R, so shove mode is not shown).
- Merge of `dev-next` (`69b5ac05`) at `a7f3b1dd`: no conflict (the orchestrator merged my `c0b0f123` before; `enable.rs` arms of lane `checks` come first). Tests on `a7f3b1dd` (debug engine, cli and xtask; app release): 1,530 passed, 0 failed, 2 ignored (engine library 1,405 in 296.6 s); app release 99 passed, 0 failed.

## Earlier reports

generators and pcb-edit, 2026-11-19 06:10: `dev-next` `6b9754c3` merged at `3d56ade0` (no conflict, `Cargo.lock` unchanged); tested head `3d56ade0`.

- Build: `cargo check -j 4 -p kelvin-engine -p kelvin-cli -p xtask --all-targets` passes; 2 dead-code warnings in `import/altium/pcb_board.rs` (not lane code).
- Tests (debug): 1,501 passed, 0 failed, 2 ignored.
- generators: vme-wren classified (both boards 89 patterns, 1 equal, stored values reproduced 0). In 5 of 8 sampled patterns the stored value is the length of the tuned line between its two vias (to 20 nm); KiCad 10's path runs pad to pad through the vias, 20 to 28 mm longer. No port defect. No headless KiCad path rebuilds a pattern (kicad-cli, the SWIG module, the IPC API checked), so no jetson case has an independent proof; one GUI session would give it (the user's decision).
- pcb-edit: the 44 reload cases are all classified: 22 the property-choice class of lane `checks`, 21 KiCad's own behaviour, 1 Kelvin defect fixed (`board_item.group` took a teardrop zone; `01dfd87d`, test `group_leaves_out_a_teardrop_zone`). All 18 unconnected differences are classified (`pic_programmer` #1890 is the moved-zone anchor class). The oracle got `--board` (`578bca2c`) and prints 4 edges of an unconnected difference (`a9015ab4`).
- `ToolBase: Send`: not sound by types. Safe code can clone an `Rc` out of the cell (`tool.iface().rules().with(|e| e.layer_choices.clone())`); no present caller does. The fix is `Arc` in the `libeval`, `pcb/expr` and `pcb/drc` values that the cell holds (lane `checks` files; State, above).

merged dev-next, 2026-11-19 05:18: `dev-next` `52c6d5d9` merged at `6ad557aa` (no conflict); tested head `375eca8a`; the commits after it change only progress and ledger files.

- Build: `cargo check -j 4 -p kelvin-engine -p kelvin-cli -p xtask --all-targets` passes; 2 dead-code warnings in `import/altium/pcb_board.rs` (not lane code). Build directory cleaned after the merge (2.1 GB).
- Tests (debug): 1,495 passed, 0 failed, 2 ignored.
- generators: jetson classified with the file measure (head binary; 167 patterns, 17 equal; stored values reproduced 67, not 86, 14 renamed nets). Of the 54 that differ with a reproduced value, 45 have members of another width than `last_track_width`, which KiCad 10's `resetToBaseline` restores (`generators.md`).
- pcb-edit: `pcb-edit-oracle 1 2000` on the binary of `82e2b018`: files equal 1,878, reload order 67, reloaded 44, mixed-layer patterns 6, different 2 (two benign classes at once; the oracle now accepts them, `375eca8a`); unconnected equal 1,970, different 18 (17 classified; `pic_programmer` #1890 not checked); kicad-cli failures 9. Of the 44 reload cases, 38 are classified: 21 are a Kelvin difference in the property choices (lane `checks`), 17 are KiCad's own behaviour; 6 are open.
- Ledger: 102 rows (64 done, 34 partial, 4 in progress): `Properties...` is partial for the layer choices; `Add Barcode` is partial (engine tested, app tool open).

generators and pcb-edit, 2026-11-19 04:00: tested head `f7bfdfd4` after `git merge dev-next` (`72dbd027`).

- Gate (release, binary of `e19a45ac`, the rebuild code of the head before the merge): `generators-compare`: 13 boards (equal 4, different 9, failed 0); 379 patterns, 38 equal; 2,133.2 s. New file measure: stored values reproduced 81, not reproduced 280 (268 of these patterns differ after the rebuild), 18 not counted.
- Classified in `generators.md`: One-Air-Max `d5087ea6`, issue18045 `a715d456`, CM5 (7 of 15 stored values reproduced; 3 differences from KiCad 10's whole-net path; 2 meander shifts open), drc_skew `8dbb7323` (within the arc-centre snap of its meanders). pcb-edit #349 is KiCad's heap-address order. Two of the 46 reload cases checked.
- Tests (debug): 1,384 passed, 0 failed, 2 ignored; 2 dead-code warnings in `import/altium/pcb_board.rs` (from the merge, not lane code).
- Ledger: 101 rows (65 done, 32 partial, 4 in progress); `TuneSingleTrack` and `TuneDiffPairSkew` name their new tests.
- Remains: jetson and the vme-wren boards with the measure; the cost of one rebuild; the other 44 reload cases; the interactive tools in the app (lane `shell`).

generators slices 1 to 6, 2026-11-19 02:12: tested head `3103b514`; `dev-next` (`8ec3e9ef`) has nothing new to merge.

- Gate (release, `946abec9`): `generators-compare`: 13 boards (equal 4, different 9, failed 0); 379 patterns, 38 equal; 2,082.9 s. Of the 2 boards that KiCad 10 wrote, 3 of 4 patterns are equal. The other 11 were written by KiCad 7.99 to 9.99, whose tuning path is shorter than KiCad 10's (`generators.md`).
- Tests (debug): on `0295aa5b`, 1,317 passed, 1 failed (the new placement test, whose status assertion was wrong), 2 ignored; on `3103b514`, the 6 generator tests pass.
- Ledger: 101 rows (65 done, 32 partial, 4 in progress).
- Remains: the rebuild differences, the placement modes single and skew, the per-pattern cost; the interactive tools in the app (lane `shell`).

footprint-editor slice, 2026-11-18: tested head `c8bf574`; `dev-next` (`ad61fa4`) has nothing new to merge.

- Gate (release): `fp-edit-oracle` seed 1: 273 footprints, 897 calls (0 refused), equal 265, equal after a reload 1 (a -180 text angle that KiCad's parser normalizes and its editor keeps), unchanged 7, different 0, errors 0. Seed 2: 273 footprints, 975 calls, equal 268, unchanged 5, different 0, errors 0.
- Tests (debug): 1,236 passed, 0 failed, no warnings.
- Remains: the edits that slice 1 does not cover (pad stack modes, custom primitives, the pad array, zones and groups in footprints, 3D rows); slices 2 and 3 wait for lane `shell`.

zones and sync slices, 2026-11-18: tested head `9bb0adf`; `dev-next` (`ad61fa4`) has nothing new to merge.

- Gates (release): `zones-compare`: boards 143 equal, 4 different, 12 without oracle; zones 2,062 equal, 38 different; fill 82.8 s against KiCad's 5,319.4 s; unported knockouts 0. `sync-compare` (no-op part): of 40 boards with a schematic and an empty parity list, 11 unchanged, 29 changed only where parity does not check, 0 changed where it checks, 0 failed.
- Tests (debug): 1,236 passed, 0 failed, no warnings (engine library 1,117).
- Remains: zones, the 4 different boards and the items of `zones.md`; sync, the repair and back-annotation parts of the gate and the items of `sync.md`.

router-board slice 2, 2026-11-18: tested head `130feab` after `git merge dev-next` (`ad61fa4`, the schematic lane base; 47 conflict hunks in 12 files, two merge fixes).

- Gates (release of `249b540`): `pns-regressions` 2 of 4, strict 0 of 4 (unchanged). `route-oracle 1 1`: attempted 10, completed 9, failed 0, broken 1 (`One-Air-Max` `/RX_CE`, the known zone split).
- Tests (debug, merged head): 1,220 run, 1,219 passed, 1 failed. The failure is `core::sch_connection::tests::a_junction_ends_the_first_stage_and_the_pin_stage_passes_it` (lane `schematic`): its two tests write the same file `kelvin-sch-connection-<pid>/t.kicad_sch` from parallel threads, and one read an empty file (`NoRootList` at offset 0). Alone, the module passes 2 of 2. Before the merge: 1,072 passed, 0 failed.
- Needs of other lanes: lane `shell`, scope `actions`: 13 router-local actions of `router_tool.cpp` are missing from `action::table` (list in `docs/progress/router-board.md`, slice 2 decisions). Lane `schematic`: the test race above.

Lane base, 2026-11-18: head `43175f2` (the six merges, then `dev-next` `1ce6cb6`, documents only). `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` (debug) on `21e5673` (same code): 1,065 passed, 0 failed, 0 warnings (engine library 1,013; engine integration 12, 12, 6, 3; cli 14, 1, MCP 1; xtask 3).

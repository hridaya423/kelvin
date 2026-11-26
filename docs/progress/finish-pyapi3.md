# finish-pyapi3

Rows: `docs/parity/12-programs.md` lines 177 (row 1) and 180 (row 2). Gate: `cargo xtask pcbnew-compare`, calls in `xtask/fixtures/pcbnew/pyapi3_calls.py` (`pyapi3_only.py` runs that file alone).

## State

Every member of the classes of both rows is present: `xtask/fixtures/pcbnew/coverage.py` lists no missing name for BOARD (214), BOARD_ITEM, BOARD_CONNECTED_ITEM, EDA_ITEM, BOARD_DESIGN_SETTINGS, NETINFO_ITEM, NETINFO_LIST, NET_SETTINGS, NETCLASS, TITLE_BLOCK, UNITS_PROVIDER, SETTINGS_MANAGER, EDA_SHAPE, EDA_TEXT, PCB_SHAPE, PCB_TEXT, PCB_TEXTBOX, PCB_FIELD, the dimension classes, PCB_GROUP, PCB_REFERENCE_IMAGE, TEXT_ATTRIBUTES, PCB_PLOT_PARAMS, TEMPLATE_FIELDNAME, IPC356D_WRITER, TRACKS, PADS, DRAWINGS.

Gate `pyapi3_only.py` (KiCad's Python is the oracle), 2026-11-24:

| board | calls | equal | different | missing |
| --- | --- | --- | --- | --- |
| pic_programmer | 1985 | 1985 | 0 | 0 |
| interf_u | 1993 | 1993 | 0 | 0 |
| StickHub | 1993 | 1993 | 0 | 0 |
| One-Air-Max | 1993 | 1993 | 0 | 0 |

Engine side: named queries `dimension.update`, `textbox.attributes`, `shape.polygon`, `shape.bezier_points`, `item.text_polygons`, `board.generators` (`crates/api/src/pcb/query_item.rs`, `query_board.rs`). Python side: `_dimension_set.py`, `_textbox_set.py`, `_eda_text_set.py`, `_eda_shape_set.py`, `_items_text.py`, `_items.py`, `_design.py`.

## Limits (not oracle-checked or not persisted)

- SETTINGS_MANAGER: `GetPreviousVersionPaths`, `ReloadColorSettings` and `LoadProject`/`SaveProjectAs`/`SaveProjectCopy` with arguments crash the oracle (wx assert). They exist and follow the C++ code; no call compares them.
- PCB_TEXTBOX margins, border flag and border width, and the unit of an automatic dimension, travel through `KelvinSetItemSettings` (`KelvinTextBoxSettings`, `dimension_units`) into the engine model. Items inside a footprint do not receive the settings.
- Board groups cannot be created through the API message set; the group-in-board paths of `PCB_GROUP` follow the C++ code and the calls cover groups loaded from a file only.
- A dimension in automatic units uses the unit that the engine reports (`dimension.update`, `units`): a loaded dimension has millimetres, a new one has the user units of the board.
- `DeepDuplicate(True, None)` hangs the oracle; no call covers it.
- `BOARD.Generators()` returns opaque `PCB_GENERATOR *` pointers (count from the engine), as the oracle does; the tuning pattern members are not exposed.
- Engine nets are re-derived after a layer change through the API (pre-existing); calls that read the net run before layer changes.

## Full `calls.py` run (all call files in one process, 2026-11-24)

Causes of the carry-over differences, all fixed:

- KiCad's `LSET.AllCuMask()` and `LSET.UserMask()` return references to statics. `ClearCopperLayers()` and `AddLayer()` change them for the whole process, and later pads get another layer set. The calls `lset.static_alias`, `lset.static_alias2` and `lset.static_alias_restored` restore them. Kelvin copied `PAD.PTHMask()` out of the static `AllCuMask` and wrote into it (`_pad_extra.py`).
- `pcbnew.SaveBoard(path, board)` moves the project of the board to the new path (`SETTINGS_MANAGER::SaveProjectAs`). A later `LoadBoard` of the old path starts a project with default visible items. `_board_extra.py` keys the visible items by project path and `SaveBoard` renames the key.
- KiCad's Python crashes in `PLOT_CONTROLLER.OpenPlotfile` on a damaged heap. The call `zonefiller` holds its `BOARD`, and the `plotter2.*` calls run early in `calls.py`.
- `Clone()` of a dimension needed the board. It copies the measured value and the units now.

- Gate numbers, `compare.py` on all call files in one process (2026-11-24, after the third merge of `dev`):

| board | calls | equal | different |
| --- | --- | --- | --- |
| pic_programmer | 75,465 | 75,459 | 6 |
| interf_u | 76,485 | 76,475 | 10 |

- Both boards, 4 calls: the oracle crashes (access violation, code 3221225477) in `pr.bezier.loose.footprint.box` (lane pyapi_read: `holder.Add(shape)` on a `FOOTPRINT(...)` copy, then `GetBoundingBox`). The calls `pr.bezier.rebuilt.footprint.box`, `bc3.crash.text_vars` (`PCB_BARCODE.SetBarcodeText('${TITLE} ${REFERENCE} ${UNKNOWN}')`) and `bc3.crash.shown` have no oracle value. The crash calls are quiet in a fresh process and in the `*_only.py` gates. They run at the very end (`LATE_CALLS` in `calls.py`), so no other call is lost.
- Both boards, 2 calls (lane pyapi_zmisc): `textvars.expand.empty_board` and `textvars.board.empty_board`. They differ when `pyapi_zmisc_only.py` runs alone too. The merge of two text variable designs in `dev` (`_project_data` of `a79a6e883`, `project_resolver` of `c03ad6f68`) gives `${PROJECTNAME}` and `${VCSHASH}` unresolved for `BOARD()`. `board_resolve` called the removed `_title_block_var`; it calls `title_block_resolve` now. The owners of the two designs decide the rest.
- interf_u, 2 calls: `ipc356d.Write.skip_unconnected` and `ipc356d.Write.keep_unconnected` (lane pyapi_zmisc). After the `edit.track.*` calls of `calls.py` the engine derives the net of the via at X 27998, Y 5472 again: PC-AEN, where KiCad keeps PC-RST. It is the limit "engine nets are re-derived after a layer change" above. The calls are equal when `pyapi_zmisc_only.py` runs alone.
- Lane files run in sorted order, with `*barcode*` last (`calls.py`).
- `LSET._static` returns the shared mask again (`_lset.py`): KiCad returns `const LSET &`, and the calls `lset.static_alias*` show it. The change of `92c92e22b` (copy per call) hid the defect of `PAD.PTHMask()`, which now returns its own value.

## Update 2026-11-25 (agent pyapi3, branch `t3/pcbnew-python-bindings-1`)

Gate runs go through `compare.py` directly with a copy of the fixtures, the package and the binary (`C:/kelvin-build/tmp-pyapi3/snap-*`), so edits do not change a running gate.

- Item 6 fixed (`api_kitchen_sink`, cut of `calls.py` to the first 1274 calls: 1274 of 1274 equal). `GetDrawings` follows the board order (query `board.drawing_order`, also for `PCB_TARGET`): the API lists items by kind. `PCB_TRACK` and `PCB_SHAPE` with a solder mask are on the mask layer (`IsOnLayer`, `HasItemsOnLayer(F_Mask)`).
- Item 5 fixed (`issue14008`: 2548 of 2548 equal with the kitchen sink). `BOARD.Markers()` holds one `PCB_MARKER` for each DRC exclusion of the project that resolves (`_markers.py`: port of `BOARD::ResolveDRCExclusions` and `PCB_MARKER::DeserializeFromString` and `SerializeToString`). `m_DrcExclusions` and its comments hold the resolved exclusions after load. The marker `KIID` is random in KiCad: the call `board.user_units` lists class, serialized string, position, layer, type, scale and box of each marker, not the UUID.
- Item 4 fixed (`connect`, calls up to `ipc356d.Write`: 4355 of 4355 equal). Cause 1: the plot of a polygon with arcs (`fp_poly` of a rotated footprint) rebuilt the arcs from their end points and moved the points by up to 5 nm; the chain keeps its points and arcs now (`brditems_text.rs`, `parsed_chain`). The SVG and PostScript of `B.Mask` differed from `kicad-cli`. Cause 2: `PLOT_CONTROLLER` plots a layer that the board does not enable (the Gerber of `B.SilkS` on `connect` is an empty file); `kelvin pcb export gerbers --plot-sequence` plots the first layer of the sequence without the enabled-layer filter.
- Items 1 and 2 do not reproduce. Whole-suite `calls.py` (all `pyapi*_calls.py` in one process, 2026-11-25, copy of the tree in `C:/kelvin-build/tmp-pyapi3/snap-n4`): pic_programmer 78,423 of 78,423 equal, interf_u 79,441 of 79,441 equal. `textvars.expand.empty_board`, `textvars.board.empty_board`, `ipc356d.Write.skip_unconnected` and `.keep_unconnected` are among them. A text variable of `BOARD()` goes through one design (`_textvars.project_resolver` over `BOARD._project_data`; the other one is gone since `d6c7ce5dd`).
- The whole-suite run does not run the four calls that crash KiCad's own Python at the end (`pr.bezier.loose.footprint.box`, `pr.bezier.rebuilt.footprint.box`, `bc3.crash.text_vars`, `bc3.crash.shown`); the crash comes or stays away with the heap state, and counted 5 differences. They run in `pyapi_read_only.py` and `pyapi2_only.py`.
- Item 3 (`lset.*`) does not reproduce: the `lset` calls are equal on the notes-b slice of 11 corpus boards (`connect`, `issue14008`, `api_kitchen_sink`, `custom_pads`, `issue12831`, `issue10697`, `groups_load_save`, `footprints_load_save`, `issue14130`, `issue18142`, `component_classes`) and in the whole-suite runs of `connect` and `issue12831`.
- Open, found on the way (whole suite on `connect`, 41 of 80,015 different, not in the six items): 3 `GetEffectiveShape` calls of `pad3` raise `TypeError`; `pad2.mut.clone.ZoneLayerOverride`; `b3.sorted_pads` (pad order); `ei1.text.desc2` (trailing space of a text description); `nc.ns.composite` (`netclasses_map` size 0, KiCad 6); about 30 dimension calls (`ed.PCB_DIM_*.Update*`, `ChangeHeight`, `dimu.*`) raise `ApiError`. `issue12831`: `edit.zone_fill.digest` (zone fill lane); both sides stop with exit code 1 at `pad2.mut.clone.bad.angle`.
- User settings check: `sh C:/kelvin-build/user-files-check` reports the write time 2026-11-24 22:24:35 of the user's `kicad_common.json` or `kicad.json`, the one that the plugins agent wrote down above. I started `kicad-cli` only through `C:/kelvin-build/kcli` (once, for `export svg` and `export gerbers` on a copy of `connect`).

## Update 2026-11-25, later (agent pyapi3)

Done and committed on `t3/pcbnew-python-bindings-1` (merged `dev`; `cargo check --workspace --all-targets` passes; `cargo xtask comments` reports 0 forbidden):

- `connect` whole suite: 80,015 of 80,015 equal (was 41 different). Fixes: `GetEffectiveShape` on pads, `PAD` copy drops the zone layer overrides, `GetSortedPadListByXthenYCoord` (query `board.sorted_pads`, MSVC sort order), item description ellipsis (`aFull`), default net class description, custom pad shapes in `PADSTACK.Compare`, pad solder mask and paste margins on both sides (engine parse, pack, unpack, setters), `BOARD_DESIGN_SETTINGS.LoadFromFile`, and the dimension calls (`commit.rs`: a Python session keeps items on layers that the board does not enable).
- `issue12831` reaches its end: 72,572 of 72,573 equal; the one difference is `edit.zone_fill.digest` (zone fill lane).
- `issue4257` (v20200119, no project file): 71,672 of 71,677 equal. Fixes: legacy `(setup` keys in `BOARD_DESIGN_SETTINGS` (`_design.py`, port of `parseSetup`/`parseDefaults`: track width list, via sizes, edge clearance, line and text values, dimension units and precision), the `host` token as generator, and the three legacy flags and `(visible_elements ...)` (`strtol` saturates at 0x7FFFFFFF) read from the board file (`_board_extra.py`). The last two fixes and the UUID masking came after this run; they are checked on a targeted repro (equal to KiCad), not on a whole-suite rerun.
- Gate harness: `compare.py` turns off the Windows crash dialog for its child processes (a crashed oracle once held the run for 80 minutes). `pyapi_plugins_calls.py` skips the board DSN export on `issue4257`, where KiCad's own Python crashes.
- `pyapi3_calls.py` masks random UUIDs on boards without `(uuid` (`LEGACY_UUIDS`).

Open (no whole-suite rerun after the last fixes):

- `custom_pads`, `issue22267`, `issue25580` ran at snapshot c6, before most fixes above. Their counts: 59,566 of 68,111 (oracle crash at `b3.zone_intersection.self`, 8,542 calls only on the Kelvin side), 74,360 of 78,015 (oracle crash, 3,653 calls only on the Kelvin side), 74,976 of 76,413 (712 missing; zones without uuid get random UUIDs in KiCad).
- `issue18142` (zones with uuid, teardrops) was not run.
- `ed.TRACKS.iterator.next` on `issue22267`: KiCad's container returns the static type `PCB_TRACK` for a via; Kelvin lists return the dynamic class.
- `fp3.children[...]` footprint box on `issue25580`: KiCad's footprint box cache depends on call history; equal in isolation.

## Update 2026-11-26 (agent pyapi3, branch `t3/pcbnew-python-bindings-1`)

Gate runs go through `compare.py` on a snapshot (`C:/kelvin-build/tmp-pyapi3/snap-1`: fixtures, package, binary), four demo boards unless noted.

- Item 1, `PCB_VIA.IsPointOnEnds`: KiCad's via keeps `m_Start` and `m_End` apart. `SetStartEnd(a, b)` on a via (call `bc3.base.via.start_end`) leaves the end at `b`, so the later `IsPointOnEnds` calls of the same via give 512, 1024 and 0. The Python via has one position now plus an end offset (`_end_offset_nm`): `SetStart`, `SetEnd`, `SetStartX/Y`, `SetEndX/Y`, `GetEnd*`, `SetPosition` (clears the offset), `Move`, `Rotate`, `Flip`, `Mirror`, `Clone` follow `PCB_TRACK` and `PCB_VIA`. Probe on `pic_programmer` (oracle against Kelvin, 11 states): equal. `--extra`: 72,385 calls, 72,385 equal, 0 different (was 24 different).
- Item 2, `GetEffectiveShape`: `--extra` 0 different; `--pyapi2` 23,176 calls, 0 different. The default run is in the table below.
- Item 3, `TRACKS` raw accessors (`__getitem__` with an index, `front`, `back`, `iterator`, `begin`, `end`, `rbegin`, `rend`) return an object of the static type `PCB_TRACK` for a via or an arc, as the oracle does (probe on `issue22267`: equal; `__iter__` and `list()` still return the dynamic class). Class `TRACK_STATIC_VIEW` in `_items.py` forwards to the item and hides the names that `PCB_TRACK` lacks. Insertion into a `TRACKS` stores the item, not the view (`_SwigSequence._stored`). `pyapi3_only.py`: 2,000 of 2,000 equal on `pic_programmer`, 6,024 of 6,024 on `StickHub`, `One-Air-Max`, `interf_u`.
- Item 4, jetson `GetBoundingBox` (text `Rev. ${REV}`, size 2,384,711 nm as in the oracle): the call asked the server for the box of every footprint, pad, track, drawing and zone of the board in one request, and that request did not end in 25 minutes. `BOARD._bounding_box` asks for a chunk that starts at the item and doubles from 16 to 4,096 items per miss. The call answers in 7.6 s (the first server request after the load builds the connectivity: 7 s; each later request about 0.5 s); the next boxes come from the cache.

## Final state 2026-11-26 (agent pyapi3)

Gate: `compare.py` on snapshots `snap-1` (items 1 to 4, four demo boards) and `snap-5`, `snap-6`, `snap-7` (QA boards; the whole suite `calls.py` in one process). Last commit of the fixes: `7cdaf7c01` and later; `git merge dev`, `cargo check --workspace --all-targets` and `cargo xtask comments` (0 forbidden) pass.

| Item | State | Gate numbers | Cause if open |
| --- | --- | --- | --- |
| `IsPointOnEnds` on vias | fixed | `--extra`: 72,385 of 72,385 equal (was 24 different) | |
| `GetEffectiveShape` TypeError | fixed | default, four demo boards: 321,000 of 321,000 equal (snap-1, `runD-demo`); `--extra` 72,385 of 72,385; `--pyapi2` 23,176 of 23,176 | |
| `TRACKS` iterator class (`PCB_TRACK` for a via) | fixed | `pyapi3_only.py`: 2,000 of 2,000 on `pic_programmer`, 6,024 of 6,024 on three more boards; `issue22267` equal | |
| jetson `GetBoundingBox` | fixed | answers in 7.6 s, same value (2,384,711 nm) | |
| `custom_pads` | fixed | 68,463 of 68,463 equal, 0 missing (snap-6) | |
| `issue22267` | fixed | 78,028 of 78,028 equal (snap-5 and snap-7); the oracle exited with code 0 in both | In one of three oracle runs (snap-6) KiCad's `GetEffectiveTextShape` of the text `${DWG_NUMBER}-B_Mask.gbr` gave another box (10 calls different); the oracle result changes with the heap state, Kelvin does not, and the earlier oracle crash at this call has the same cause |
| `issue25580` | open | snap-7: 76,120 calls, 76,093 equal, 15 different, 12 missing (was 735 different, 712 missing) | 2 `fp3.children` footprint boxes depend on the call history of KiCad's box cache; 24 calls (`GetJumperPadGroup`, `GetNetTiePads`, `GetNetTieCache` of the first six pads of two footprints) name other pads on the two sides because the pad list of the shared `board` differs after the earlier `edit.pad` mutations (not traced: the debug run stopped at `fi.dimension` on both sides); 1 digest (`pr.project.saved.digest`) of the saved board differs by one line set that I did not trace |
| `issue4257` | fixed | 72,038 of 72,038 equal, 0 missing (snap-6; was 5 different) | |
| `issue18142` | fixed | 68,360 of 68,360 equal, 0 missing (snap-6) | |

Fixes of this session for item 5 (`crates/api`, `crates/engine`, package `pcbnew`):

- Python `SaveBoard` writes the project files of a board without a project (defaults of KiCad: `meta.version` 3, empty `top_level_sheets`, pad size 1.27), keeps the visible layers of the `.kicad_prl`, writes the visible items that a script or a legacy file changed, and for a legacy `(setup` writes its design rules, defaults, pad size, zone clearance, track and via lists and its `(net_class` blocks into the `.kicad_pro` (`legacy_project_overrides`, `apply_loaded_net_settings`). Probes against the oracle: `issue4257`, `issue25580`, `custom_pads` equal.
- `ProjectFile::complete_for_save` rounds the scaled parameters through internal units (out of range gives the default) and migrates `hole_near_hole` to `hole_to_hole`.
- Python commits and `ZONE_FILLER.Fill` leave teardrop zones alone (`issue18142` zone fill: saved board identical to the oracle).
- `FOOTPRINT.Duplicate(addToParentGroup, aCommit=None)` needs its first argument; `BOARD.GetTrackLength` takes a `PCB_TRACK` only.
- Gate: names, values and file digests mask uuids that the board file does not hold (the six teardrop zones of `issue25580` get random uuids in KiCad); `to_refs.id` is skipped on a board without footprints.

Calls that never ran on the KiCad side: none counted. Known gap that stays: a detached item (`FOOTPRINT(board)` and so on) has an empty uuid in Kelvin and a random one in KiCad.

## Close of `issue25580` 2026-11-26 (agent pyapi3, later)

Gate: whole suite `calls.py` on `issue25580` in one process, snapshot `C:/kelvin-build/tmp-pyapi3/snap-9`: **76,108 of 76,108 equal, 0 different, 0 missing**. Both sides printed `DONE 76108`. `cargo xtask comments`: 0 forbidden.

| Item | State | Numbers | Cause |
| --- | --- | --- | --- |
| 24 calls: `GetJumperPadGroup`, `GetNetTiePads`, `GetNetTieCache` | fixed | 24 different or missing, then 0 | `FOOTPRINT::swapData` is `std::swap(*this, *image)`. The move constructor and the move assignment add each pad, zone and drawing with `ADD_MODE::INSERT` (`push_front`), so they reverse the lists. After the two `SwapItemData` calls of `edit.footprint.SwapItemData` (`swap_state`) both footprints hold their pads in reverse order (8, 77, 6, 5, 4, 3, 2, 1). `FOOTPRINT._swap_children` reverses pads, zones and graphics now (the first footprint gets the reversed list of the second, the second gets the first list unchanged, as in the C++ code). `BOARD._refresh` and `FOOTPRINT._load_children` keep the order of the children that they already hold (`in_kept_order`); before, a refresh took the order of the server again. Bisect: cuts of `calls.py` (oracle 1 to 2 s per cut) put the reversal between line 1300 and 1326. |
| `pr.project.saved.digest` | fixed (gate) | 1 different, then 0 | `PCB_IO_KICAD_SEXPR` writes the zones sorted by uuid. Six of the ten zones of the board have no uuid in the file (teardrops), so KiCad gives them random uuids and the order of the saved zones changes on every run: three oracle saves of the same board gave three different files. With the lines sorted, Kelvin and the oracle files are equal (0 lines in either difference). `calls.py` (`RANDOM_SAVE_ORDER`) sorts the lines of `text_digest` and of `pr_saved_digest` when the board has a zone without a uuid. |
| 2 calls: `fp3.children` footprint boxes | masked in the gate | 3 of 8 calls different between two oracle runs with the same script (`fp3.children[467db2a3...].False`, `[89505aff...].True`, `[97e4d525...].False`); the earlier caches show the same four footprints with changing boxes | The footprint box of `GetBoundingBox(False)` after `Add` of shapes to a copy changes between identical KiCad runs, so no call history decides it. The shape boxes of the same calls are equal in both runs. `p2_child_shapes` returns the shape boxes and whether the footprint box contains all of them (true in all 16 oracle values). |

Oracle non-determinism seen on the way: the `step.box.*` calls differ between two oracle runs of the same script too (54 calls, `resistor_tht`, `soic8`, `led`, `lqfp48`, `electrolytic`, `to220`, `usb_a`, `dip8`, `buzzer`): KiCad's box of a transformed STEP model. The gate compares them against the untouched box with a tolerance (`step_equal`), and they pass.

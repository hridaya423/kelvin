# Lane `pyapi2`

Stream `py2-extra`. Branch `t3/pcbnew-python-bindings` (from dev `1a77fad67`). Build directory `C:/kelvin-build/target-pyapi2`. Scratch `C:/kelvin-build/tmp-pyapi2`. Gate calls: `xtask/fixtures/pcbnew/pyapi2_calls.py` and `pyapi2_pad_calls.py`.

Stopped at 20:28 on 2026-11-23 by the user's order of 20:21. The work below is Python only. It was not compiled with cargo (no Rust changed). The Python files compile (`python -m py_compile`).

## For the orchestrator

- Step 0 (20:10): hook test gave result B ("no such file"). KiCad programs start only through `cargo xtask`, `C:/kelvin-build/kcli` and `C:/kelvin-build/kpy`.
- The gate mechanism (`pyapi*_calls.py` glob in `calls.py`, `compare.py`, `extra_only.py`, `--extra`) was copied from branch `t3/pyapi-lane-implementation`. The merge of `dev` will find the same content.
- Each `pyapi*_calls.py` file runs in its own copy of the globals. A new calls file must define its own `board`, `p2_pads`, and so on. It cannot reuse names of another file.
- The cold engine build finished (`C:/kelvin-build/target-pyapi2`, 9 min 34 s). No process of this lane runs now.
- Nothing of this lane is committed to `dev`. Rows are NOT done.

## What was read

KiCad 10.0.8 sources in `D:/kelvin/ref/kicad/pcbnew/`: `padstack.h/.cpp`, `pad.h/.cpp`, `pad_utils.cpp`, `pcb_track.h/.cpp` (via members), `board_stackup_manager/board_stackup.cpp` (`GetLayerDistance`, `BuildDefaultStackupList`). Brief and AGENTS.md of the lane.

## Findings (behaviour of KiCad's own Python, from the oracle)

- `std::optional<bool>`, `std::optional<enum>` and `const std::optional<int>&` returns are opaque `SwigPyObject`. By-value `std::optional<int>` returns are int/None.
- `std::optional<...> const &` setter arguments (`SetFrontPostMachining`, `SetPrimaryDrillCapped/Filled`) raise TypeError for every value, None included. `Serialize`/`Deserialize` raise TypeError. `std::function` arguments raise TypeError.
- `const &` returns alias live memory. A call must copy the value at once (`snap` in `pyapi2_pad_calls.py`).
- `PAD.ClonePad()` keeps the parent footprint and the board (`GetBoard()` is not None). `Clone()` returns `EDA_ITEM` (no `Padstack()`). Python-owned shapes passed to `PADSTACK.AddPrimitive` crash KiCad: never use them in a call.
- `ShowPadShape(int)` takes the int as a layer, not a shape (SWIG picks the `PCB_LAYER_ID` overload).
- `PCB_VIA.GetMinAnnulus(layer)` raises TypeError (the `wxString*` argument is required). `ValidateViaParameters` returns an opaque object for every input.
- The Python `kipy` proto in `C:/kelvin-build/kipy-venv` is older than `crates/api/proto`. New fields (`zone_layer_overrides`: Via field 9, Pad field 15; `is_free`: Via 10; `fab_property`: Pad 16) are read as unknown fields (`_unknown_varint`, `_unknown_message` in `_items.py`).
- `custom_name` and `custom_shape_in_zone` of a padstack have no field in `PadStack` of the proto. They are kept on the Python proto as unknown fields 14 (varint) and 15 (string) of `PadStack`. The server does not know them: they do not survive a reload. A Rust change is needed to make them real (see Remains).

## Done (all uncommitted before this commit, now in it)

- `crates/api/python/pcbnew/_padstack.py`: native `PADSTACK` class. It ports `padstack.cpp` Deserialize/Serialize (`unpack`/`pack`), `Compare`, `Similarity`, the backdrill logic and the per-layer accessors. `PADSTACK(None)` is standalone. `PADSTACK._bound(owner)` is a live view that re-packs the owner's proto on each write (`Padstack()` of `PAD` and `PCB_VIA`). For vias the layer list of the proto is kept on write. Opaque returns use `SwigPyObject`. First compare on interf_u: PADSTACK calls equal except the items listed under Remains.
- `crates/api/python/pcbnew/_pad_extra.py` (new): `PADSTACK_FORWARD` (shared by PAD and PCB_VIA: post machining, drill flags, backdrill, secondary/tertiary drill, `SetRemoveUnconnected`, `ConditionallyFlashed`, `SetPadstack`, zone layer overrides, `IsBackdrilledOrPostMachined`, `GetPostMachiningKnockout`, Serialize/Deserialize errors) and `PAD_EXTRA` (`ClonePad`, the five static masks, `Compare`, `SameLogicalPadAs`, `SharesNetTieGroup`, `SetFrontShape` with the IPC rounding default, `SetSizeX/Y`, `SetDelta`, `SetOffset`, rounding/chamfer setters, anchor shape, custom-shape-in-zone option, drill setters, thermal setters, pad-to-die setters, `SetFPRelativeOrientation`, `ShapePos`, `SwapShapePositions`, `ShowPadShape`, `ShowLegacyPadShape`, `HasExplicitDefinitionForLayer`). Wired into `PAD` in `_items.py`. `PCB_VIA` is NOT wired yet.
- `crates/api/python/pcbnew/_stackup.py` (new): `layer_distance(board, a, b)`, a port of `BOARD_STACKUP::GetLayerDistance` over the `(stackup` section of the board file, with the default stackup of `BuildDefaultStackupList` when the file has none.
- `_items.py`: `_touch` skips detached clones (`_detached`, set by `ClonePad`). `_padstack_reads.py`: backdrill getters now use the padstack model; `GetSubRatsnest` reads `_sub_ratsnest`.
- Fixtures: `xtask/fixtures/pcbnew/pyapi2_calls.py` (PADSTACK) and `pyapi2_pad_calls.py` (PAD reads and mutations on a clone, PCB_VIA reads).
- Gate state on `interf_u` (`pad2` prefix only; run with `C:/kelvin-build/tmp-pyapi2/oracle.sh <board> pad2`, then `kelvin.sh <board>`, then `python diff.py pad2 250`): equal 829, bad 250. No board of the four was run in full. Row 1 and row 2 are open.

## Open diffs of the last run (interf_u, prefix pad2)

- `GetSolderMaskExpansion(layer)`, `GetSolderPasteMargin(layer)`, `GetBoundingRadius`, `CanFlashLayer(layer)`: missing on PAD. Port `PAD::GetSolderMaskExpansion` / `GetSolderPasteMargin` (pad.cpp lines 1707 to 1830) using `board.GetDesignSettings().m_SolderMaskExpansion`, `m_SolderPasteMargin(Ratio)` and the footprint local margins (DRC-rule branch needs the engine). `CanFlashLayer(l)` is `FlashLayer(l, True)`: port pad.cpp lines 470 to 545 (the existing `PAD.FlashLayer` in `_items.py` is too simple). The connectivity branch needs `CONNECTIVITY_DATA` of lane pyapi.
- `masks` (TypeError in Kelvin): check `LSET._from` and `|` on LSET in `_pad_extra.py` (`PTHMask` uses `LSET.AllCuMask() | LSET._from(...)`).
- `SetDelta`: Kelvin returns (0,0). `GetDelta` of PAD reads `trapezoid_delta` only when the shape is a trapezoid in `unpack`. The oracle keeps the value for every shape. Fix `_unpack_copper_layer` and `pack` to keep `trapezoid_delta_size` for all shapes.
- `SetDrillSizeX` on a circle drill: KiCad sets y = x only when the drill shape is circle (`SetPrimaryDrillSizeX`, pad.cpp 557). The existing `SetPrimaryDrillSizeX` in `_padstack_reads.py` does not do that.
- `ImportSettingsFrom` (port pad.cpp 2540), `DeletePrimitivesList`, `GetPrimitives`, `AddPrimitive`, `AddPrimitiveShape`, `AddPrimitivePoly`, `AppendPrimitives`, `ReplacePrimitives`, `FlipPrimitives`, `Recombine`: not written. Primitives live in the padstack model (`custom_shapes` per layer); the oracle expects TypeError for bad arguments and an opaque object for `GetPrimitives`.
- PADSTACK diffs not fixed yet: copy constructor semantics (`PADSTACK(stack)`), custom-name pointer similarity.
- Run the whole `pad2`/`via2` prefix again after each fix; the first run printed only these diffs besides the items above.

## Remains (how to build each)

Row 1: `FOOTPRINT` (101), `PAD` (109), `PADSTACK` (79), `PCB_VIA` (67), `PCB_TRACK` (10), `PCB_ARC` (5), `PCB_BARCODE` (48). The list of missing names with their SWIG signatures is in `C:/kelvin-build/tmp-pyapi2/missing.txt` (regenerate with the lane's `pcbnew-coverage` list if the scratch is gone).

- PCB_VIA: add `VIA_EXTRA(PADSTACK_FORWARD)` with `_overrides_field = 9`, wire into `class PCB_VIA` in `_items.py`. Members to port from `pcb_track.cpp` (read lines 640 to 760, 1285 to 1470, 1576 to 1600, 1717 to 1842, 2015 to 2140): `SetLayerPair`, `SetTopLayer`, `SetBottomLayer`, `LayerPair`, `SanitizeLayers`, `HasValidLayerPair`, `SetDrillDefault`, `SetIsFree`/`SetIsNotFree` (unknown varint field 10, `_append_varint`), `SetFrontWidth`, `SetKeepStartEnd`, the tenting, covering, plugging, capping and filling mode setters (they set `has_solder_mask`, `has_covering`, `has_plugging` of `model.front`/`model.back`, and `is_capped`/`is_filled` of `model.drill`: None for FROM_BOARD, True, False), `GetOutermostConnectedLayers` (connectivity), `FlashLayer(int | LSET)`, `ValidateViaParameters` (static, opaque return), `GetWidthConstraint`/`GetDrillConstraint` (opaque), `GetMinAnnulus` (TypeError without the 2nd argument). `PCB_TRACK`: `SetHasSolderMask`, `SetLocalSolderMaskMargin`, `GetEndPoint`, `ApproxCollinear`, Serialize/Deserialize errors; `PCB_ARC`: `IsCCW`, `IsDegenerated`. `PCB_BARCODE`: 48 getters and setters on the proto barcode fields.
- HitTest, `GetEffectiveShape`, `GetEffectivePolygon`, `BuildEffectiveShapes`, `TransformShapeToPolygon`, `TransformHoleToPolygon`, `GetBoundingRadius`, `GetOwnClearance`, courtyard and hull members: need engine queries. `KelvinQuery` (named query) is on branch `t3/pyapi-lane-implementation` (`crates/api/src/pcb/query.rs`, `Session.query`), not yet on dev. Add own handler modules with the prefixes `pad.`, `footprint.`, `zone.`; the engine has `pad_geom.rs`, `item_polygons.rs`, `footprint_hull.rs`, `footprint_layers.rs`, `shape_geom.rs`, `drc/geometry.rs`.
- FOOTPRINT (extend `_items_footprint.py`): variants (`AddVariant`, `GetVariant(s)`, `HasVariant`, `RenameVariant`, `DeleteVariant`, `Get*ForVariant`), net-tie members (`AddNetTiePadGroup`, `ClearNetTiePadGroups`, `MapPadNumbersToNetTieGroups`, `GetNetTiePads`, `BuildNetTieCache`, `GetNetTieCache`), jumper groups, `GetPad(position, layers)`, `GetNextPadNumber`, `GetNextFieldOrdinal`, `Models`/`Add3DModel`, `SetFPID`/`SetFPIDAsString`, `IsLibNameValid`, `SetAllowMissingCourtyard`, `SetAllowSolderMaskBridges`, `SetDuplicatePadNumbersAreJumpers`, `MoveAnchorPosition`, `IncrementReference`, `ClearAllNets`, component class members, the `Check*` members (`std::function` arguments raise TypeError in KiCad), `Serialize`/`Deserialize` (TypeError), courtyard, hull, `GetLayerBoundingBox`, `GetFpPadsLocalBbox`, `HitTest*`, `CoverageRatio`. `PAD.SharesNetTieGroup` already calls `parent.MapPadNumbersToNetTieGroups()`, which does not exist yet.

Row 2: `ZONE` (82), `ZONE_SETTINGS` (23), `ZONE_FILLER` (1), `ZONE_LAYER_PROPERTIES`. Not started. `_zone_settings.py` has instance attributes only: add class-level properties for the `m_*` members plus `ExportSetting` and `SetupLayersList`. `_zone_fill.py` has `Fill`, `SetProgressReporter`, `IsDebug`, `GetProgressReporter`. `ZONE` lives in `_items.py` (class `ZONE`). Probe KiCad's behaviour with `C:/kelvin-build/tmp-pyapi2/probe/pr.sh <exprfile>` (one expression per line, variable `pad` is a pad of the probe board; copy the probe `probe.py` to add `zone`, `fp`).

Rust (needed to close the rows honestly):
- Add `custom_shape_zone_mode` (enum) and `custom_name` (string) to `PadStack` in `crates/api/proto/board/board_types.proto` (use fields 14 and 15 to match the Python side) and pack/unpack them in `crates/api/src/board/footprint.rs`. Run `cargo xtask comments` before the commit.
- Merge `dev` (it should carry `KelvinQuery` by then) before adding queries.

## Next step

1. Merge `dev`. Fix the open diffs above (masks, delta, drill X, margins, `CanFlashLayer`, primitives, `ImportSettingsFrom`) and re-run `pad2` on interf_u until equal.
2. Wire `VIA_EXTRA`; add `via2` calls; compare.
3. FOOTPRINT, then ZONE classes, each with its calls and a one-board run; then the four boards in the background with `KELVIN_PCBNEW_ORACLE_CACHE=C:/kelvin-build/tmp-pyapi2/oc`.
4. Set the rows in `docs/parity/12-programs.md` only with the four-board evidence.

## Tools in the scratch folder `C:/kelvin-build/tmp-pyapi2/`

`oracle.sh <board> <prefix>` (KiCad Python, writes `o_all.txt`, about 5 s), `kelvin.sh <board>` (writes `k_all.txt`; uses the plugins binary `C:/kelvin-build/plugins-bin/kelvin-b6b665c3.exe`, set `KELVIN_BIN` to use the new `target-pyapi2` build), `diff.py <prefix> <width>`, `probe/pr.sh`, `b_interf/interf_u.kicad_pcb` (board copy), `oc/` (oracle cache).

# finish-pyapi

Row: `Python scripting: pcbnew package, board read calls` (`docs/parity/12-programs.md`, stream `checks-extra`). Status `done` on 2026-11-24.

## Measure

`xtask/fixtures/pcbnew/coverage.py` (run with `C:/kelvin-build/kipy-venv/Scripts/python.exe -I`): 4,065 of 4,077 class members present. No member of the row's classes is missing. The 12 absent names belong to `EDA_GROUP` (the package reaches them through an instance) and `KIID.Hash`.

The members that no gate call covered were those that `read_calls.py` skips (SWIG objects, arguments) and the argument members that no call file names. About 45 names: the variant family, `GetField`, `GetNextFieldOrdinal`, `GetNextPadNumber`, `IsLibNameValid`, `IsPointOnEnds`, `GetEffectiveTextShape`, the zone fill reads, `GetStandardLayerName`, `IsLayerEnabled`, `GetZoneList`, `GetHighLightNetCodes`, `HasFlag`, `IsType`, `GetMsgPanelInfo`, `GetStroke`.

## Gate

`cargo xtask pcbnew-compare --pyapi-read` runs `pyapi_read_calls.py` (new flag in `xtask/src/pcbnew_compare.rs`).

| boards | calls | equal |
| --- | --- | --- |
| interf_u, pic_programmer, StickHub, One-Air-Max | 14,479 | 14,479 |
| api_kitchen_sink, issue22267, issue23704, issue22826 (copies in `D:/kelvin/checks/qa-boards`) | 11,752 | 11,752 (issue22267 re-run after the text variable cure: 3,119 of 3,119) |

Regression runs after the changes: `--read` 32,418 of 32,418; `pyapi_only` 687, `pyapi2_only` 4,914, `pyapi3_only` 1,985, all equal on pic_programmer.

## Cures found by the gate

- `FOOTPRINT.GetField(int)` takes a `FIELD_T` id (not a list index) and creates the missing field; `GetNextFieldOrdinal` = max ordinal + 1; `PCB_FIELD` ordinal of a non-user field is 0.
- `IsType` and `GetMsgPanelInfo` raise `TypeError` (KiCad has no SWIG typemap for their vector arguments). `Visit` no longer calls `IsType`.
- The wxString arguments of `GetVariant`, `HasVariant`, `Get*ForVariant`, `GetFieldValueForVariant`, `GetNextPadNumber`, `IsLibNameValid` take any object (`str()`), like KiCad.
- Pointer type names without `const` (`GetComponentClass`, `GetVariants`); `GetStaticComponentClass` returns a pointer.
- `BOARD.GetStandardLayerName` is `LayerName` (`undefined`, `Rescue`, `User.10` and up); `IsLayerEnabled`, `GetFilledPolysList`, `HasFilledPolysForLayer`, `IsPointOnEnds`, `GetEffectiveTextShape` check argument types; `GetEffectiveTextShape` honours `aBBox` and `aAngle`.
- `GetZoneList` and `GetHighLightNetCodes` return opaque pointers; `HasFilledPolysForLayer` tests the key, not the point count.
- Text variables fall back to the board properties (`${DWG_NUMBER}` on issue22267); this closes the text item difference of the plot note.

## 2026-11-24, second pass (this agent)

- Item 1 (issue22267, "differs by 2 lines"): not a zone fill fault. `cargo xtask zones-compare issue22267`: 2 zones equal. The 2 lines were the board properties: KiCad's `SaveBoard` runs `BOARD::SynchronizeProperties()` (properties := project text variables). Kelvin's `SaveBoard` does the same through the command `board.set_properties`; the saved file equals KiCad's with and without a project file.
- Item 5: the board session carries its project (`board.project` query: name, text variables, VCS hash). `PROJECTNAME`, `VARIANT`, `VARIANT_DESC`, project text variables and the title block expansion follow `BOARD::ResolveTextVar`. Gate calls `pr.project.*`, `pr_saved_digest`, boards issue22267 and issue12831 with `.kicad_pro` in `D:/kelvin/checks/qa-boards`.
- Item 4: `GetField(0)` creates the field through the engine command `board.add_footprint_field` (write call `KelvinCommand`, new in `board_commands.proto`; `Session.command`). Resending the whole footprint was lossy (-0.0 model offsets, a pad polygon point, `net_tie_pad_groups`). The saved file equals KiCad's.
- Item 2: bezier points rebuilt at load as KiCad's `RebuildBezierToSegmentsPointsList` (80 points where the wrapper kept 8); `GetLength` follows `VECTOR2::EuclideanNorm`; `GetBezierPoints` returns the stored list. `PCB_SHAPE(footprint)` takes the footprint as parent (not as board). New field `EdaShape.stored_bezier_points`: the `footprint.bbox` query takes the stored lists of script-built beziers (like `arc_centers`), so a never-rebuilt bezier gives KiCad's box. Gate calls `pr.bezier.*`, `pr.shape.parent.*`.
- Item 3: `GetComponentClassAsString`, `GetStackupMode`, `GetStackupLayers` answer over `KelvinQuery` (`footprint.component_class`, `footprint.stackup`). `GetLink` is memory only in KiCad too (no file token): equal. Pad, via and track teardrop reads were equal already (api_kitchen_sink, issue19405, issue18142). Gate board `fp_stackup_classes` (component_classes.kicad_pcb with 2 custom footprint stackups).
- Found by the gate on issue18142: `PCB_VIA.IsBlindVia`, `IsBuriedVia` (by layers, not by type), `HasDrilledHole` (false for a micro via) and `GetLayerName` (`BOARD_ITEM::m_layer`, always F.Cu) now equal.

## Gate (second pass)

| gate | boards | calls | equal |
| --- | --- | --- | --- |
| `--pyapi-read` | interf_u, pic_programmer, StickHub, One-Air-Max | 14,927 | 14,927 |
| `--pyapi-read` | api_kitchen_sink, issue22267, issue23704, issue22826, issue12831, fp_stackup_classes | 16,420 | 16,420 |
| `--read` | the 4 boards | 32,418 | 32,418 |
| `--pyapi2` | the 4 boards | 23,176 | 23,176 |
| `--read` | issue18142 | 1,496 | 1,496 |

## Left

- `GetStroke` and `SetStroke` of classes other than `PCB_SHAPE`: KiCad asserts (modal dialog); listed in `ASSERT_CALLS` of `coverage.py`, not in the gate.
- `ShowSyntaxHelp` and `GetMsgPanelInfo` with a frame: need a wx window or a GUI frame.
- `PCB_SHAPE.Flip` of a detached shape and `PCB_SHAPE.Clone()` of a bezier: KiCad crashes or raises `TypeError`; not in the gate.
- `GetFields()` UUIDs of a footprint whose file gives its fields no UUID: random on each load in KiCad and in Kelvin (issue19405_roundrect_teardrop); no fix possible.
- `SaveBoard` writes no `.kicad_pro` and `.kicad_prl` (KiCad's `SaveProjectAs` does); not read by any gate.
- A board variant that a script sets is not written to the saved file by `SaveBoard`; no gate reads it.
- `FOOTPRINT` resend through the API stays lossy for -0.0 model offsets, one pad polygon point and `net_tie_pad_groups` ("1,2" becomes "1, 2"); the field creation avoids it with the engine command.

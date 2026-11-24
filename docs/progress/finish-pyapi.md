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

## Left

- `GetStroke` and `SetStroke` of classes other than `PCB_SHAPE`: KiCad asserts (modal dialog); listed in `ASSERT_CALLS` of `coverage.py`, not in the gate.
- `ShowSyntaxHelp` and `GetMsgPanelInfo` with a frame: need a wx window or a GUI frame.
- Project text variables (`.kicad_pro`), `PROJECTNAME`, `VARIANT` in text: the board session carries no project; not a read member.
- `GetField(0)` of a footprint creates a field in memory only; the field is not saved.

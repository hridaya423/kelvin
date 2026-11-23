# Lane `schematic`: libraries, schematic editing, text variables, variants, symbol editor, simulation

Read `lanes.md` first; its rules apply. Build directory: `C:/kelvin-build/target-schematic`. Lane index: `docs/progress/lane-schematic.md`.

Design bar: `docs/design-bar.md` applies to the symbol editor UI, footprint-assignment and design-blocks panels (rule 13 of `lanes.md`).

## Step 0: merge order

| Scope | Branch | Head on 2026-11-18 |
| --- | --- | --- |
| library | `t3/implement-library-brief` | `e99efba` (WIP commit last) |
| sch-edit | `t3/schematic-edit-commands` | `a06f12c` |
| text-vars | `t3/schematic-text-vars` | `81c6b57` |
| variants | `t3/port-schematic-variants` | `eeec5ef` (WIP commit last, progress file only) |
| symbol-editor | `t3/symbol-editor-engine-commands` | `8af8ebf` |
| footprint-assignment | `t3/footprint-assignment-slice1` | `bacb2f4` (WIP commit last) |
| design-blocks | `t3/implement-design-blocks` | `c3892ec` (WIP commit last) |
| sim | `t3/sim-models-port` | `094fd3d` |

## Scopes, in order

1. **library** (blocks symbol-editor, footprint-assignment, design-blocks, and footprint-editor of lane `board`). Brief `library.md`, progress `docs/progress/library.md` (on its branch). Report slice 1 as soon as library tables load, list and search symbols and footprints with numbers on KiCad's stock libraries; name the functions that list the items of a library and load one item.
2. **sch-edit**. Brief `sch-edit.md`, progress `docs/progress/sch-edit.md`. Slice 1 is on `dev` (35 commands, annotation). Slice 2 was in work: `wire.break` and `wire.slice` through the move loop, then the rest of the brief and the open rows.
3. **text-vars**. Brief `wave6.md`, section `text-vars`. 46 commits not merged: its first slice report is due; run its gate and report.
4. **variants**. Brief `wave6.md`, section `variants`.
5. **symbol-editor**. Brief `ui.md`, section `symbol-editor`. Engine commands first; then the symbol checker, rescue, chooser and viewer queries. The editor UI starts when slice 1 of `app-tools` (lane `shell`) is on `dev-next`; the orchestrator tells you.
6. **footprint-assignment**. Brief `ui.md`, section `footprint-assignment`. Engine slice first; replace its temporary footprint listing by the library API of scope 1.
7. **design-blocks**. Brief `ui.md`, section `design-blocks`. Engine slice first. `xtask/src/design_blocks_oracle.py` came in with the WIP commit: keep it only if the gate needs it and no Rust harness can do the same.
8. **sim**. Brief `wave5.md`, section `sim` (and `sim-models.md` for what exists). The gate `sim-compare` with KiCad's QA simulation tests was added before the stop; run it and report.

## Scope move of 2026-11-23 02:03

The scope `design-blocks` (7 open rows, weight 20) goes to lane interchange and the scope `text-vars` (1 row, weight 8) to lane output: their queues were at 17 and 9 rows.

## Scope move of 2026-11-23 03:55

The stream `sch-extra` is yours (18 open rows, weight 26): the four image converter rows (from lane board), Update Schematic from PCB (the action row of lane board and the dialog row of lane views: the two swap options are a port of the back-annotation code of KiCad), Click and Double-click for a running tool, Cross-probing with the pin and the pad as the target, `eeschema.InteractiveSelection.SyncSelection` (from lane plugins), the violation `bus_to_net_conflict` and Color settings: Override individual item colors (from lane checks), and seven IPC API commands (`InjectDrcError`, `InteractiveMoveItems`, `RunAction`, `FlipItems`, `HitTest`, `SaveCopyOfDocument`, `SaveSelectionToString`, from lane plugins).

## Scope move of 2026-11-23 05:55

The row "Legacy schematic import: the ERC of `electric.sch` equals `kicad-cli sch erc`" is yours, in the stream `sch-extra` (from lane interchange).

## Scope move of 2026-11-23 07:30

To lane interchange (`ix-extra`): the six IPC API commands. New in `sch-extra` (from lane output): the context menu of the schematic editor and Eeschema editing options; lane shell made the selection of a single symbol pin by its uuid (`05c341877`), which the pin entries need.

## Scope move of 2026-11-23 12:56

To lane board (`board-extra`): IPC API command `HitTest`. Rule 37 ruling of the orchestrator, 2026-11-23: the item that the violation `bus_to_net_conflict` names follows the heap-address order of a `std::map` in KiCad; that order cannot exist outside KiCad's program, so Kelvin keeps its stable order: deviation accepted, entry in `docs/deviations.md`, row `done`.

## Scope move of 2026-11-23 16:58

Work order of the relay, 2026-11-23 16:50 and 16:54 (the user: "ok hmu as soon as its 100"; "i want to make sure 100% means like fully 100% is done"). 100 % means: every row is `done`; no row has an `unverified: ` note (its full gate ran on the whole corpus and passed, or its interactive test ran); the row list is complete against KiCad's own lists. Order of work in a lane: feature rows, then the set-aside rows (speed rows, database drivers, the 5 zone fills as an exact port, the Board painter layer), then the `unverified: ` list. The one exception: a Space mouse row closes with `unverified: no 3Dconnexion device`. No route round the session boundary (rule 31). Yours: Symbol Properties item 4, then the list check of every `TOOL_ACTION` of the KiCad source and of the ERC item codes.

## Scope move of 2026-11-23 18:34

Yours (stream `sch-extra`), from the list check of the dialog classes by lane views: Symbol chooser; Symbol chooser panel; Schematic data sources; Preferences page Symbol Editor > Toolbars; Preferences page Schematic Editor > Field Name Templates. Each is a port of the KiCad dialog and closes verified by its control list (the relay's ruling of 17:02): control list, choices and defaults compared with the source, a judged snapshot, a test that opens it, changes the fields, applies and checks the written file.

## Scope move of 2026-11-23 20:16

The streams `symbol-editor` and `sch-edit` (15 rows with an `unverified: ` note) went to the new lane symedit. Do not work on them. Yours stay: `sch-extra` (the Symbol chooser rows first), `sim`, `sch-io`, `plot-2`.

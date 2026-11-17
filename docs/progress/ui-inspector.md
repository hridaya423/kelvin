# Stream: ui-inspector

Branch `t3/ui-inspector-slice`. Build directory `C:/kelvin-build/target-ui-inspector`, release profile only. Every cargo command runs alone with `-j 4`, `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` and `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`. Snapshots go to `D:/kelvin/snaps/ui-inspector/`; the snap scripts are copies in `D:/kelvin/ui-inspector/`.

Brief: `docs/briefs/ui.md`, section `ui-inspector`.

## Files

| File | Holds |
| --- | --- |
| `crates/app/src/shell/props.rs` | The selection's property rows: one `Picked` per item with the context `item.set` gives it (`Surroundings`), the common value, and `Edit`: how the row edits or why it is read-only |
| `crates/app/src/shell/inspector.rs` | The panel: rows on `virtual_rows`, the list height in whole rows, the field, the switch, the list chevron, the swatches, the error line, the overlay at the root |
| `crates/app/src/shell/inspector/value.rs` | `UNIT_BINDER` and `PG_*_EDITOR`: the editor text, parsing with units and arithmetic, the JSON of `item.set`, the validator message in user units |
| `crates/app/src/shell/inspector/edit.rs` | `valueChanging`, `valueChanged`, `onCharHook`: the draft, one transaction per edit, commit on Enter, Tab and focus loss, Escape |
| `crates/app/src/shell/inspector/choose.rs` | `NET_SELECTOR::getListContent` and `updateLists`: the list of a choice row, the net filter |
| `crates/app/src/shell/inspector/color.rs` | `DIALOG_COLOR_PICKER`: the channels, the defined colours, Clear Color |
| `crates/app/src/shell/inspector/scenes.rs` | The snapshot scenes `inspect-<kind>` and `inspect-<kind>-edit` |
| `crates/app/src/shell/inspector/gate.rs` | The gate test: 20 properties through the inspector and through `item.set` give the same file text |

Shared files, appended only: `model.rs` (the `PropValue::Layer` variant, the `Property::edit` field), `stage.rs` (`describe_selection` calls `props::groups` with the picked items), `mod.rs` (the `Ui::inspect` field and its default, `commit_blurred` in `poll`, the overlay child of the root, the scene rows).

## Slice 1: edit every property kind in place

| Item | State |
| --- | --- |
| Lengths, areas, times with units and arithmetic | written: `value::parse`, unit tests |
| Angles (degrees, decidegrees, `EDA_ANGLE`) | written: `value::parse`, unit tests |
| Enums as a list | written: `choose.rs` |
| Booleans as a toggle | written: a switch; Space and Enter flip it, a press flips it |
| Text | written: escaped as `QuotedStr` |
| Colours with a swatch and the picker fields | written: `color.rs`, unit tests |
| Nets with search | written: `choose.rs`, unit test of the order and the filter |
| Net classes | no row: `BOARD_CONNECTED_ITEM` "Net Class" has no setter and KiCad hides it from the properties manager |
| Layers with the layer colours | written: the board's enabled layers in `UIOrder`, copper only where `updateLists` says so, swatches from the shell palette |
| Mixed writes to every item | written: one transaction with one `item.set` per item |
| A refused value shows KiCad's message at the row | written: the front item's validator, `"%s: %s"`, limits in user units |
| The last row scrolls into view | written: whole-row list height, `virtual_rows` in a scroll viewport; to check in a strip |
| Gate test | written, not run |
| Snapshots | not taken |

Not built yet: compiling, the gate run, the snapshots, the strips, the bench.

## Decisions

- The inspector runs the front item's validator before the call, as `valueChanging` does, to get KiCad's message in user units. The engine also validates every item in `item.set`; its message, when it refuses, shows as is.
- A value that equals the current value on every item makes no transaction, so no undo entry.
- `PG_NET_SELECTOR_EDITOR` offers `<create net>: X`. Kelvin does not offer it: there is no net creation command yet.
- The indeterminate entry `-- mixed values --` shows only for a mixed selection. Choosing it leaves the items as they are.
- The ratio editor shows `NOT_A_VALUE` for text that does not parse.
- An integer property in decidegrees rounds the typed degrees.
- KiCad shares one `UNIT_BINDER` between rows and changes its data type per row. Kelvin sets the data type per property.
- The picker shows the channels and the defined colours on one face; KiCad's RGB and HSV bitmaps are not drawn. A double click on a defined colour does not close it.
- The draft keeps the ids of the items it edits, so a field that loses focus to a canvas press commits to the items it opened on.
- The panel has no sliding hover highlight: rows with an error line are taller than a row, so each editable row draws its own hover fill.

- A length past the `int` range wraps, as KiCad's `long` (32 bits on Windows) and its `int` setter wrap it: "5000 mm" for a track width writes 705.032704 mm. KiCad gives the track width no validator, so it does the same.
- `PCB_VIA` masks "Width", "Start X" and the other track rows, so a track and a via share only "Locked" and "Net".

## For properties-2 and engine-core

- `item.set` addresses top-level items only. Pads, footprint fields and symbol pins are not reachable, so the pad snapshot and the field tables wait for it (slice 2).
- The engine's validators keep their limits in internal units; the inspector formats them in user units for the message.
- A KiCad 5 project gives a footprint the time stamp of its symbol (`video`: footprint `00000000-0000-0000-0000-0000269c6109` and its symbol in `bus_pci.kicad_sch`). `Design::find_one` then answers `AmbiguousItem`, so the `item` query and `item.set` refuse the footprint, and `describe_selection` shows no inspector for it. The scenes and the gate test pick a footprint whose id no symbol shares. `item.set` needs a way to name the document.

## Snapshots

None yet.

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
| The last row scrolls into view | done: whole-row list height, `virtual_rows` in a scroll viewport; strip `last-row` ends on the via's last row, "Max Width Ratio", whole |
| Gate test | passes: 20 properties of 9 item kinds give the same file bytes and the same modified documents through the inspector and through `item.set` (`gate.rs`, 56 s) |
| Snapshots | taken, judged by eye; list below |

Slice 1 is done. The pad and its idle and edit snapshots wait for the engine (see "For properties-2 and engine-core").

## Slice 2: the panel rules, field tables, stack rows, keyboard, undo

| Item | State |
| --- | --- |
| Hidden rows (`IsHiddenFromPropertiesManager`, `IsHiddenFromDesignEditors`) | done in slice 1 (`props::groups`) |
| Available rows (`IsAvailableFor`, `AvailableWhen`) | done in slice 1: `properties::get` answers `NotAvailable` |
| Read-only rows (`IsWriteableFor`, read-only for the whole selection when one item refuses) | done in slice 1 |
| Order: groups of the first type, then the new groups of the other types; rows by display order | done in slice 1 |
| A row whose choices differ between the selected types is hidden (`extractValueAndWritability`) | done (lane `shell`): `props::choices`, test `a_row_whose_choices_differ_between_the_selected_types_is_hidden` (a hierarchical and a directive label share "Shape" with other lists). Each item's row is the one available for it (`properties::find_for`), as `get` reads it |
| Field rows: footprint, symbol and sheet fields in "Fields" | done read-only (lane `shell`, `props::field_rows`): one row per field name that the class has no property for, a footprint's "Value" first, then name order; a field that one item lacks makes the row mixed. Test `footprint_fields_show_as_rows_after_the_reference`. Editing waits for the engine (see "For properties-2 and engine-core") |
| Via stack rows (tenting, covering, plugging, capping, filling, backdrill, post-machining) | shown from the registrations; see `strip-last-row.png` |
| Pad and pad stack rows | blocked: the engine cannot address a pad |
| Keyboard travel: Tab, Shift+Tab, Enter, Escape restores | done in slice 1; `strip-tab-travel.png`, `strip-refused.png` |
| One undo step per edit, one for a mixed edit | done: one item (`strip-edit-width.png`); two tracks of different widths, test `a_mixed_edit_is_one_undo_step` (lane `shell`) |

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
- KiCad takes the group and row order of a mixed selection from the first type of a `std::set<TYPE_ID>`, that is the smallest `typeid::hash_code`, which differs between compilers. Kelvin takes the type of the first selected item.
- A directive label has two "Shape" properties: its own (`FLAG_SHAPE`) and the label base's (`LABEL_SHAPE`, not available for it). KiCad's `GetProperty` returns the first of `m_allProperties`, which `rebuild` sorts by pointer, so the result depends on heap order. Kelvin takes the one available for the item, as `properties::find_for` does. A hierarchical and a directive label together hide the row either way.
- KiCad registers a field property once per name for the whole session, so its row order depends on the selections before. Kelvin orders the field rows of each selection by name, after a footprint's "Value". The rows show a field's base text; the current variant's text waits for a current variant in the app.
- After Tab, the old and the new field show together for under 0.2 s. This is Rune's element cross-fade, not a second draft.

## For properties-2 and engine-core

- `item.set` addresses top-level items only: `Design::find_one` answers `InsideItem` for a pad, a footprint field or a symbol pin, and the `item` query refuses them too. Since 2026-11-18 (lane `shell`) a selected pad, field or footprint graphic shows its inspector title: KiCad's type name (`KICAD_T`) and `GetItemDescription`, with no rows. The pad rows, the pad snapshots (idle and edit) and the editing of pad rows wait for an engine address of an item inside a footprint.
- KiCad's panels add one property per field name at run time (`PCB_FOOTPRINT_FIELD_PROPERTY`, `SCH_SYMBOL_FIELD_PROPERTY`, `SCH_SHEET_FIELD_PROPERTY`): the getter reads the field's text, and the setter sets it or adds a user field with that name. `item.set` has no such property. Slice 2 therefore shows these rows read-only, with that reason. `field.set` does not stand in for them: it also changes the other units of an annotated symbol, stores `${REF:FIELD}` by identifier and refuses file paths, and the panel setter does none of these.
- The engine's validators keep their limits in internal units; the inspector formats them in user units for the message.
- A KiCad 5 project gives a footprint the time stamp of its symbol (`video`: footprint `00000000-0000-0000-0000-0000269c6109` and its symbol in `bus_pci.kicad_sch`). `Design::find_one` then answers `AmbiguousItem`, so the `item` query and `item.set` refuse the footprint. Since 2026-11-18 the board view's `describe_selection` reads the board's own items (`tools::description`), so the footprint shows its title and rows; an edit of them is still refused. The scenes and the gate test pick a footprint whose id no symbol shares. `item.set` needs a way to name the document.

## Snapshots

All in `D:/kelvin/snaps/ui-inspector/`, on `video`, 1440×900 points. `snap.sh` and `strip.sh` in `D:/kelvin/ui-inspector/` write them; the scripts are in `D:/kelvin/ui-inspector/scripts/`.

| File | Shows |
| --- | --- |
| `video-inspect-<kind>-1x.png` | The panel idle, for track, via, footprint, zone, dimension, text, symbol, label, sheet, and mixed (two tracks of different widths) |
| `video-inspect-<kind>-edit-1x.png` | The same in edit: track and mixed "Width" field, via "Net" list, footprint "Keywords" (read-only, the reason as help), zone "Fill Mode" list, dimension "Units" list, text "Text" field, symbol "Value" field, label "Color" picker, sheet "Background Color" picker |
| `video-fields-inspect-footprint.png`, `video-fields-inspect-symbol.png`, `video-fields-inspect-sheet.png` | The "Fields" rows (lane `shell`): footprint C1 Reference, Value, Datasheet, Description, KiLib_Generator; symbol P8 adds Datasheet, Description, Footprint after its own field properties; sheet muxdata Sheetfile and Sheetname (KiCad shows both these and the class's "Sheet Name", which differ in name) |
| `video-inspect-error-1x.png` | Zone "Clearance" refused at -1: red border, "Clearance: Value must be greater than or equal to 0 mm" under the row |
| `strip-edit-width.png` | Track width: the field, "0.2 + 0.1", Enter, the canvas and history update, Ctrl+Z restores with "Undone Edit Properties" |
| `strip-refused.png` | Zone clearance -1: the message wraps in the panel and scrolls into view; Escape restores 0.4 mm and the focus ring returns to the row |
| `strip-net-list.png` | Track net: the list opens on the current net, "gnd" filters to GND, Down and Enter set it |
| `strip-tab-travel.png` | Tab moves Width → Start X → Start Y, Shift+Tab moves back, Escape restores. At the frame of a key press the old and the new field cross-fade for under 0.2 s |
| `strip-last-row.png` | Via: eight wheel steps scroll the list to its last row, which shows whole |

## Bench

`scripts/bench.json` on `jetson-agx-thor-baseboard`, 1,100 frames at 120 fps, `--scale 0.5`, commit `3606b88`. The app is the same on the merged head `c47829e`: dev-next changes no file in `crates/app`. Other streams loaded the machine during both runs.

| GPU | Frame CPU p50 / p95 | Layout nodes | Scene GPU p50 / p95 |
| --- | --- | --- | --- |
| RTX 4070 Ti (`WGPU_ADAPTER_NAME`) | 23.8 / 60.1 ms | 547 | 12.9 / 20.6 ms |
| UHD 770 (the default, lowest power) | 47.2 / 200.3 ms | 547 | 50.8 / 83.7 ms |

app-wire's run before its virtual checks list had 18,392 layout nodes and frame CPU p50 24.7 ms on the RTX 4070 Ti. The scene GPU time is render work of the `canvas` and `pcb-scene` streams.

## Right column never cuts a card (2026-11-20)

- `right` in `shell/mod.rs` splits the column height before it builds the two cards. The inspector takes at most its natural height. When the room left under it is below `checks::FULL_H` (220 points), the Checks card takes its compact form (`checks::compact`: the header row with ERC/DRC and the filter row with the three counts and the run button, nothing below) and the inspector list shrinks to the rows that fit (`inspector::rows_within`).
- The inspector list scrolls inside its card and fades its bottom and top edge over 24 points while content hides under it (`scroll_edge_fade`). Rows wrap to two lines when a property name is long, so a whole-row count cannot guarantee a whole row at the edge; the fade does.
- Tests: `the_right_column_never_cuts_a_card_at_1440_by_900` and `..._at_960_by_640` (footprint and track selected, from the pic_programmer project). Both fail on the former layout (Checks ends at 672 under a status bar at 612 at 960x640; the card keeps its full form at 1440x900).
- Judged: `D:/kelvin/snaps/inspfit3/a-inspect-footprint.png`, `a-inspect-track.png`, `a-inspect-pad.png`, `b-inspect-track.png` (960x640). Tool strip at narrow width: when the centred board tool strip (402 points) would reach the right column (`board_strip::crowds_right_column`), the column starts under the strip (`board_strip::BOTTOM`). The 960x640 test asserts that the strip and the column do not overlap; it fails without the rule (strip `[279, 58, 402, 36]` over column `[652, 56, 296, 432]`). Judged `D:/kelvin/snaps/inspfit4/b-inspect-footprint.png`, `b-inspect-track.png`.


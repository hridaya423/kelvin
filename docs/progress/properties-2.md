# properties-2

Stream `properties-2`, branch `t3/port-properties-2`. Brief: `docs/briefs/properties-2.md`.

## State

Incomplete getters and setters (`cargo xtask properties-check`, 375 registrations, 0 missing, 0 extra): 216 at the start, 163 after the padstack group, 84 after tables, text box, tuning pattern and dimensions, 26 after the schematic symbol, pin, library symbol, image, label, bus entry, line, shape and field groups.

Full sweep, release build, files up to 8,000,000 bytes (`properties-sweep`; the sweep reloads the document once per touched property, so the four boards over 8 MB are skipped: `jetson-agx-thor-baseboard` and three more):

- Schematics: 422 files (2 do not load: `qa/data/pcbnew/issue24543` and `issue24544` are format 20260508, newer than KiCad 10.0.8), 287,197 items, 3,694,887 reads, 2,831,665 sets, 0 get or set errors, 0 read-back differences, 0 byte differences, 0 not-ported reads, 655 known KiCad non-identity sets, 1,239 validator rejections of the value read (the `SchShape` corner radius of a rectangle with a negative width, as KiCad's validator does).
- Symbol libraries: 44 files, 27,616 items, 370,280 reads, 314,838 sets, 0 errors, 0 differences, 81 known sets, 481 validator rejections (same cause).
- Boards (run in 7 chunks of 50 with `KELVIN_SWEEP_SKIP` and `KELVIN_SWEEP_TAKE`): 299 files (4 do not load: `ZoneFill-4.0.7` has the KiCad 5 dimension format, `issue24201` and `issue24201_label` are format 20260410, `fakeboard` is not a board), 188,956 items, 4,551,542 reads, 2,864,268 sets, 0 get or set errors, 0 byte differences, 0 not-ported reads, 555 known KiCad non-identity sets, 2,187 validator rejections of the value read (the `PcbShape` corner radius of a rectangle with a negative width, and via diameter, hole, and layer limits). The only failures were 4 read-back differences of `PcbTextBox` Net (`SetNetCode` off copper writes net 0 over net -1), which is now a known change; the 4 files (`api_kitchen_sink`, `issue21739`, `issue24442`, `keepout_no_clearance`) were re-run on the merged head with 0 failures. The four boards over 8 MB are not swept (`jetson-agx-thor-baseboard` and three more): the sweep reloads the document once per touched property.

Gates on the head that merges `dev` (0f7cb5a plus this file): `cargo xtask properties-check` 375 registrations, 0 missing, 0 extra, 26 incomplete; `cargo test -j 4 -p kelvin-engine -p kelvin-cli -p xtask` all pass (703 engine library tests, 0 failed); `core-fuzz demos/` 26 files, 1,300 steps (188 of them `item.set`), 0 failures; `sch-roundtrip` 689 identical, 0 different; `pcb-roundtrip` 592 identical, 47 equal to the `kicad-cli` re-save, 3 rejected by both, 8 different (the 8 that `dev` lists), 1 error (`ZoneFill-4.0.7`). The roundtrips and the fuzz ran before the merge of `dev`.

## Done

- `properties-check` lists each incomplete accessor with its reason.
- Setters take the context (`SetFn = fn(&Cx, &mut ItemMut, Value)`); `Validator::Item` reads the item.
- `Cx` carries the parent name, the effective net class names, the copper layer count, the locked-group flag, the symbol view, the cached library symbol, the sheet path, and the owner of a field.
- BOARD_ITEM (Layer, Locked, Parent, Position), BOARD_CONNECTED_ITEM (Net, Net Class, teardrops).
- Padstack backdrill, pad and via backdrill, post-machining, pad size, shape, corner radius, copper layers, spoke angle; via validators.
- Tables, text box border and margins, tuning pattern, dimensions, EDA_SHAPE accessors, zone, field name, knockout, proxy items.
- Schematic: SCH_ITEM, SCH_SYMBOL, SCH_PIN (placed and library), LIB_SYMBOL, SCH_BITMAP and PCB_REFERENCE_IMAGE, labels, bus entry, line, shape, rule area, field justification (`properties/acc_sch_symbol.rs`, `acc_image.rs`, `field_justify.rs`, `symbol_view.rs`).
- Sweep covers every board, schematic sheet, and symbol library (`xtask/src/properties_sweep.rs`; `KELVIN_SWEEP_PROGRESS`, `KELVIN_SWEEP_DUMP`, `KELVIN_SWEEP_ONLY`, `KELVIN_SWEEP_MAX_BYTES`).
- `item.set {id, property, value}` and the query `item.properties {id}` (`core/item_properties.rs`, `core/commands.rs`, `core/queries.rs`, `ArgKind::Json`). The value is JSON: lengths in nanometres (a multiple of 100 in a schematic), angles in degrees, an enum by name or number, a colour as `{r, g, b, a}`, null for an optional value. Typed errors: `UnknownProperty`, `ReadOnlyProperty`, `PropertyNotAvailable`, `PropertyOutOfRange`; a wrong value type is an `Argument` error on `value`; an incomplete setter is `Refused` with the reason. Only top-level items are addressable (the existing `find` refuses an id inside an item): not pads, fields, or symbol pins. The core does not know the effective net classes, so `Net Class` reads empty there. `core-fuzz` draws `item.set` for 4 of 24 rolls.

## Sweep triage (schematic), all decided

- `EDA_SHAPE.Fill`: `SetFillModeProp(SOLID)` calls `SetFilled(true)`, so background fill reads as Solid and changes. KiCad behaviour: known change.
- `LIB_SYMBOL.Define as Power Symbol`: `SetPowerSymbolProp(true)` writes global power over local power. Known change.
- `SCH_LINE.Line Style`: a graphic line with style default reads as Solid. Known change.
- `SCH_TEXT.Text Size`, `SCH_FIELD.Text Size`: `SetSchTextSize` makes the size square. Known change.
- `SCH_SYMBOL.Reference` and `Unit`: a symbol with no instance for the sheet path gets one (`SetRef`, `SetUnitSelection`). The sweep loads a sheet alone, so this happens often. Known only when the saved text gains a `(path` line.
- `SchShape Corner Radius`: counted as rejections.

## Blocked by another stream

- `BOARD_ITEM.Position X/Y`, `BOARD_ITEM.Locked` for PCB_GROUP: group members are board items (pcb-edit).
- `FOOTPRINT.Layer`, `FOOTPRINT.Orientation`: footprint flip and rotate of children (pcb-edit).
- `SCH_SYMBOL.Position X/Y`: Move of the symbol, its fields and pins (sch-edit).

## Remaining, incomplete accessors (26 in all, 7 above; 19 below)

- `EDA_TEXT.Font`: fontconfig and system fonts (environment-dependent in KiCad itself).
- `SYMBOL` Show Pin Number, Show Pin Name, Pin numbers, Pin names (4): the setter writes the cached `m_part` library symbol of the screen, not the placed item.
- `SCH_BUS_ENTRY_BASE` Line Width and Color (2): net-class resolution through the connectivity graph.
- `SCH_LABEL_BASE.Shape`: `SetLabelShape` updates same-text labels and sheet pins of the screen.
- `SCH_TABLECELL` and `PCB_TABLECELL` Column Width and Row Height (4): the parent table.
- `FOOTPRINT.Component Class`: the board's component-class rules.
- `PCB_TUNING_PATTERN` Layer, Net, Soldermask, Soldermask Margin Override (4): the member tracks.
- `PCB_SHAPE` Number Box and Thermal Spoke Template (2): the entered pad of the footprint editor.

The user withdrew the deferral at 17:20: these 19 resume after the merge. `SCH_TABLECELL` and `PCB_TABLECELL` also need the port of `Normalize` of the parent table (KiCad calls it in the setter). An effects list in `Cx` that the walker and `item.set` apply after the setter would complete the table cells, the part pin flags, the label shape and the tuning pattern members (11 of the 19 above).

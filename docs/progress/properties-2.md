# properties-2

Stream `properties-2`, branch `t3/port-properties-2`. Brief: `docs/briefs/properties-2.md`.

## State (lane checks, round 2)

Incomplete getters and setters (`cargo xtask properties-check`, 375 registrations, 0 missing, 0 extra): 216 at the start, 26 after slice 1, 8 after slice 2, 7 now. Each of the 7 is listed under "Blocked by another stream".

Gate numbers of slice 2 were not recorded on the branch. The checks lane records them from round 2 on, in section "Gates".

## Gates

- `properties-check` at `ed34eafa` (dev-next `8ec3e9ef` merged): KiCad 375, Kelvin 375; 0 missing, 0 extra; 0 Mask/Override/Replace/Inherits differences; 7 incomplete.
- Tests at `ed34eafa`: engine library 1,233 passed, 0 failed, 2 ignored; every other test binary of `kelvin-engine`, `kelvin-cli` and `xtask` passed.
- `properties-sweep`, boards, at `ed34eafa` with `KELVIN_SWEEP_MAX_BYTES=10000000`: files 300, not loaded 3 (`issue24201` twice, `fakeboard`: not boards KiCad 10 loads), items 189,692, properties read 4,568,574, not readable 0, set 2,945,775, partial setters skipped 467,558, known KiCad non-identity sets 550, validator rejections 2,187; failures: get or set errors 0, read-back differs 0, saved bytes differ 2. The 2 were `PCB_BARCODE` Width and Height on `api_kitchen_sink`: its QR code is 42 × 44, and `SetBarcodeWidth` and `SetBarcodeHeight` make a QR code square (`KeepSquare`), so they are known KiCad non-identity sets now (`xtask/src/properties_sweep.rs`); the rerun on that board gives 0.
- The sweep skips the two boards over 10 MB (jetson 85 MB, vme-wren 70 MB). Earlier sweeps saw 25,759 board items in all, so they did not hold these boards either. A run that held the jetson board did not leave it in 3 minutes, and the first run of this round (`3382b70e`) was stopped after 50 minutes with no output.
- `properties-sweep`, schematics (`KELVIN_SWEEP_ONLY=.kicad_sch`), at `bff28d24` with `KELVIN_SWEEP_MAX_BYTES=10000000`: files 422, not loaded 2 (`issue24543` and `issue24544` under `qa/data/pcbnew`: formats 20260508 and 20260512, newer than KiCad 10.0.8), items 287,197, properties read 3,694,887, not readable 0, set 3,034,782, partial setters skipped 0, known KiCad non-identity sets 744, validator rejections 1,239 (all `SchShape.Corner Radius`); failures: get or set errors 0, read-back differs 0, saved bytes differ 0. 47 minutes.
- `properties-sweep`, symbol libraries (`KELVIN_SWEEP_ONLY=.kicad_sym`), same head: files 44, not loaded 0, items 27,616, properties read 370,280, not readable 0, set 324,661, partial setters skipped 0, known KiCad non-identity sets 81, validator rejections 481 (all `SchShape.Corner Radius`); failures 0, 0, 0.
- Parity ledger (rule 14): `docs/parity/10-properties.md` has 354 rows done and 6 partial (the `PCB_GROUP` position, the rotated PCB table cells, and the two footprint editor proxy rows).

## Round 2 (lane checks): what changed

- Barcode setters (`pcb/barcode.rs`, from `pcbnew/pcb_barcode.cpp`, commit `de09740d`): `SetBarcodeWidth` and `SetBarcodeHeight` keep a QR code, micro QR code, or Data Matrix square (`KeepSquare`); `SetMarginX` and `SetMarginY` clamp to 1 mm; `SetKind` and `SetErrorCorrection` store Q for H on a micro QR code; `SetOrientation` rotates about the barcode's own position by the difference (`Rotate`). One test each in `properties/tests.rs`. `AssembleBarcode` has no port of its own: the engine assembles the geometry when it is read (`pcb/barcode_geom.rs`).
- `FOOTPRINT.Component Class` is complete. The getter is `GetComponentClassAsString`: the name of the combined class (`COMPONENT_CLASS_MANAGER::GetCombinedComponentClass`, names sorted by `wxString::Cmp` and joined with commas). The caller gives the combined class through `Cx::component_class` (`Surroundings::with_component_class`). Without it, the getter reads the footprint's static classes (`GetEffectiveStaticComponentClass`), which is what KiCad reads when the project has no assignment rule. `item.properties` gives it: `core/item_properties.rs` runs `combined_component_classes` on the board with the project's rules, as `BOARD::SynchronizeComponentClasses` does when the board editor opens a board, and skips the work when the project has no rule. `describe` takes the project file for this. The app's inspector (`crates/app/src/shell/props.rs`, lane shell) builds its own `Cx` and reads the static classes; to show the rule classes, it calls `Surroundings::with_component_class` with the name from `pcb::component_class::combined_component_classes`.

## Slice 2: what changed

- Effects list in `Cx` (`properties/effects.rs`): a setter that changes items other than its own sends `Effect` values through `cx.emit`. The walkers apply them (`walk_drawing`, `walk_sch_item` for table cells; `walk_screen` for the part flags and the label shape; `walk_board_with` for the tuning pattern members), and `item.set` applies them as commit changes (`core/item_effects.rs`, `Commit::replace_lib_symbol`), also across screens for the label shape (`Schematic::sheet_screens`). A setter without a sink returns `SetterIncomplete`.
- Table cells: `SCH_TABLE::Normalize` and `PCB_TABLE::Normalize` are ported (`sch/items.rs`, `pcb/table.rs`). The PCB port includes the rotated-cell branch: Normalize rotates every cell by the negative text angle about the centre of cell 0, lays the cells out, rotates them back and moves them so that the centre of cell 0 stays. No corpus table holds a rotated cell, so two unit tests in `pcb/table.rs` stand in for an oracle: a normalized rotated table is unchanged by Normalize (90, 180, 270 degrees), and a column width change keeps the centre and the angle of cell 0.
- Symbol pin flags (`SYMBOL` Show Pin Number, Show Pin Name, Pin numbers, Pin names): the setter of a placed symbol writes the cached library symbol of the screen (`m_part`), as `SCH_SYMBOL::SetShowPinNumbers` does, and does nothing without one.
- Label shape: `SetLabelShape` for a hierarchical label (same-text hierarchical labels of the screen and the sheet pins of every client sheet) and for a sheet pin (same-text pins of the sheet and hierarchical labels of the sheet's screen).
- Tuning pattern Layer, Net, Soldermask, Soldermask Margin Override: set on the member tracks and vias.
- Bus entry Line Width and Color: the setters were complete. The getters read the last resolved values (6 mil, unspecified) as KiCad does when the connection graph is dirty or absent, and read the net class values when the caller gives `Cx::net_style` (`NetStyle`; `walk_screen_styled`, `Surroundings::with_net_style`). The engine itself does not run the connection graph on `item.properties` (a graph run needs the load trees and the effective net class parameters, which the core does not hold); the app has the per-item net styles in `render::sch::Connectivity` and can pass them. Decision recorded; no remaining reason on the accessor.
- `SCH_SYMBOL` Position X and Y: `Symbol::move_by` (`SCH_SYMBOL::Move`), shared with `item.move`. It became possible when sch-edit slice 1 merged into `dev-next`.
- `EDA_TEXT.Font`: complete. The choices come from `font::fontconfig::list_fonts` (fontdb system fonts, one family per family, byte order, names that start with a dot left out) behind "Default Font" (schematic) and "KiCad Font"; `item.properties` lists them. The setter follows `EDA_TEXT::SetFontProp`: "Default Font" (schematic) or "KiCad Font" (board) clears the font; any other name goes through `font::get_font`, which keeps the name when an outline font loads and stores "KiCad Font" when none does (`FONT::GetFont` falls back to the default font). Setting a font clears the render cache. This machine lists 232 families (`docs/progress/properties-2-fonts.md`).
  What stays different from fontconfig: (1) fontdb reads TrueType and OpenType files of the Windows font directories and the user directory; fontconfig also reads Type 1 and its configuration directories and applies its configuration rules, so the list can differ on another machine or on Linux. (2) KiCad picks the family name by the language tag of the program (`Pgm().GetLanguageTag()`); the engine picks the English (United States) name, else the first. (3) `FcFontMatch` substitutes by the rules of its configuration (aliases such as Helvetica to Nimbus Sans, language and coverage scoring); `find_font` matches the family by lower case without spaces, then falls back to the sans-serif list of 60-latin.conf. A name that no installed face matches loads a different face than fontconfig would pick, but the stored name stays the asked name, as in KiCad. (4) A font that fontdb cannot parse is not offered, and KiCad would offer it.
- `item.set` and `item.properties` address a child by identifier (pads, PCB fields, symbol pins, sheet pins, table cells: `Target`) and a schematic field by its name through the `field` argument (a schematic field has no identifier). `item.properties` returns the variant name of the addressed item as `kind` (`Pad`, `SchField`) and the `holder`.
- The core knows the net classes: `Design::net_settings` is read at open, `Design::net_class_names` feeds `Net Class`.
- `core-fuzz` draws `item.set` on top-level items for 4 of 24 rolls.

## Sweep triage added in slice 2

- `SCH_BUS_ENTRY_BASE.Line Width`: a width of 0 reads as the default 6 mil and `SetPenWidth` stores it. Known change (KiCad does the same).
- `SCH_LABEL_BASE.Shape`: setting the shape of one hierarchical label changes the same-text labels that have another shape (`qa/data/eeschema/netlists/video/graphic.kicad_sch` has `RD-` and `WR-` with two shapes). Known change.
- `EDA_TEXT.Font`: counted with the render cache changes.

## Blocked by another stream

- `BOARD_ITEM.Position X/Y` for `PCB_GROUP`: KiCad masks both for the group (`pcbnew/pcb_group.cpp:543`, `propMgr.Mask( TYPE_HASH( PCB_GROUP ), TYPE_HASH( BOARD_ITEM ), _HKI( "Position X" ) )`), so a group has no Position property and nothing is open. An earlier note here said that `item.set` must move the members; it must not (found 2026-11-20 while porting `PCB_GROUP::SetPosition`; the port was dropped). The accessor note names what is really incomplete: a footprint position moves its children, which `pcb_property::complete` does.
- `BOARD_ITEM.Locked` for `PCB_GROUP`: `item.set` completes it (`lock_item`, which locks the members too).
- `FOOTPRINT.Layer`, `FOOTPRINT.Orientation`: the children turn and flip with the footprint. Blocked by pcb-edit: `complete` in `core/pcb_property.rs` does it with `pcb_transform::set_footprint_orientation` and `flip_item`, and `t3/pcb-edit-commands` (`6fab8af2`) wires it into `item.set`. The registry setters stay partial, because the transforms are in the core.
- `PCB_SHAPE` Number Box and Thermal Spoke Template: the pad that the footprint editor has entered. They are never available outside the footprint editor, so no engine caller reaches the setter. Not blocked by a stream: the engine has no footprint editor.

## Done in slice 1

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

## Round 10 (2026-11-20)

- `PCB_GROUP` has no Position property: KiCad masks Position X, Position Y and Layer for it (`pcb_group.cpp:543`). The accessor stays off; the test that expected it was removed. Rule: read the property mask of the class before adding an accessor.
- `Position X` and `Position Y` rows done in `10-properties.md`. Number Box and Thermal Spoke Template wait for the pad edit mode of the footprint editor (lane board).

## Command-layer property rows (2026-11-20, order of 20:20)

- The registry accessors of `Position X/Y` (footprint, tuning pattern), `Locked` (group, tuning pattern), `FOOTPRINT.Layer` and `FOOTPRINT.Orientation` declare `incomplete`, because a registry accessor has no board context. The command layer `core/pcb_property.rs` (`item.set`, `board_item.lock`) completes them: footprint position moves pads, drawings, zones and points (`move_footprint`); orientation and layer use `set_footprint_orientation` and `flip_item`; a group or generator lock reaches its members (`lock_item`).
- Found and fixed: `PCB_GENERATOR::SetPosition` sets `m_origin` only (`pcb_generator.h:78`); `PCB_TUNING_PATTERN` has no override. `completed` refused the tuning pattern position for no reason; it accepts it now (test `a_tuning_pattern_position_sets_its_origin_only`). `PCB_GROUP` masks `Position X`, `Position Y` and `Layer` (`pcb_group.cpp:543`), so a group has no position property. The note of `MEMBER_POSITION` named the tuning pattern wrongly; it names the footprint only.
- Commands added for lane board: none. The change is one line in `core/pcb_property.rs` (`completed`) and the test in `core/pcb_generators_tests.rs`.
- Still blocked: `PCB_SHAPE` "Number Box" and "Thermal Spoke Template" (no `Pad::is_entered`).


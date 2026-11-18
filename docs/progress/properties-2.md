# properties-2

Stream `properties-2`, branch `t3/port-properties-2`. Brief: `docs/briefs/properties-2.md`.

## State (slice 2)

Incomplete getters and setters (`cargo xtask properties-check`, 375 registrations, 0 missing, 0 extra): 216 at the start, 26 after slice 1, 8 after slice 2.

Gate numbers of slice 2: not recorded on the branch (the placeholder stayed). The checks lane runs `properties-check` and the sweep in its first properties-2 round and writes them here.

## Slice 2: what changed

- Effects list in `Cx` (`properties/effects.rs`): a setter that changes items other than its own sends `Effect` values through `cx.emit`. The walkers apply them (`walk_drawing`, `walk_sch_item` for table cells; `walk_screen` for the part flags and the label shape; `walk_board_with` for the tuning pattern members), and `item.set` applies them as commit changes (`core/item_effects.rs`, `Commit::replace_lib_symbol`), also across screens for the label shape (`Schematic::sheet_screens`). A setter without a sink returns `SetterIncomplete`.
- Table cells: `SCH_TABLE::Normalize` and `PCB_TABLE::Normalize` are ported (`sch/items.rs`, `pcb/table.rs`). The PCB port covers cells with text angle 0; a PCB cell with another angle makes the setter return `SetterIncomplete` (`ROTATED_CELLS`: Normalize rotates every cell about the first). The corpus has no such table in the sweep.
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

## Blocked by another stream (7 became 5)

- `BOARD_ITEM.Position X/Y`, `BOARD_ITEM.Locked` for `PCB_GROUP`: group members are board items (pcb-edit; `t3/pcb-edit-commands` is not on `dev-next` at the time of this file).
- `FOOTPRINT.Layer`, `FOOTPRINT.Orientation`: the rotation and flip of the children (`pcb::footprint_flip` has the flip; pcb-edit has the rest and refuses these through `item.set` itself).
- `FOOTPRINT.Component Class`: the board's component class rules.
- `PCB_SHAPE` Number Box and Thermal Spoke Template: the pad entered by the footprint editor; they are never available outside the editor, so the setter has no caller in the engine.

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

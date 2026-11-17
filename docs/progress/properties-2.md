# properties-2

Stream `properties-2`, branch `t3/port-properties-2`. Brief: `docs/briefs/properties-2.md`.

## State

Incomplete getters and setters (`cargo xtask properties-check`, 375 registrations, 0 missing, 0 extra): 216 at the start, 163 after the padstack group, 84 after tables, text box, tuning pattern and dimensions, 26 after the schematic symbol, pin, library symbol, image, label, bus entry, line, shape and field groups.

Schematic sweep, files up to 15,000 bytes (`KELVIN_SWEEP_MAX_BYTES=15000`): 209 files, 6,886 items, 87,516 reads, 68,530 sets, 0 get or set errors, 0 read-back differences, 0 not-ported reads, 89 byte differences. The byte differences are being triaged (see Sweep triage). Files over 15,000 bytes were not yet swept: the debug build needs minutes per 190 KB file. The pcb sweep ran earlier with 0 errors after the known non-identities were listed.

## Sweep triage (schematic)

- `EDA_SHAPE.Fill`: `SetFillModeProp(SOLID)` calls `SetFilled(true)`, which writes outline fill in a symbol and colour fill elsewhere, so background fill reads as Solid and changes. KiCad behaviour: add to `KNOWN_CHANGES`.
- `LIB_SYMBOL.Define as Power Symbol`: `SetPowerSymbolProp(true)` always writes global power, so a local power symbol changes. KiCad behaviour: add to `KNOWN_CHANGES`.
- `SCH_LINE.Line Style`: a graphic line with style default reads as Solid. KiCad behaviour: add to `KNOWN_CHANGES`.
- `SCH_SYMBOL.Reference` and `Unit`: a symbol with no instance for the current sheet path gets a new instance. `test_multiunit_reannotate` (legacy instance table) shows unit 1 in KiCad's upgrade output but the sweep writes unit 3. Under investigation (a debug line in `set_unit_selection` is temporary).
- `SchShape Corner Radius`: 82 validator rejections of the value read (counted separately).

## Blocked by another stream

- `BOARD_ITEM.Position X/Y`, `BOARD_ITEM.Locked` for PCB_GROUP: group members are board items (pcb-edit).
- `FOOTPRINT.Layer`, `FOOTPRINT.Orientation`: footprint flip and rotate of children (pcb-edit).
- `SCH_SYMBOL.Position X/Y`, `Orientation`, `Mirror X/Y`: symbol transform and field moves (sch-edit).

## Remaining

See the list printed by `cargo xtask properties-check`.

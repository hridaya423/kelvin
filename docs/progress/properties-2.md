# properties-2

Stream `properties-2`, branch `t3/port-properties-2`. Brief: `docs/briefs/properties-2.md`.

## State

Incomplete getters and setters (`cargo xtask properties-check`): 216 at the start, 163 after the padstack group.

## Done

- `properties-check` lists each incomplete accessor with its reason.
- Setters take the context (`SetFn = fn(&Cx, &mut ItemMut, Value)`); `Validator::Item` reads the item.
- `Cx` carries the parent name, the effective net class names, the copper layer count and the locked-group flag; `walk_board_with` fills them.
- BOARD_ITEM (Layer, Locked, Parent, Position), BOARD_CONNECTED_ITEM (Net, Net Class, teardrops).
- Padstack backdrill (`pcb/padstack_backdrill.rs`), pad and via backdrill, post-machining, pad size, shape, corner radius, copper layers, spoke angle.
- Via validators (`properties/via_validators.rs`, port of `PCB_VIA::ValidateViaParameters`).
- Sweep covers every board, schematic sheet, and symbol library (`xtask/src/properties_sweep.rs`).

## Blocked by another stream

- `BOARD_ITEM.Position X/Y`, `BOARD_ITEM.Locked` for PCB_GROUP: group members are board items (pcb-edit).
- `FOOTPRINT.Layer`, `FOOTPRINT.Orientation`: footprint flip and rotate of children (pcb-edit).
- `SCH_SYMBOL.Position X/Y`, `Orientation`, `Mirror X/Y`: symbol transform and field moves (sch-edit).

## Remaining

See the list printed by `cargo xtask properties-check`.

# ui-palette

Brief: `docs/briefs/ui.md`, section `ui-palette`. Branch `t3/ui-palette-implementation`. Build directory `C:/kelvin-build/target-ui-palette` (release only). Snapshots `D:/kelvin/snaps/ui-palette/`. Scripts `D:/kelvin/ui-palette/` (`snap.sh`, `strip.sh`, `scripts/*.json`, copied from app-wire with the paths changed).

## Files

| File | Holds |
| --- | --- |
| `crates/app/src/shell/palette.rs` | search groups (Recent, Suggested, Commands, Parts, Nets, Checks), fuzzy ranking, row view, `activate`, `Session` (form, recent), snapshot scenes |
| `crates/app/src/shell/palette/form.rs` | the argument form of an engine command: fields from `args::schema`, value conversion, preview through `Engine::preview_batch`, apply |
| `crates/app/src/shell/palette/enable.rs` | why a row is disabled: KiCad's `ACTION_CONDITIONS` from `PCB_EDIT_FRAME::setupUIConditions` and `SCH_EDIT_FRAME::setupUIConditions` |
| `crates/app/src/shell/keymap.rs` | `Action`, `ROWS`, presets, `command_scope`, the key conflict test |

Shared edits in `shell/mod.rs`: one field `State::palette`, `activate_hit` moved to `palette::activate`, the palette-open arm clears the form, seven appended `SCENES` rows.

## Slice 1: every command from the palette, the argument form

Done (code; build and snapshots pending, see the gate section):

- The Commands group lists every keymap row of the view and every `COMMANDS` row whose scope fits the view (`command_scope`: the editor of its KiCad actions, else both views). An engine row matches on its title and on its command name.
- An engine row opens the argument form. Fields come from `args::schema(def.args)`, not from `ArgKind`, so the kinds that pcb-edit and sch-edit add (`Bool`, `Point`, `Points`, `Number`, `Anchor`, `Anchors`, `Angle`, `FieldEdits`) need no change here: a boolean is a switch, an `enum` is a row of choice chips (`Text` with values, `Angle`), everything else is a text field whose text converts by the schema (ids split on commas; points as `x, y`, point lists as `x, y; x, y`; an anchor as a point or `REF:PIN`; JSON for objects; a string when the text does not convert, so that the engine's own message shows at the field).
- Lengths: an integer argument whose description says nanometres, and every integer array (point, box, point list), takes the user's units (mm or mil from the status strip) with KiCad's numeric evaluator (`libeval::numeric`, the `UNIT_BINDER` grammar: `2.54`, `100mil`, `1 + 1`), and converts to nanometres.
- Prefill: an id list takes the selection the view shows; an id takes it when one item is selected; `document` takes the document the view shows.
- Every edit runs `Engine::preview_batch` on the call. The footer shows the diff (counts by added, removed, changed, and the kinds), or "Fill … to preview." while a required field is empty, or the engine's error. An argument error shows at its field, in the error colour, in place of the field description. Enter applies through `State::engine_call` (one transaction, the human author, the command title as label); Escape returns to the list.
- Recent: the last five commands run from the palette, above Suggested when the query is empty, and a ranking boost in search.
- Disabled rows: KiCad's enable conditions (undo and redo availability, `hasElements` for select all and delete, `belowRootSheetCondition` for leave sheet and up, the navigation history for back and forward), plus Kelvin's (no project, no schematic, no board, no pending proposal). The row is muted, its meta text gives the reason, and Enter does nothing.

## Decisions

- The form is built from the JSON Schema of the arguments, because the engine streams add `ArgKind` variants in parallel; a match on `ArgKind` would not compile after their merge.
- The form uses rune primitives styled with `theme/` tokens, as the rest of the shell does: the shell has no rune-kit `Kit`, and making one is a change to the shared theme.
- A length field is detected from the description ("nanometre") or from an integer array schema. The engine has no length kind; every length argument on dev-next, pcb-edit and sch-edit says nanometres in its description.

## Remains

- Snapshots and the script strip of slice 1; the bench numbers.
- Slice 2: hotkey editor, presets, context menus.
- Slice 3: the main menu as a searchable tree.

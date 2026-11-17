# ui-palette

Brief: `docs/briefs/ui.md`, section `ui-palette`. Branch `t3/ui-palette-implementation`. Build directory `C:/kelvin-build/target-ui-palette` (release only). Snapshots `D:/kelvin/snaps/ui-palette/`. Scripts `D:/kelvin/ui-palette/` (`snap.sh`, `strip.sh`, `scripts/*.json`, copied from app-wire with the paths changed). KiCad sources read for this stream are copied to `C:/kelvin-build/ref-ui-palette/`; the menu bars as parsed listings are in `D:/kelvin/ui-palette/menus/`.

## Files

| File | Holds |
| --- | --- |
| `crates/app/src/shell/palette.rs` | search groups (Recent, Suggested, Commands, Menus, Parts, Nets, Checks), fuzzy ranking, row view, the virtual menu tree, `activate`, `Session`, snapshot scenes |
| `crates/app/src/shell/palette/form.rs` | the argument form of an engine command: fields from `args::schema`, value conversion, preview through `Engine::preview_batch`, apply |
| `crates/app/src/shell/palette/enable.rs` | why a row is disabled: KiCad's `ACTION_CONDITIONS` from `PCB_EDIT_FRAME::setupUIConditions` and `SCH_EDIT_FRAME::setupUIConditions` |
| `crates/app/src/shell/palette/hotkeys.rs` | the hotkey editor view: preset chips, filter, list (virtual rows), key capture, conflict prompt, import, export, save |
| `crates/app/src/shell/palette/menu.rs` | port of `conditional_menu.cpp`: the board and schematic canvas menus with their conditions and orders, the grid submenu, the menu view |
| `crates/app/src/shell/palette/menubar.rs` | port of `menubar_pcb_editor.cpp`, `eeschema/menubar.cpp` and `AddStandardHelpMenu`: the two menu bars, and the `/` palette groups |
| `crates/app/src/shell/keymap.rs` | `Action`, `ROWS`, presets, `command_scope`, `kicad_caps`, the key conflict test |
| `crates/app/src/shell/keymap/editor.rs` | port of `widget_hotkey_list.cpp` and `panel_hotkeys_editor.cpp` over the engine's `HotkeyStore`: sections, filter, edit, conflict rule, undo, defaults, import, write |

Shared edits:

- `shell/mod.rs`: one field `State::palette`; `activate_hit` moved to `palette::activate`; the palette-open arm clears the form; one run arm `Action::Hotkeys`; one overlay child for the canvas menu; appended `SCENES` rows.
- `shell/stage.rs`: `select_at` is `pub(super)`; the canvas slot opens the context menu on a secondary press.
- `keymap.rs`: `Binding` has `id`, the KiCad action name of its row. `Action::Hotkeys` and its row are appended.

## Slice 1: every command from the palette, the argument form

Done:

- The Commands group lists every keymap row of the view and every `COMMANDS` row whose scope fits the view (`command_scope`: the editor of its KiCad actions, else both views). An engine row matches on its title and on its command name.
- An engine row opens the argument form. Fields come from `args::schema(def.args)`, not from `ArgKind`, so the kinds that pcb-edit and sch-edit add (`Bool`, `Point`, `Points`, `Number`, `Anchor`, `Anchors`, `Angle`, `FieldEdits`) need no change here: a boolean is a switch, an `enum` is a row of choice chips (`Text` with values, `Angle`), everything else is a text field whose text converts by the schema (ids split on commas; points as `x, y`, point lists as `x, y; x, y`; an anchor as a point or `REF:PIN`; JSON for objects; a string when the text does not convert, so that the engine's own message shows at the field).
- Lengths: an integer argument whose description says nanometres, and every integer array (point, box, point list), takes the user's units (mm or mil from the status strip) with KiCad's numeric evaluator (`libeval::numeric`, the `UNIT_BINDER` grammar: `2.54`, `100mil`, `1 + 1`), and converts to nanometres.
- Prefill: an id list takes the selection the view shows; an id takes it when one item is selected; `document` takes the document the view shows.
- Every edit runs `Engine::preview_batch` on the call. The footer shows the diff, or "Fill … to preview." while a required field is empty, or the engine's error. An argument error shows at its field, in the error colour, in place of the field description. Enter applies through `State::engine_call`; Escape returns to the list.
- Recent: the last five commands run from the palette, above Suggested when the query is empty, and a ranking boost in search.
- Disabled rows: KiCad's enable conditions, plus Kelvin's (no project, no schematic, no board, no pending proposal). The row is muted, its meta text gives the reason, and Enter does nothing.

## Slice 2: hotkey editor, presets, context menu

Done:

- `Action::Hotkeys` (`common.SuiteControl.listHotKeys`, Ctrl+F1) opens the editor in the palette sheet. KiCad's list: sections by tool, the filter on name and key text, the columns Command, Hotkey, Alternate, Description, a `*` on a changed row. Edit and Edit Alternate capture the next key (`MapKeypressToKeycode`; Ctrl+Tab and Ctrl+Shift+Tab are reserved); a key in use asks before it moves (`WIDGET_HOTKEY_LIST::canOverrideKey` and `changeHotkey`, KiCad's quirk of comparing against the primary key kept). Undo Changes, Clear, Restore Defaults per row; Undo All Changes, Reset to Defaults, Import, Export, Save for the whole table.
- Save writes `user.hotkeys` in KiCad's settings directory with `write_hot_key_config` and reloads the keymap. Import reads a KiCad hotkey file into the table.
- Presets: chips for Kelvin keys and KiCad keys in the editor header; the KiCad preset reads `user.hotkeys`.
- The canvas context menu: a secondary press selects under the pointer when the selection is empty, then opens KiCad's canvas menu in its order (`CONDITIONAL_MENU::addEntry` orders and `Evaluate` separators), with the Grid submenu from `GRID_MENU`.

## Slice 3: the menu bar in the palette

Done (code; build pending):

- The `/` scope lists the menu bar of the view's editor: every item of KiCad's menus in KiCad's order, one group per menu, a submenu item labelled with its path (`Export › STEP/…`). A query filters it and keeps the order. A handled item runs (a keymap row, or an engine command that opens its form); the others are disabled with a reason. Keys: the keymap's for a handled item; KiCad's default for the rest, under the KiCad preset only.
- The rows are virtual (`virtual_rows`, about 165 rows on the board).

## Decisions

- The form is built from the JSON Schema of the arguments, because the engine streams add `ArgKind` variants in parallel; a match on `ArgKind` would not compile after their merge.
- The UI uses rune primitives styled with `theme/` tokens, as the rest of the shell does: the shell has no rune-kit `Kit`, and making one is a change to the shared theme.
- A length field is detected from the description ("nanometre") or from an integer array schema. The engine has no length kind.
- The hotkey editor edits KiCad's table (every action of `ACTIONS`), because the gate compares its file with KiCad's. The Kelvin preset keeps its own keys; the editor's changes act under the KiCad preset.
- The canvas menus show only entries whose action has a handler here; the others hide, as an entry with a false condition does. The Zoom submenu and the board Transform submenu are left out until their actions have handlers.
- The menu bars assume what a stock KiCad 10.0.8 Windows build under the project manager shows: `Kiface().IsSingle()` false (no New, Open, Open Recent, Save As; Close in place of Quit), the `ADVANCED_CFG` defaults (no extra zone display modes, no netlist export, design blocks on, generators off, incremental connectivity on), scripting and the IPC API present. Check states of `CHECK` items are not shown. "Set Language" is one disabled row: KiCad's list of languages has no use with one language.
- Separators of the menu bar are not palette rows; the order of the items is KiCad's.

## Gates

Pending: test numbers, snapshot list, bench.

## Remains

- Build, tests, snapshots of every scene in both themes and a narrow window, the script strips, the bench.
- Context menus on panel rows.
- The `docs/parity/14-unassigned.md` rows for ui-palette.

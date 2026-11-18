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

### The form for the dialog streams

A dialog shows the form of one engine command like this (all in `crate::shell::palette`):

```rust
s.ui.palette_open = true;
palette::open_form(s, "item.move");               // Form::new + form::check: defaults, prefill, first preview
if let Some(form) = s.palette.form.as_mut() {
    form.fill("dx", "2.54");                       // remembered or computed values, as typed text in form.units
}
palette::form::check(s);                           // preview_batch again: Outcome and the error at each field
if let Some(key) = s.palette.form.as_ref().and_then(palette::form::Form::first_focus) {
    tx.focus_when_shown(key, false);
}
```

- Defaults: `ArgDef::default` (JSON text) becomes the placeholder of a text field, the state of a switch, the chosen chip of an enum.
- Prefill: id lists take the shown selection, one id takes a single selected item, `document` takes the shown document.
- Validation text: `form::check` runs `Engine::preview_batch`; a `CommandError::Argument` sets `Field::error` (shown under the field in the error colour); any other error is `Outcome::Failed` in the footer; missing required fields are `Outcome::Missing`.
- Apply: Enter, or `palette::form::apply(s)`, runs `State::engine_call` (one transaction) and remembers the command among Recent.
- Remembered state: the form keeps none between openings. `Form::fill` sets a text field, and `Field::input` (`Input::Text`, `Input::Toggle`, `Input::Choice`) is public for switches and chips. KiCad's `DIALOG_SHIM` state belongs to the dialog streams, which own the settings JSON for it.
- The view: `palette::form::view(s, form)` inside the palette sheet; `palette::view` picks it while `s.palette.form` is `Some`. Escape returns to the list.

## Slice 2: hotkey editor, presets, context menu

Done:

- `Action::Hotkeys` (`common.SuiteControl.listHotKeys`, Ctrl+F1) opens the editor in the palette sheet. KiCad's list: sections by tool, the filter on name and key text, the columns Command, Hotkey, Alternate, Description, a `*` on a changed row. Edit and Edit Alternate capture the next key (`MapKeypressToKeycode`; Ctrl+Tab and Ctrl+Shift+Tab are reserved); a key in use asks before it moves (`WIDGET_HOTKEY_LIST::canOverrideKey` and `changeHotkey`, KiCad's quirk of comparing against the primary key kept). Undo Changes, Clear, Restore Defaults per row; Undo All Changes, Reset to Defaults, Import, Export, Save for the whole table.
- Save writes `user.hotkeys` in KiCad's settings directory with `write_hot_key_config` and reloads the keymap. Import reads a KiCad hotkey file into the table.
- Presets: chips for Kelvin keys and KiCad keys in the editor header; the KiCad preset reads `user.hotkeys`.
- The canvas context menu: a secondary press selects under the pointer when the selection is empty, then opens KiCad's canvas menu in its order (`CONDITIONAL_MENU::addEntry` orders and `Evaluate` separators), with the Grid submenu from `GRID_MENU`.

## Slice 3: the menu bar in the palette

Done:

- The `/` scope lists the menu bar of the view's editor: every item of KiCad's menus in KiCad's order, one group per menu, a submenu item labelled with its path (`Export › STEP/…`). A query filters it and keeps the order. A handled item runs (a keymap row, or an engine command that opens its form); the others are disabled with a reason. Keys: the keymap's for a handled item; KiCad's default for the rest, under the KiCad preset only.
- The rows are virtual (`virtual_rows`, about 165 rows on the board).

## Decisions

- The form is built from the JSON Schema of the arguments, because the engine streams add `ArgKind` variants in parallel; a match on `ArgKind` would not compile after their merge.
- The UI uses rune primitives styled with `theme/` tokens, as the rest of the shell does: the shell has no rune-kit `Kit`, and making one is a change to the shared theme.
- A length field is detected from the description ("nanometre") or from an integer array schema. The engine has no length kind.
- The hotkey editor edits KiCad's table (every action of `ACTIONS`), because the gate compares its file with KiCad's. The Kelvin preset keeps its own keys; the editor's changes act under the KiCad preset.
- The canvas menus show only entries whose action has a handler here; the others hide, as an entry with a false condition does. The Zoom submenu and the board Transform submenu are left out until their actions have handlers.
- The menu bars assume what a stock KiCad 10.0.8 Windows build under the project manager shows: `Kiface().IsSingle()` false (no New, Open, Open Recent, Save As; Close in place of Quit), the `ADVANCED_CFG` defaults (no extra zone display modes, no netlist export, design blocks on, generators off, incremental connectivity on), scripting and the IPC API present. A `CHECK` item whose action has a handler shows its state as "On" or "Off" in the row's note, from the condition that KiCad's frame registers for it (panel open, high contrast, flip); `menubar::tests::every_check_item_is_on_a_menu_bar` keeps the list of check items in step with the tree (lane `shell`, 2026-11-18). "Set Language" is one disabled row: KiCad's list of languages has no use with one language.
- Separators of the menu bar are not palette rows; the order of the items is KiCad's.

## Gates

Tests on the head after `git merge dev-next`: see the report line at the end of this section.

- Reachability: `palette::tests::every_command_and_handled_action_is_reachable` (every keymap row and every `COMMANDS` row by title and by name, in one of the two views), `palette::tests::the_menu_tree_keeps_kicads_bar_and_runs_what_is_handled`, `menubar::tests::every_menu_item_is_a_kicad_action` (158 board items, 126 schematic items, every name in `ACTIONS`).
- Key conflicts: `keymap::tests::no_two_rows_of_one_view_share_a_key`, both presets, Windows and Mac, both views, with KiCad's exception for context actions of different tools.
- Hotkey file: `keymap::editor::tests::the_written_file_is_kicads`. The editor's file for a set of changes equals `write_hot_key_config`'s sorted output of every action, which is the file KiCad writes for the same changes.
- Argument kinds: `form::tests::every_argument_kind_takes_text_that_the_engine_parses` (every `ArgKind` on dev-next: Id, Ids, Text, Text with values, Integer, length Integer, Box, Json, Bool, Point, Points, Anchors, Angle, FieldEdits, through `Args::parse`).

Snapshots in `D:/kelvin/snaps/ui-palette/`, judged by eye. The shell has one theme (`Theme::cold`), so there is one theme per picture.

| File | Shows |
| --- | --- |
| `pic-palette-recent-1x.png` | empty query: Recent (3) above Suggested |
| `pic-palette-engine-1x.png` | `>item`: five engine commands with their names |
| `pic-palette-disabled-1x.png` | `>undo`: a disabled row, "Nothing to undo." |
| `pic-palette-form-1x.png` | item.move with ids prefilled from the selection, dx 2.54 mm, the preview "1 changed · footprint" |
| `pic-palette-form-error-1x.png` | dx "two": the engine's error at the field, Apply muted |
| `pic-palette-form-missing-1x.png` | item.set with nothing filled: "Fill id, property, value to preview." |
| `pic-palette-form-failed-1x.png` | item.set with an unknown property: the engine's refusal in the footer |
| `pic-hotkeys-1x.png` | the hotkey editor filtered on "zoom": sections, keys, descriptions |
| `pic-hotkeys-conflict-1x.png` | Ctrl+S on Redo Last Zoom: KiCad's conflict question |
| `pic-hotkeys-capture-1x.png` | the key capture prompt |
| `pic-hotkeys-changed-1x.png` | a changed row with `*` and its new key |
| `pic-context-menu-1x.png` | board canvas menu on C1 |
| `pic-context-grid-1x.png` | the Grid submenu with the current grid checked |
| `pic-palette-menus-1x.png` | `/`: the board menu bar from File, the reason of the selected disabled row in the footer |
| `pic-palette-menus-search-1x.png` | `/export`: the Export submenu items with their path |
| `narrow-*-1x.png` | 720×700: the form, the hotkey editor (row actions wrap), the menu tree, the context menu kept inside the window |
| `strip-form_apply.png` | travel to R1, `>move items`, Tab, 2.54, Enter: R1 moves 2.54 mm and History shows the step |
| `strip-form_error.png` | item.set with a bad id, Escape back to the list, Escape out |
| `strip-hotkeys_edit.png` | open the editor from the palette, filter, capture, Ctrl+S conflict, Escape answers No, Escape closes |
| `strip-menus.png` | `/`, arrow keys over the tree, `zoom fit`, Enter runs View › Zoom to Fit |

Bench (`scripts/bench.json` on jetson-agx-thor-baseboard, 1,100 frames at 120 fps, scale 0.5, build of `6799753`): frame CPU p50 34.5 ms, p95 117.4 ms; at-rest forced p50 35.6 ms, p95 71.7 ms; 531 layout nodes. The machine ran the builds of other streams during the run (29 rustc processes counted after the run; connectivity took 37.6 s against the 6.0 s in app-wire's progress file), so these numbers measure the load more than the palette. The palette builds no rows outside the window: the menu tree and the hotkey list are `virtual_rows`, and the palette closes during the bench's canvas work.

Design audit (`design-slop`, audit mode) on the pictures above: no slop pattern. Defects found and fixed: the disabled reason repeated on every menu row (now once, in the footer), the row actions of the hotkey editor overflowed a narrow window (now wrap), the command description stopped at one line (`truncate` overrode `max_lines`), a length note said "nanometres" beside a field in mm.

## Remains

- Context menus on panel rows. The panels whose KiCad counterparts have context menus belong to other streams: the checks list (ui-checks slice 2 owns its right-click actions), the layers panel (ui-layers slice 2), the inspector (ui-inspector). The hierarchy pane's KiCad menu (`HIERARCHY_PANE::onRightClick`: Edit Page Number, Rename, Delete Top-Level Sheet, New Top-Level Sheet, Expand All, Collapse All) has no engine command except `sheet.set_page_number`, which works on the current sheet path only, not on a clicked row. The canvas menu (`palette::menu`) takes rows and a point, so a panel can open one with its own rows.
- `docs/parity/14-unassigned.md` has no row for ui-palette.

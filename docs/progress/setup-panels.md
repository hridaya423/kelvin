# setup-panels

Stream brief: `docs/briefs/ui.md`, section `setup-panels`. Branch `t3/implement-setup-panels`. Build directory
`C:/kelvin-build/target-setup-panels` (release only). Snapshots: `D:/kelvin/snaps/setup-panels/`. Scripts:
`D:/kelvin/setup-panels/` (`snap.sh`, `strip.sh`, `scripts/`). Design audit: `D:/kelvin/setup-panels/audit.md`.

## State

Slice 1 is complete and merged with `dev-next` (merge 66443bb). Slice 2 is in progress (lane `shell` since
2026-11-18): teardrops, length-tuning patterns, solder mask and paste, formatting, component classes, Board Editor
Layers, Physical Stackup, Board Finish, Zone Hatch Offsets, Tuning Profiles, Custom Rules and the text, graphics and
dimension part of Defaults are in the app. The zone part of Defaults and Embedded Files are not. Slice 3 (Schematic
Setup pages) is in progress: Every page of KiCad's Schematic Setup except Embedded Files is in the app.

### Done

- Engine, commit model:
  - The project file is part of the commit model. `Picker::Project` holds the `.kicad_pro` values before the commit,
    so a setup command undoes and redoes like an item edit, a batch with a failing call changes nothing, and a preview
    works. `Commit::edit_project` stages the edited file; `Engine::run` puts it in place when the batch succeeds.
  - `Picker::BoardSettings` holds the board's layer table, enabled layers, copper count, `setup` section and plot
    parameters (`design::BoardSettings`). `Commit::edit_board_settings` records the first state of a commit. The diff
    names it `ItemChange { document: <board>, id: "setup", kind: "settings" }`; save writes the board.
  - Custom rules (since the merge of `dev-next` `72dbd027`): `custom_rules.set` changes `Design::drc_rules`, the
    text that the DRC rule editor of lane checks edits with `drc_rules.set` (`Commit::set_drc_rules`, `Picker::DrcRules`).
    The save writes the `.kicad_dru` file; undo and redo swap the text. The setup query reads the text in memory. KiCad
    writes the file when Board Setup closes; Kelvin writes it at the save, so that the two editors share one text.
- Engine commands (rows of `COMMANDS`; the query `setup {page}` returns each page in the form that its command takes):
  - Slice 1: `text_variables.set`, `net_classes.set`, `drc_severities.set`, `erc_severities.set`, `constraints.set`,
    `predefined_sizes.set`.
  - Slice 2: `teardrops.set`, `tuning_patterns.set`, `mask_paste.set`, `board_formatting.set`,
    `component_classes.set`, `custom_rules.set`, `board_layers.set`, `board_defaults.set`, `board_stackup.set`,
    `board_finish.set`, `zone_hatch_offsets.set`, `tuning_profiles.set`; the queries `custom_rules.check` and
    `tuning_profile.calculate`.
  - `tuning_profiles.set` (`core/setup/tuning.rs`) checks each profile as `ValidateProfile` does (name, unique name,
    one row per signal layer), orders each via override from the front, and writes
    `tuning_profiles.tuning_profiles_impedance_geometric` as `common/project/tuning_profiles.cpp` does. Its `renames`
    argument changes the profile of the net classes that use an old name, as `DIALOG_BOARD_SETUP::TransferDataFromWindow`
    does with `TakeProfileRenames`.
  - `tuning_profile.calculate` solves the width, the diff pair gap or the unit delay of a track row from
    `GetStackupOrDefault`, as `calculateTrackParametersForCell` does: an outer signal layer is a microstrip, an inner one
    a stripline, with the engine's ports of `common/transline_calculations`. Errors carry KiCad's messages.
  - `zone_hatch_offsets.set` (`core/setup/hatch.rs`) fills `m_ZoneLayerProperties` for every enabled copper layer, and
    the board writer writes `zone_defaults` when it is not empty, as `formatSetup` does. A load leaves it empty, as
    KiCad's parser stores `zone_defaults` elsewhere.
  - A removed layer holds items as `BOARD::HasItemsOnLayer` counts them: a through via does not count, another via
    only on its top or bottom layer.
  - `board_stackup.set` (`core/setup/stackup.rs`): the query returns KiCad's 32-copper-layer stackup of the panel
    (`BuildDefaultStackupList( nullptr, count )` holding the board's items) with an enabled flag per item. The command
    takes the copper count, impedance control and item entries, checks each sublayer with KiCad's messages, keeps the
    enabled items, sums the board thickness, and sets `m_HasStackup`. A new copper count changes the enabled layers
    as `PANEL_SETUP_LAYERS::transferDataFromWindow` does.
  - A change of the enabled layers (`board_layers.set` or `board_stackup.set`) gives each pad with a hole on copper
    every inner copper layer, as KiCad does.
  - `board_defaults.set` (`core/setup/defaults.rs`) writes the `defaults` section of the project file with the limits
    and messages of `PANEL_SETUP_TEXT_AND_GRAPHICS::TransferDataFromWindow` and the choice ranges of
    `PANEL_SETUP_DIMENSIONS`. Lengths are stored as `PARAM_SCALED` stores them (`iu / 1e6`).
- JSON settings paths follow nlohmann's `json_pointer` (`project/json.rs`): the key "0" on a missing node starts an
  array, and a number indexes an array.
- App module `crates/app/src/setup/`: `mod.rs` (dialog, page tree, OK as one transaction, Cancel, page errors),
  `import.rs`, `fields.rs` (`UNIT_BINDER` lengths, spin numbers, `MARGIN_OFFSET_BINDER`, unitless ratios), and one
  file per page: `text_variables.rs`, `net_classes.rs`, `severities.rs`, `constraints.rs`, `sizes.rs`, `teardrops.rs`,
  `tuning.rs`, `mask_paste.rs`, `formatting.rs`, `component_classes.rs`, `layers.rs`, `rules.rs`, `defaults.rs`,
  `stackup.rs`, `finish.rs`, `hatch.rs`, `profiles.rs` (Tuning Profiles; `tuning.rs` is Length-tuning Patterns).
- Tuning Profiles: one tab per profile with add and remove; name, type, target impedance, time domain tuning; the
  Track Propagation grid (layer choices with `<None>`, width, diff pair gap for a differential profile, unit delay,
  each value with a calculate button) and the Via Propagation part (global unit delay, the override grid). New rows
  take KiCad's layers (`OnAddTrackRow`, `OnAddViaOverride`). Delay fields use ps/cm or ps/in and ps, as
  `GetUnitsFromType` chooses.
- Physical Stackup: the copper layer choice (a new count recomputes the dielectric thicknesses for the old board
  thickness, as `onCopperLayersSelCount` does), impedance control, the row grid (icon, layer, core or prepreg, material
  with KiCad's material list, thickness, lock, colour with KiCad's colour list, epsilon R, loss tangent), Add and
  Remove Dielectric Layer with KiCad's list labels, the board thickness from the stackup, and Adjust Dielectric
  Thickness with KiCad's prompt and messages. The material menu lists KiCad's materials for the item's type and then
  the other materials that the stackup uses, as `onMaterialChange` fills `DIALOG_DIELECTRIC_MATERIAL`.
- Custom Rules: the editor fills the page in the monospace face. "Check rule syntax" lists the parser's messages, and
  the page compiles the rules when it opens on an existing file, as `TransferDataToWindow` runs `OnCompile`.
- Defaults: the layer class grid (line thickness, text width, height and thickness, italic, keep upright) and the
  dimension defaults with KiCad's choices and tooltips. A refused row truncates the text thickness of the valid rows,
  as `TransferDataFromWindow` does, and every row's message shows at once, joined as KiCad joins them.
- Shell: `Action::BoardSetup` (`pcbnew.EditorControl.boardSetup`) and `Action::SchematicSetup`
  (`eeschema.EditorControl.schematicSetup`) in `shell/keymap.rs`; scenes `board-setup*` and `schematic-setup*` in
  `shell/mod.rs`, which find a page by its title.

### Slice 3: Schematic Setup

- Formatting (`schematic_formatting.set`, `core/setup/sch_formatting.rs`; app `setup/sch_formatting.rs`): the page
  reads the `schematic` section through KiCad's parameters (`PARAM_SCALED` lengths in mils, ratios, choices, inter-sheet
  reference options, the operating-point overlay) and the command writes them back. The connection grid is checked
  with KiCad's message ("Connection grid must be at least 25 mils."). All four lengths show mils, as
  `TransferDataToWindow` sets them. OK sends the changed fields only.
- The design reads the project values again (annotation, drawing settings, field name templates, text variables, bus
  aliases) after each change of the project file, and after its undo, redo, preview and a failed batch
  (`Engine::put_back`, `read_project_settings`). KiCad applies them when the dialog closes.
- Import: `PANEL_SETUP_FORMATTING::ImportSettingsFrom` takes the lengths, the inter-sheet reference options, the label
  ratios and the dash ratios, and sets the format radio buttons the other way round; the app does the same
  (`Draft::import`, test `a_formatting_import_takes_kicads_fields_and_swaps_the_format`).
- Judged: `D:/kelvin/snaps/setup-panels/pic-schematic-setup-formatting.png`. Tests:
  `schematic_formatting_writes_the_drawing_keys_and_the_design_reads_them`, the no-change gate with the page.
- Annotation (`schematic_annotation.set`, `core/setup/sch_annotation.rs`; app `setup/sch_annotation.rs`): the unit
  notation (seven choices, each a pair of `subpart_first_id` and `subpart_id_separator`, read back as
  `loadEEschemaSettings` maps them), the sort order, the numbering method, the start number and reference reuse. The
  design takes `reuse_designators` into its reference tracker. Judged:
  `D:/kelvin/snaps/setup-panels/pic-schematic-setup-annotation.png`. Test:
  `schematic_annotation_writes_the_unit_notation_pair_and_undo_restores_the_design`.
- Field Name Templates (`field_name_templates.set`, `core/setup/field_names.rs`; app `setup/field_names.rs`): the
  project templates with Visible and URL, add ("Untitled Field"), move up, move down and delete on the selected row.
  The command drops empty names and goes through `AddTemplateFieldName` (a case variant of a mandatory name is refused,
  a repeated name replaces the earlier one). On OK a name with white space at an end asks "Remove White Space" or "Keep
  White Space", as `TransferDataFromWindow` does; closing the question keeps the white space (`wxID_CANCEL`). Judged:
  `pic-schematic-setup-fieldnames.png`, `pic-schematic-setup-fieldnames-space.png`. Tests:
  `field_name_templates_drop_mandatory_and_empty_names_and_a_repeat_replaces_the_first`,
  `ok_asks_about_a_template_name_with_white_space_at_an_end`.
- Pin Conflicts Map (`pin_map.set`, `core/setup/pin_map.rs`; app `setup/pin_map.rs`): the 11 x 11 lower triangle of
  `erc.pin_map` (No Connection has its own check), KiCad's row labels and staircase column labels, and a press that
  cycles no error, warning and error on the cell and its mirror (`changeErrorLevel`). An unconnected level shows as no
  error, as `setDRCMatrixButtonState` leaves its picture. Judged: `pic-schematic-setup-pinmap.png`. Tests:
  `pin_map_writes_both_cells_of_a_pair_and_refuses_a_map_of_the_wrong_shape`,
  `a_pin_map_press_cycles_the_cell_and_its_mirror_and_reset_gives_kicads_map`, the no-change gate with the page.
- Reset to Defaults: Schematic Setup has the footer button (`PAGED_DIALOG` with `aShowReset`); Board Setup has none.
  The button names the page and is enabled on the `RESETTABLE_PANEL` pages, Annotation and Pin Conflicts Map; the page
  takes the values that a new project's settings have.
- Bus Alias Definitions (`bus_aliases.set`, `core/setup/buses.rs`; app `setup/buses.rs`): the aliases in name order
  without case (`loadAliases`), add and delete alias, and the members of the selected alias ("Members of '%s'") with
  add and remove. The command splits each member entry at spaces, as `updateAliasMembers` does, refuses a typed name
  that an earlier alias has ("Alias name '%s' already in use."), keeps the first alias of a repeated empty name, and
  writes the sorted map. The design reads the aliases again after the change. Judged: `pic-schematic-setup-buses.png`.
  Tests: `bus_aliases_split_member_words_keep_name_order_and_refuse_a_repeated_name`,
  `bus_aliases_send_the_member_cells_and_a_repeated_name_names_the_later_row`, the no-change gate with the page.
- BOM Presets (`bom_presets.set`, `core/setup/bom_presets.rs`; app `setup/bom_presets.rs`): the Bill of Materials
  Presets and Bill of Materials Formatting Presets lists, each with Delete. The query and the command use the engine's
  port of KiCad's `BOM_PRESET` and `BOM_FMT_PRESET` JSON form; an absent list is kept. The import sheet offers "BOM
  presets" and "BOM format presets" as two options of the page (`ImportBomPresetsFrom`, `ImportBomFmtPresetsFrom`).
  Judged: `pic-schematic-setup-bom.png`, `pic-schematic-setup-import.png` (the ten options in KiCad's order). Test:
  `bom_presets_write_kicads_preset_form_and_keep_an_absent_list`, the no-change gate with the page.
- Next: Embedded Files.

### Remaining

- Slice 2:
  - Custom Rules: the syntax check does not yet expand text variables, convert cross references, or run
    `checkPlausibility`. Cancel does not ask "Discard changes to custom rules?". There is no syntax colouring, no line
    number margin and no "Syntax help" window.
  - Physical Stackup: "User defined" colour does not open the colour picker (it keeps the row's colour or KiCad's
    default user colour); Export to Clipboard (`BuildStackupReport`) is not done. Board Editor Layers
    does not follow a copper count changed on Physical Stackup until the dialog opens again
    (`SyncCopperLayers`). The layers that a change enables are not made visible (`SetVisibleLayers`).
  - Defaults: the zone part (it embeds `PANEL_ZONE_PROPERTIES`, which dialogs-pcb ports for the zone dialog; the page
    waits for that port). Embedded Files.
  - Tuning Profiles: the Net Classes page takes the profile name as text; KiCad offers the profile names in a choice
    (`UpdateDelayProfileNames`). The page does not follow a copper count changed on Physical Stackup until the dialog
    opens again.
  - Snapshots of the remaining slice-2 pages; the bench again.
- Slice 1 details: a colour picker for net class colours (the swatch shows the colour), a file browser for the import
  (Rune's file dialog needs the `native-file-dialog` feature, which the app does not enable; the path is typed).
- Slice 3: the Embedded Files page of both dialogs; page
  settings, preferences, paths, library tables. A template name that is only white space and is trimmed on OK is
  dropped by the command; KiCad adds a template with an empty name.

### Lane base (2026-11-18, lane `shell`)

The last commit of the stream branch (`1e63ede`, "WIP: uncommitted work at the stop of 2026-11-17", 11 files) was
never built. The lane finished its engine half: `custom_rules.set`, `custom_rules.check`, `board_layers.set`, the
`Picker::Rules` arm in `Commit::touched`, and three test expectations that disagreed with KiCad's writers (each
teardrop entry has `td_enabled`; a rewritten net class has no `diff_pair_via_gap`; a clean rule check reports "No
errors found."). The engine setup tests pass (14 of 14). The app pages `setup/layers.rs` and `setup/rules.rs` stay in
the tree without a `mod` line: they are slice 2 work, and they are wired in the next slice of this scope.

## Decisions

- Command names have one dot (`noun.verb`), because the registry test of engine-core requires it. The brief's
  examples `board.setup.set` and `project.net_classes.set` have two.
- KiCad's Board Setup has no undo. Kelvin records each OK as one undo step labelled "Board Setup" or "Schematic
  Setup", because the command core makes every change through commits. Custom rules undo too, by writing the file.
- The no-change gate holds by construction: each page keeps the arguments it opened with, and OK sends only the pages
  whose arguments differ. KiCad itself writes the whole project file on OK.
- A page whose fields map one to one to arguments (constraints, mask and paste, formatting) sends only the fields that
  changed. The other pages send their whole value, as KiCad's parameters write whole lists.
- `TransferDataFromWindow` of Pre-defined Sizes writes a leading zero entry ("use netclass") into each list. Older
  project files hold a non-zero first entry; KiCad changes it on OK, and Kelvin does the same.
- A severities command rewrites the whole map from the rules that KiCad 10 knows, as the `rule_severities` parameter
  does. Keys of older KiCad versions (`hole_near_hole`, `overlapping_pads`, `bus_label_syntax`, ...) leave the file, and
  new keys enter it.
- The ERC pin-to-pin rule offers "From Pin Conflicts Map" and "Ignore", as KiCad does; a changed page writes it as
  `error` unless it is ignored, as `TransferDataFromWindow` does.
- Constraints: the creepage groove row is hidden, as KiCad hides it unless `EnableCreepageSlot` is set.
- Net classes show as a list and the fields of the selected class, not as one 15-column grid. The board editor shows
  KiCad's default board columns; the schematic editor shows the schematic columns (`ShowHideColumns`).
- The text-variable name check refuses `{}[]()%~<>"='`;:.,&?/\|$` with "'NAME' contains invalid character(s)". KiCad
  stops these characters at typing; the message is Kelvin's.
- Teardrop and tuning percentages are spin fields as in KiCad: a value outside the range is clamped when the page
  opens (`wxSpinCtrlDouble::SetValue`), and text that does not read keeps the last value.
- Component classes: a project without `component_class_settings` gains the section (with `meta.version` 0) when the
  page is written, as KiCad writes every parameter on save.
- The board teardrop and tuning illustrations of KiCad (bitmaps) are not drawn.
- Only `Theme::cold()` exists in this build, so "both themes" is one theme.
- Board Editor Layers refuses to disable a layer that still holds items, and names those layers. KiCad asks, deletes
  the items, and clears the undo list; Kelvin keeps every change undoable. Copper layers change only on the Physical
  Stackup page, as in KiCad.
- Board Finish on a board without a stackup section writes the stackup that KiCad holds for the board, so that the
  finish reaches the file. KiCad keeps the finish in memory only, unless the Physical Stackup page was opened in the
  same dialog (its `TransferDataFromWindow` sets `m_HasStackup`).
- A copper count that removes a layer with items is refused, as on Board Editor Layers.
- Zone Hatch Offsets applied as read writes an empty `(zone_defaults)`, because KiCad's `TransferDataFromWindow` gives
  every copper layer an entry. The page is therefore not in the no-change test; its own test pins the behaviour. The
  app sends the page only when it changed, so an unchanged dialog writes nothing.
- The import sheet lists KiCad's options in the order of `DIALOG_IMPORT_SETTINGS_BASE`, once each.
- Pin Conflicts Map: KiCad writes each press into the ERC settings at once, and Cancel does not take it back. Kelvin
  applies the page on OK with the other pages, as one undo step, and Cancel drops it.
- Pin Conflicts Map import: KiCad's `ImportSettingsFrom` changes only the button pictures, so OK writes the old map and
  the next press cycles from the old level. Kelvin puts the imported map on the page, and OK writes it.
- Pin Conflicts Map: KiCad shows the meaning of a cell in a tooltip. The page has a legend under the map, and each cell
  names its pair and level for assistive technology.
- Bus Alias Definitions: KiCad refuses a repeated alias name and an emptied member while the cell is edited. Kelvin
  checks the alias names on OK and names the later row. An empty member entry gives no member, as a new row that was
  never typed in gives none in KiCad.
- Annotation: the radio groups have no visible group labels. The section headers Units, Order and Numbering name
  them, as KiCad's static boxes do.
- Tuning Profiles removes a grid row with a remove button on the row. KiCad removes the selected row with one button
  under the grid. A calculate error shows under the grid in the page; KiCad shows a message box.

## Gate numbers

| Gate | Result |
| --- | --- |
| Engine setup tests (slice 1, before the merge) | 9 passed, 0 failed |
| App setup tests (slice 1) | 3 passed, 0 failed |
| Full test command on the merged head | running (`D:/kelvin/setup-panels/test2.log`) |
| No-change gate | three projects (pic_programmer, video, complex_hierarchy) × board and schematic × mm and mils: OK sends no command; every page written back through its command keeps the project file except KiCad's own leading-zero normalisation |
| Scripted change per page | engine tests compare the written JSON with the values that KiCad's writers produce (`core/setup/tests.rs`) |

No `kicad-cli` command opens Board Setup, so the per-page byte comparison uses KiCad's writer code, not the oracle.

## Snapshots (`D:/kelvin/snaps/setup-panels/`, 1x)

Slice 1, before the merge: `pic-board-setup`, `-constraints`, `-sizes`, `-netclasses`, `-severities`, `-error`,
`-import`, `pic-schematic-setup`, `-netclasses`, `-textvars`, `pic-narrow-board-setup-netclasses`,
`pic-narrow-board-setup-severities`, `strip-netclass_edit` (palette, Board Setup, Net Classes, a typed clearance, OK,
the toast, the history entry). They are taken again on the merged head.

## Parity rows (docs/parity/14-unassigned.md, assigned stream setup-panels)

19 rows. Done: Board Setup..., Schematic Setup..., Setup constraints, Setup tracks and vias, Setup netclasses (without
"Import colors from schematic" in the board editor), Text variables, Setup mask and paste, Setup formatting (board),
Assign component classes, Setup rules, Setup layers, Setup text and graphics, Dielectric Material Characteristics
(a menu of the same list on the stackup row; the row's own fields take a typed name, epsilon R and loss tangent). In
progress: Setup defaults (the zone part is open). Open: Assign Netclass..., Setup formatting (schematic), Setup buses, Template fieldnames, Configure
Paths, Embedded files.

## Notes

- Memory: other streams' builds use most of the commit memory; rustc died once with "LLVM ERROR: out of memory"
  (exit 0xC0000409). Start a build when more than 12 GB is free.
- A test run compiles the engine from the files as they are when its rustc starts, and the app later. Do not edit app
  files that use new engine items while a build runs.

### Preferences (2026-11-20, 07:10, lane shell, written before the code)

The user's task:

- Who: anyone who wants KiCad's behaviour on their desk: mouse buttons, the angle snap, the schematic display, the backup.
- How often: once when they set up, then rarely; the change must stay for the next session.
- Shortest path: Preferences > Preferences... (or the palette), pick the page, change, OK. Cancel and Esc leave the files.
- Pages (this slice): Common (`kicad_common.json`), Mouse and Touchpad (`input.*` of the same file), PCB Editor > Editing Options (`pcbnew.json`), Schematic Editor > Display Options and Editing Options (`eeschema.json`). Every control is a row of a table (`preferences/pages.rs`) with the setting path that it reads and writes; the labels and the groups are KiCad's.
- States designed: a check box, a list of options (one option stands on, in the accent wash), a number with its unit and a text field; a number that does not read (the field says "Enter a number.", the footer says so, OK is off); OK writes only the files that changed and only outside a headless run or a test (`dialogs::session_only`); the session takes the schematic options at once (`ui.eeschema`).
- Done in the code: `preferences/` (state, page tables, view, scenes), `Action::OpenPreferences` (`common.SuiteControl.openPreferences`), test `preferences_edit_the_settings_of_their_page_and_ok_hands_the_schematic_options_to_the_session`.
- Open: Reset to Mouse Defaults and Reset to Trackpad Defaults; the left-click modifier tables; the sheet colours; Canvas scale and the icon scaling for fonts; Colors, Hotkeys and Origin and Axes pages; the common, PCB and mouse settings change nothing in the tools yet (the tools read their own constants), which is the larger part of the work.
- Snapshots judged: `D:/kelvin/snaps/sheets/u-preferences.png`, `u-preferences-pcb.png`, `u-preferences-invalid.png`, `v-preferences-mouse.png`, `v-preferences-display.png`. Faults found by looking: the labels of two lists ran together (space below a list now); the text fields were too short for a path (340 px).


## Manage Libraries and Configure Paths (2026-11-20)

- `library_tables/`: the Manage Symbol Libraries and Manage Footprint Libraries dialog (`common.SuiteControl.showSymbolLibTable`, `showFootprintLibTable`). Two tabs, Global Libraries and Project Specific Libraries, as `panel_sym_lib_table.cpp` and `panel_fp_lib_table.cpp`; the columns are KiCad's (Enable, Show, Nickname, Library Path, Library Format, Options, Description); Add Row, Move Up, Move Down, Remove; Reset Libraries (global tab) loads the stock table; Available path substitutions lists the variables that the paths use, plus `KIPRJMOD` and the stock folder. OK checks as `LIB_TABLE_GRID_TRICKS::VerifyTable`: a row without a path is dropped, a nickname is required and takes no `:` or `\`, a repeated nickname is refused; then it writes `sym-lib-table` or `fp-lib-table` (the global one only outside headless runs and tests). The table is read and written by the engine's `LibraryTable`.
- `configure_paths/`: Configure Paths (`common.SuiteControl.configurePaths`): the environment variables of `kicad_common.json` (`environment.vars`). The predefined names are fixed, other names are free (upper case letters, digits, underscore; `KIPRJMOD` is reserved); a variable that the system defines is marked and keeps its settings value; OK stores only what differs from the default, as `COMMON_SETTINGS` does.
- Judged: `D:/kelvin/snaps/libtables/l-symbol-libraries.png`, `-project.png`, `-error.png`, `l-footprint-libraries.png`, `l-configure-paths.png`, `l-configure-paths-error.png`. Tests: `library_tables_check_the_nicknames_move_rows_and_ok_writes_the_project_table`, `configure_paths_check_the_rows_and_ok_keeps_only_what_differs_from_the_defaults`.
- Round 22 feedback (09:15): a filter field next to the tabs searches the nickname, the path and the description (Move Up and Move Down wait while a filter is set); Add Existing is the first action (a file chooser for `.kicad_sym` and `.lib`, a folder chooser for footprint libraries; it fills the nickname from the file name, the path with the longest matching variable of the substitutions list, and the format `KiCad` or `Legacy`; a nickname that is in the table is refused with a sentence); OK with a bad row names the row: the filter clears, the row scrolls into view, the nickname cell has the error ring and takes the focus. Judged: `D:/kelvin/snaps/libtables2/L-symbol-libraries-filter.png`, `L-bad-row-ok.png`. Test: `library_tables_filter_the_rows_add_an_existing_library_and_name_the_row_in_error`.
- Migrate Libraries and the options editor: not in the dialog. Migrate Libraries converts the legacy `.lib` libraries of the table to the `.kicad_sym` format and needs an engine conversion command that writes the files (`kicad-cli sym upgrade` is the oracle); the options editor of KiCad edits the `Options` cell in a dialog, and Kelvin edits the text of the cell. Both stay open rows in the ledger.
- Open: nested table rows, the 3D search paths grid, the variables that only the library tables name, the external-variable warning.
- Preferences: search field and the note of an invalid field (round 19 feedback): see `docs/progress/lane-shell.md`.

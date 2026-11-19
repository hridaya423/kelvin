# Stream symbol-editor: library symbol commands and the symbol editor

Branch `t3/symbol-editor-engine-commands`. Build directory `C:/kelvin-build/target-symbol-editor`. Every cargo command: `CARGO_TARGET_DIR=C:/kelvin-build/target-symbol-editor TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo ... -j 4`, debug profile, `-p kelvin-engine -p kelvin-cli -p xtask` for slice 1. Oracle and scratch data: `D:/kelvin/symbol-editor`.

Orchestrator block of 2026-11-17 21:20: slice 1 (engine commands) starts now without `library` and `app-tools`; slice 2 (editor UI) waits for `app-tools` slice 1 on `dev-next`. After slice 1, do the engine side of the later slices (checker, rescue, chooser and viewer queries).

## State

Lane `schematic` (branch `t3/schematic-lane-port`, build directory `C:/kelvin-build/target-schematic`), round 1,
2026-11-18: slice 1 has the commands below and its gate; the open commands of slice 1 are under Remaining. Scratch data
of the gate: `D:/kelvin/symbol-editor/gate`. Round 2 (2026-11-19) added the stacked pin commands, Save Symbol As and the
pin table's export and import (section "Round 2").

## Gate numbers

Round 2 (2026-11-19, release, head 394711e3): `cargo xtask symbol-edit`: 9 cases, 12 files equal, 0 different, 0 cases
failed, 5 s. New cases `save_as` (with `Other.kicad_sym`) and `pin_table`; the `drawing` case has the stacked pin
steps. Tests at 394711e3: `cargo test -p kelvin-engine -p kelvin-cli -p xtask`: 1,492 passed, 0 failed, 2 ignored
(engine library 1,368).

Round 1:

`cargo xtask symbol-edit` (2026-11-19, release, head 4d19f9dd): 7 cases, 9 files equal, 0 different, 0 cases failed,
3 s. Each case runs scripted engine commands on a private copy of a corpus library and saves it; the oracle is
`kicad-cli sym upgrade --force` of Kelvin's saved file, so the file must equal what KiCad's writer makes of the same
symbols. KiCad writes CRLF on Windows; the gate compares with LF line ends. Cases: `new_symbol` (an empty library),
`properties` and `import` and `drawing` (`demos/pic_programmer/pic_programmer.kicad_sym`), `fields`, `update_fields`
and `library` (`demos/kit-dev-coldfire-xilinx_5213/kit-coldfire_schlib.kicad_sym`; `library` also checks
`exported.kicad_sym` and `saved_as.kicad_sym`). Work folders: `D:/kelvin/symbol-editor/gate/{kelvin,kicad}/<case>`.

The symbol checker (`lib_symbol.check`) has no `kicad-cli` command; its unit tests port
`TestDuplicatePinDetectionWithStackedNotation` of `qa/tests/eeschema/test_stacked_pin_conversion.cpp` and pin the message
text and order of `symbol_checker.cpp`.

## Commands of slice 1

| Command or query | KiCad source | KiCad actions |
| --- | --- | --- |
| `symbol_library.create` | `SYMBOL_EDIT_FRAME::AddLibraryFile`, `addLibrary` | `common.Control.newLibrary` |
| `symbol_library.save_as` | `SYMBOL_EDIT_FRAME::saveLibrary` with a new file, `backupFile`, `addLibTableEntry` | `eeschema.SymbolLibraryControl.saveLibraryAs` |
| `lib_symbol.create` | `CreateNewSymbol`, `DIALOG_LIB_NEW_SYMBOL` | `newSymbol`, `deriveFromExistingSymbol` |
| `lib_symbol.delete`, `rename`, `duplicate`, `add`, `flatten`; query `lib_symbol.text` | `symbol_editor_control.cpp`, `symbol_editor.cpp` | `deleteSymbol`, `cutSymbol`, `renameFootprint`, `duplicateSymbol`, `pasteSymbol`, `flattenSymbol`; `copySymbol` is the query |
| `lib_symbol.set_properties` | `DIALOG_LIB_SYMBOL_PROPERTIES::Validate`, `TransferDataFromWindow`, `LIB_SYMBOL::SetBodyStyleCount` | `eeschema.InteractiveEdit.symbolProperties` |
| `lib_field.set`, `lib_field.remove` | the fields grid of the same dialog (`OnAddField`, `OnDeleteField`, the transfer's field pass) | (dialog rows) |
| `lib_symbol.update_fields` | `DIALOG_UPDATE_SYMBOL_FIELDS::onOkButtonClicked`, `LIB_SYMBOL::SyncFieldsFromParent` | `eeschema.SymbolLibraryControl.updateSymbolFields` |
| `lib_symbol.export` | `SYMBOL_EDIT_FRAME::ExportSymbol` | `eeschema.SymbolLibraryControl.exportSymbol` |
| `lib_symbol.import` | `SYMBOL_EDIT_FRAME::ImportSymbol`, `SYMBOL_IMPORT_MANAGER` | `eeschema.SymbolLibraryControl.importSymbol` |
| query `lib_symbol.check` | `CheckLibSymbol`, `CheckDuplicatePins`, `CheckLibSymbolGraphics` (`symbol_checker.cpp`), `SCH_INSPECTION_TOOL::CheckSymbol` | `eeschema.InspectionTool.checkSymbol` (queries name no action) |
| `lib_pin.add`, `set`, `repeat`, `push`; `lib_shape.add`; `lib_text.add`; `lib_text_box.add` | `symbol_editor_drawing_tools.cpp`, `symbol_editor_pin_tool.cpp`, `DIALOG_PIN_PROPERTIES` | `placeSymbolPin`, `placeSymbolText`, `drawSymbolTextBox`, `drawSymbolLines`, `drawSymbolPolygon`, the shape tools, `pushPinLength`, `pushPinNameSize`, `pushPinNumSize` |
| `lib_item.move`, `rotate`, `mirror`, `swap`, `delete`; `lib_symbol.move_anchor` | `symbol_editor_edit_tool.cpp`, `symbol_editor_move_tool.cpp` | move, rotate, mirror, swap, delete, `placeSymbolAnchor` |
| query `lib_symbol.items` | (the editor's view of the symbol) | |

Synchronized pins mode (`toggleSyncedPinsMode`) is the `synchronized` argument of the pin commands.

## Decisions

- A symbol library is a document of the engine: `DocId::SymbolLib(index)` over `Design::libraries`, a `LibraryDoc` with the nickname, the file, the whole `SymbolLib`, and an optional library table that gets a row at the first save. It is KiCad's `LIB_BUFFER`: the library in memory, written whole on save. `Engine::save` writes it with `write_symbol_lib`, which sorts symbols as KiCad's cache writer does, so the order of `SymbolLib::symbols` in memory does not reach the file.
- Library documents are not in `Design::documents()`: every user of that list expects a screen or the board. Commands name a library by its nickname in the project's tables (`library` argument); `Design::open_library` reads it on first use. Reading is not a change.
- Undo of a library symbol keeps the whole symbol, as `SYMBOL_EDIT_FRAME::SaveCopyInUndoList` does: `Commit::set_library_symbol` records `Picker::LibSymbol` (the picker the schematic cache already used) with the symbol as it was before the commit, once per symbol name.
- KiCad's symbol editor keeps one undo list per open symbol and changes the library buffer (new, delete, rename, duplicate) outside it. Kelvin has one undo list for the project: every command, library operations included, is one undoable commit.
- Draw items of a library symbol have identifiers in memory only. A library file stores none and KiCad makes random ones; `Pin` now has a `uuid` too (`Kiid::NIL` from the reader). The edit buffer gives each item of the file an identifier from the symbol name and the item's place (`design::read_library`), so that a query on a library that is not open and the command that opens it later agree. New items get random identifiers.
- The diff of a library change lists the symbol (kind `lib_symbol`, the symbol name as the identifier) and each draw item that was added, removed, or changed (kinds `pin`, `shape`, `text`, `text_box`, the item identifier).
- A new library (`symbol_library.create`) is a document without a file until the commit; the save writes the library and adds its row to the project's `sym-lib-table`. KiCad writes both at once; here undo can take the library back before a save.

## Decisions of round 1

- `lib_symbol.set_properties` refuses the unit and body style arguments for a derived symbol; KiCad's dialog hides
  those controls and its transfer skips them. Each argument that is left out keeps its value, and the transfer then
  runs as KiCad's OK runs it: a power symbol's value becomes its name on every call.
- `lib_field.set` refuses a text for the value of a power symbol (the dialog's transfer would overwrite it with the
  name) and a rename to a name that another field has; KiCad's grid does not check names, a command boundary does.
- `lib_symbol.check` runs on the symbol with its inheritance flattened, as the editor holds it. KiCad reads `pinList[0]`
  of a power symbol without pins (undefined behaviour); the port skips the pin checks then. The circle check of
  `CheckLibSymbolGraphics` never fires, because `GetRadius` is at least 1; it is kept as KiCad has it. `kicad-cli sym`
  has no checker command and no QA test covers `CheckLibSymbol`; the source-derived test
  `sch::symbol_editor::tests::checker_messages_follow_kicad_order_and_markup` pins the messages, and
  `duplicate_pin_detection_with_stacked_notation` ports `TestDuplicatePinDetectionWithStackedNotation`.
- `symbol_library.save_as`, `lib_symbol.export` and a table row are file operations of the transaction
  (`Commit::stage_files`), written when it applies; undo leaves them, as KiCad writes them at once. An engine apply that
  writes a `sym-lib-table` reloads the library tables (`core/mod.rs`).
- `lib_symbol.import` reads `.kicad_sym` and legacy `.lib` files. Other formats of `SCH_IO_MGR` (Eagle, CADSTAR,
  EasyEDA, Altium, LTspice) answer "Unable to find a reader for ..." until their importers have library readers.

## Round 2 (lane `schematic`, 2026-11-19)

| Command or query | KiCad source | KiCad actions |
| --- | --- | --- |
| `lib_pin.convert_stacked`, `lib_pin.explode_stacked` | `SYMBOL_EDITOR_EDIT_TOOL::ConvertStackedPins`, `ExplodeStackedPin` (`core/symbol_edit/stacked.rs`) | `eeschema.InteractiveEdit.convertStackedPins`, `explodeStackedPin` |
| `lib_symbol.save_as` | `SYMBOL_EDIT_FRAME::saveSymbolCopyAs` with its dialog's checks, `GetParentChain`, `CheckSavingIntoOwnInheritance`, `CheckForParentalChainConflicts`, `SYMBOL_SAVE_AS_HANDLER` (`core/symbol_edit/save_as.rs`) | `eeschema.SymbolLibraryControl.saveSymbolAs`, `saveSymbolCopyAs` |
| query `lib_symbol.pin_table`, `lib_pin.import_table` | `PIN_INFO_FORMATTER`, `PIN_TABLE_EXPORT`, `PIN_TABLE_IMPORT` and the dialog's import and transfer (`dialog_lib_edit_pin_table.cpp`), `CSV_WRITER` and `AutoDecodeCSV` (`common/io/csv.cpp`) with rapidcsv's reader (`sch/symbol_editor/pin_table.rs`, `core/symbol_edit/pin_table.rs`) | `eeschema.InteractiveEdit.pinTable` (the export and import of the pin table) |

Tests: `core::symbol_edit::tests` (`stacked_pins_convert_to_one_pin_and_explode_back_to_hidden_copies` and
`stacked_pin_commands_refuse_what_the_tool_refuses`, from `TestRoundTripConversion` and
`TestExplodePowerInputDemotesToPassive` of `qa/tests/eeschema/test_stacked_pin_conversion.cpp`;
`save_as_copies_a_symbol_with_its_parents_and_refuses_cycles_and_unanswered_conflicts`;
`the_pin_table_exports_csv_and_imports_it_back_by_header`), `core::symbol_edit::stacked::tests` (the range collapsing
cases of `TestRangeCollapsingConversion` and `TestAlphanumericRangeCollapsing`). Gate cases: `drawing` adds a stacked
pin `[10-12]` and an exploded `[20,22,A1]` to `7805`; `save_as` writes `Other.kicad_sym` (a derived symbol with its
parent, the same again with renamed copies, a flattened copy, a copy under a new name) and a copy in `Lib`;
`pin_table` exports the pins of `74LS125` in millimetres and imports them back over the symbol, then appends a TSV pin
to `D`.

Decisions of round 2:

- The stacked pin commands take the pins by identifier: `lib_pin.convert_stacked` with one pin stands for every pin at
  its place, as a single selected pin does; the messages are KiCad's info bar errors. `ExplodeStackedPin` sorts with
  `std::sort` and an order that is not transitive when numbers and texts mix; the port sorts as the short-list insertion
  sort of GCC's and MSVC's standard libraries does (an element less than the first goes first). `ToLong` is 64 bits
  (KiCad on Linux and macOS; a Windows `long` has 32).
- `lib_symbol.save_as` is the dialog's OK: `new_library` and `new_name` are its fields (the name trimmed, spaces as
  underscores, escaped), `flatten` its check box, and `conflicts` the answer to its confirmation: "overwrite", or
  "rename" when parents conflict too. Without an answer a conflict refuses the command with KiCad's question. The
  dialog's conflict check reads a flatten flag that the check box does not set (`flattenSymbol` is copied into
  `PARAMS` before the dialog runs), so a flattened save into another library also asks about the parents' names, and
  "rename" renames the flattened copy; the port keeps that. A library has no read-only state in Kelvin, so the
  read-only refusal has no case. Each copy gets new item identifiers, as every Kelvin copy into a library does. Save As
  and Save Copy As differ only in the symbol that the editor opens after the save, which is the app's part.
- The pin table: `lib_symbol.pin_table` is the export of all pins (Export all pins, the default) in the pin order of
  the symbol's sorted drawings, the same text for a file and for the clipboard. "Export only shown pins" depends on the
  grid's filters and grouping, which are the app's. `lib_pin.import_table` is Import followed by the dialog's OK: the
  replace default or append, then every pin of the symbol replaced by the table's pins. The error messages of the import
  (KiCad shows them with OK and Cancel) refuse the command unless `ignore_errors` is set.
- KiCad looks up a type, style or orientation name ignoring case and then sets the index of a search with case, which
  is -1 for a name in another case (an invalid enum that the writer cannot write). The port takes the name found
  ignoring case.
- `AutoDecodeCSV` converts the text with the locale's code page (`ToStdString`) and each cell back from UTF-8; on
  Windows a cell with non-ASCII text then comes back empty. The port reads UTF-8, as KiCad does on Linux and macOS.

## Round 3 (2026-11-19, lane `schematic`, new agent)

- `schematic.export_symbols` (`SCH_EDITOR_CONTROL::ExportSymbolsToLibrary`, `core/symbol_edit/export.rs`): the library
  symbols of the non-power (or all, `include_power`) symbols, grouped by the library identifier of the cached symbol,
  each flattened and put into the target library, replacing a symbol of the name (`SCH_IO_LIB_CACHE::AddSymbol`; the
  derived symbols of a replaced root go to the first of them, which `removeSymbol` does, with `Flatten` for the new
  root's inherited items). With `update_links` each symbol takes the new identifier and every screen links again
  (`SCH_SCREEN::UpdateSymbolLinks`, `update_symbol_links`): its cache holds one entry per library name that its symbols
  use, loaded from the library as the editor holds it; a symbol whose library cannot be read keeps no entry. Decision:
  KiCad's `SaveSymbol` writes the library file at once; here the target library is an edit buffer that a save writes,
  as for every library edit, and undo takes the export back.
- `symbol.library_links` (query) and `symbol.set_library_links` (`DIALOG_EDIT_SYMBOLS_LIBID`, `core/symbol_edit/links.rs`):
  the grid's rows (lib id, the references of its symbols, orphan flag with candidates by `onClickOrphansButton`) and the
  OK button (`links`: a list of `{from, to}`; `update_fields` is the check box, `SCH_SYMBOL::UpdateFields( nullptr,
  false, false, false, false, true )`). Decision: a new identifier that is not valid or cannot be loaded refuses the
  whole command; KiCad shows an error and goes on with the other rows. A library is "loaded" for the candidate search
  when its row is enabled.
- `symbol_library.save_as` takes `table` `global` and `replace`: `addLibTableEntry` for the user's table and
  `replaceLibTableEntry` (the row of the library, in the table that holds it, gets the new URI and type KiCad).
- Add Symbol to Schematic is `symbol.place` (`lib_id`, `unit`, `body_style`).
- Tests: `core/symbol_edit/export_tests.rs` (6 tests) and `save_as_with_the_replace_option_points_the_library_row_at_the_new_file`.

## Round 4 (2026-11-19, lane `schematic`, new agent)

- `symbol_library.fields_table` (query) and `symbol_library.apply_fields_table` (`DIALOG_LIB_FIELDS_TABLE`,
  `LIB_FIELDS_EDITOR_GRID_DATA_MODEL`, `core/symbol_edit/fields_table.rs`): the grid's columns (`UpdateFieldList`) and
  cells, and the dialog's OK (`ApplyData`). `related_to` is the scope choice "Related Symbols Only". The steps `derive`
  (`CreateDerivedSymbolImmediate`), `remove_fields`, `rename_fields`, `add_fields` and `values` (`SetValue`) edit the
  model; then the table is applied to every symbol of the scope in order.
- KiCad behaviour that the port keeps and that looks wrong: `ApplyData` writes every cell back, changed or not. The
  attribute cells are applied in the order of the column names, so `LocalPower` goes before `Power`: a local power
  symbol with unchanged cells has `Power` "1", which calls `SetGlobalPower`, and the symbol becomes a global power
  symbol. A private user field has no column, so the removal pass deletes it. A rename moves the cell, so the symbol's
  old field is deleted and the new one is created without the old field's position, size and visibility (and not at
  all when the cell is empty and the column was not added by the user). Test:
  `the_fields_table_scopes_to_related_symbols_and_applies_power_cells_in_column_order`.
- A derived symbol created by the dialog is a copy of its parent (fields, flags, keywords) with the parent set, the
  new name as its value, and no draw items of its own.

## UI slice 1: the symbol view (2026-11-19)

The user's task, before the code (design bar section 5, step 2). Who: a hardware engineer who has a part in front of
them, either a symbol in the schematic that is wrong (a pin name, a footprint filter, a field) or a part that the
libraries lack. How often: several times a week, in bursts; each burst is one symbol, looked at for seconds and edited
for minutes. Shortest path: from the schematic, select the symbol and press the key of "Edit Library Symbol" (the
symbol is open at once, nothing to find); from anywhere else, open the view and type: the filter has the keyboard, the
best match is under the cursor, Enter opens it. Reading comes first, so the canvas shows the symbol framed, with its
name, description, pin count and units in one strip, and the units and body styles one key away. KiCad's tree of 224
libraries is not the entry: the filter is. Edits in this slice go through the palette commands (`lib_*`, which take
the open symbol as their `library` and `symbol`), and Save writes the library alone; the tools that edit on the canvas
(select, place pin, draw) are the next slice and use the same commands.
States designed: no project; libraries loading; library that fails to load (the row names the file and the cause);
symbol that the library lacks (names it, says how to add the library); symbol without draw items for a unit; filter
with no match (not an empty list); long names and descriptions; many rows (virtual); unit and body style rings;
edited and saved.


Built (head `2773a641`, `crates/app/src/symbol_editor/`: `mod.rs` state and commands, `tree.rs` the library tree,
`card.rs` the symbol card). The view is the sixth segment of the view switch ("Symbol", no hotkey in KiCad), with the
menu bar of `menubar_symbol_editor.cpp`.

- Keyboard, complete without the mouse: the filter takes the focus when the view shows; Down and Up move the cursor
  over the rows (the tree scrolls to it), Enter opens the symbol or opens or closes the library, Escape clears the
  filter, PageUp and PageDown step the units. A filter puts the best match under the cursor, so type then Enter opens
  it. Ctrl+Shift+E in the schematic is `editLibSymbolWithSymbolEditor` (KiCad's default hotkey): it opens the library
  symbol of the selected symbol with its unit and body style, and the symbol editor key leaves for the view it came
  from (`back`). The palette forms of the symbol commands start with `library` and `symbol` of the open symbol.
- The card (top right, under the search pill): the name, "Edited" when the library holds changes, the description (one
  line, the full text in the tooltip), "derived from X" and "Power symbol" where they apply, the pin count of the
  shown unit and body style, and the unit and body style steppers with KiCad's display names (`GetUnitDisplayName`,
  `GetBodyStyleDescription`). The tree row tag "derived" was removed after the audit: half the rows of an
  amplifier library carried it and the card says it once for the open symbol.
- States: no symbol open (names the keys); symbol that the library lacks and library that does not load (the stage
  names the file and the cause and the way out); a library row that fails shows "Not loaded" and a block under the
  filter with the cause, and pressing the row tries again; filter without a match (says what the filter reads and
  that Escape clears it); a unit that draws nothing; edited (card, identity dot, status bar "Edited"; Save writes the
  library alone); many rows (virtual).
- Engine and render: `Engine::save_library(doc)` writes one library if it holds changes; `symbol_editor_scene` frames
  the symbol the way the editor does.

Snapshots judged by eye (`D:/kelvin/symbol-editor/ui/snaps/`, 1440x900, 1x): `symbol-empty`, `symbol-open`,
`symbol-units`, `symbol-filter`, `symbol-no-match`, `symbol-missing`, `symbol-broken` (a private project copy with a
library table row whose file does not exist, `D:/kelvin/symbol-editor/ui/pic_broken`), `symbol-edited`.
Faults found and corrected: the open symbol showed no "derived from" (flatten drops the parent name; the card now reads
it before); the status bar said "Saved" for an edited library (`unsaved` in `hud.rs` counts the open library); the
failure block pushed the tree under the status bar (the room estimate now counts it); the library failure had only a
toast (now inline); "derived" repeated on half the rows (removed); the failure block text sat 8 px from its edge
(12 px). `design-slop` audit: no gradient, glow, pill, icon card or fake proof; the one reflex item, the red "Not
loaded" next to a red title in the failure block, stays because the row is what the user presses.
Not judged: the light theme, hover and pressed states of the steppers, a window narrower than 900 px. Unit and body
style steppers of a symbol with body styles have no snapshot (the corpus symbols without a De Morgan form).

### UI slice 1, correction after the orchestrator's judgement (2026-11-19 19:02)

The orchestrator sent the slice back for four points. The answers, before the code (design bar section 5, step 2):

1. Colours. The symbol canvas took KiCad's default theme (`SchRenderSettings::editor`), so an open symbol was cream
   with dark red and teal, while the missing-symbol state was dark. The sheet scene takes its colours from
   `theme::schematic::sheet_colors( ui.layer_colors, theme.c )` and the appearance settings (`ui.eeschema`); the symbol
   scene now takes the same two inputs and rebuilds when the layer colours cycle. There is one palette.
2. Zoom. The two "R" texts of `Device:R` are KiCad's: Reference and Value are vertical text (`(angle 90)`) at the
   positions of the library file, 1.27 mm high, and the body is 2.03 mm wide, so they are as large as the body is wide.
   The fault was the fit: the editor fitted the box to the view with a small margin. `COMMON_TOOLS::doZoomFit` frames
   the symbol editor with `margin_scale_factor = 1.48` on `GetUnitBoundingBox` (the unit with its fields); the view now
   does the same.
3. The user's task and the card. A hardware engineer finds a symbol, looks at it, edits a pin or a field, and saves.
   The card showed name, description and pin count, and nothing that leads to an edit. What the user needs to see at
   once: the unit and the body style (they change what is drawn), the fields (Reference, Value, Footprint, Datasheet,
   Description and user fields, with their text; a hidden field is marked), the keywords and footprint filters, and the
   pins of the shown unit (number, name, type). What the user needs to do from there: change the text of a field
   (most edits are this), change keywords and filters and unit counts (the Symbol Properties form), edit pins (the pin
   table form), and save. The answer is a right panel of the view, in the place where the inspector is in the other
   views, with four parts in the order of the task: the symbol (name, kind, units and body style, and the Save button
   with the library file name when the library holds changes); Fields (one row per field, the text edits in place:
   Enter commits as `lib_field.set`, Escape restores, leaving the row commits, so nothing typed is lost); Properties
   (keywords, footprint filters, with "Edit properties" that opens the `lib_symbol.set_properties` form of the open
   symbol); Pins of the shown unit as a list, with "Edit pins" that opens the `lib_symbol.pin_table` form. Edits on
   the canvas (select, move, draw) belong to the next slice and use the same commands. The card and its steppers go:
   the steppers move to the symbol part of the panel.
4. Error states keep the form of `symbol-missing`: a centred title that names the thing and a line that says why and
   what to do. The broken-library state keeps its block in the tree, and also uses this form on the stage when the
   user opens a symbol of that library.

Built in the correction round (`symbol_editor/side.rs` replaces the card):

- Colours: `symbol_editor_scene` takes a closure over `SchRenderSettings`; the view passes `sheet_colors( ui.layer_colors,
  theme.c )` and `apply_appearance( ui.eeschema )`, the inputs of the sheet scene. The canvas is the shell's ground with
  the Kelvin body, pin and field colours, in the open and the missing state alike; Cycle Layer Colours rebuilds it.
- Zoom: the box of the unit with its fields grows by 1.48 about its centre (`zoom_fit_box`, from `doZoomFit`) before
  `Canvas::fit`; Zoom to Fit uses the same box. `Device.kicad_sym` confirms the oracle for the texts: Reference `(at 2.032 0 90)`,
  Value `(at 0 0 90)`, 1.27 mm, so the two "R" are KiCad's.
- Side panel (right, where the inspector is): symbol name, library and kind (derived from, power); unit and body style
  steppers (PageUp and PageDown step the unit from the filter); a Save button with its keys, only when the library holds
  changes; Fields (every field with its text, "Empty" and "hidden" marked, an edit in place: press the row or Tab from
  the filter, Enter commits through `lib_field.set` and returns to the filter, Escape restores, Tab and Shift+Tab move
  to the next and previous field and past the last return to the filter, leaving the field commits, an engine refusal
  keeps the text and shows the reason under the row; "Add field" opens the `lib_field.set` form); Properties (keywords,
  footprint filters, "Edit properties" opens `lib_symbol.set_properties`); Pins of the shown unit (number, name, type;
  virtual rows; "Edit pins" opens `lib_symbol.pin_table`). The forms start with `library` and `symbol` of the open
  symbol. The "Edited" label of the card went: the identity dot, the status bar and the Save button say it.
- Tests: `a_field_edit_commits_through_lib_field_set_and_a_refusal_keeps_the_typed_text`,
  `the_pins_of_the_shown_unit_are_listed_in_number_order`.

Snapshots judged (`D:/kelvin/symbol-editor/ui/snaps/`, 1440x900, 1x): `symbol-empty`, `symbol-open`, `symbol-units`,
`symbol-filter`, `symbol-no-match`, `symbol-missing`, `symbol-broken`, `symbol-edited`, `symbol-field`,
`symbol-field-error`. Faults found and corrected in this round: a panic of the pin list height (`clamp` with min above
max) and of the pin list without `growth`; group labels 4 px left of the rows (own label at 12 px); the pin number
column too wide; an empty pin name read as a hole (now a dash); the refusal text began with "argument `text`:" (the
reason alone shows). `design-slop` audit: no gradient, glow, pill, icon card or fake proof; the one filled element is
Save. Not judged: the light theme, a symbol with body styles, a symbol of hundreds of pins, the focus ring of the
field input (a snapshot cannot hold focus), a window under 900 px high.

### Oracle check of the picture (2026-11-19 20:25)

`kicad-cli sym export svg` on a private copy of `Device.kicad_sym` (`D:/kelvin/symbol-editor/oracle/out-R`, `out-LM358`;
the copy of `Amplifier_Operational.kicad_sym` for `LM358`) gives the picture KiCad draws:

- `R`: the page is 5.0292 x 10.0584 mm, the unit with its fields (the KiCad box of `GetUnitBoundingBox`); the body is a
  rectangle 2.032 x 5.08 mm at x 0.5433, y 2.4892, stroke 0.254 mm; the two pins are 1.27 mm long, stroke 0.1524 mm;
  the Reference text is vertical (`rotate(-90 ...)`) at x 3.5913 with font-size 1.6933 (a 1.27 mm text at KiCad's 4/3
  SVG scale). So the two "R" are as large as the body is wide, in KiCad too. The ratio of the Reference text height
  to the body width is 1.27 : 2.032 in the oracle and in Kelvin.
- `LM358`: the three unit files (`LM358_unit1..3.svg`) hold the same ordering of fields as Kelvin's unit 1 and 2 views;
  unit 3 (power) shows its two pins only.

Kelvin's picture matches on the sizes and positions of body, pins and fields; the colours differ on purpose (one
palette for the whole app, see the correction above).

### UI slice 2: select, move and draw tools of the symbol view (2026-11-19 20:30)

The user's task: after the user opened a symbol and read it, change the drawing. Who: a hardware engineer who fixes a
symbol that does not match a datasheet (a moved pin, a body too small, a missing label, a new pin), mostly in a symbol
of a user library or a copy of a stock symbol. How often: the field edit of slice 1 is the common edit; shape edits
come a few times per symbol, and pin edits (add, move, rename) are the largest part of them. Shortest path: press an
item to select it (it brightens and the rest dims, as in the schematic; the side panel names it); drag it to move it
(the grid snaps the move, and a pin snaps to the end of another); Delete removes it; R rotates and X and Y mirror the
selection; M moves it with the pointer. To add: press a tool of the strip at the top of the view (or P for a pin, which is KiCad's only
default key in the symbol editor; the others are on the strip and in the palette), then press on the canvas, and the
item appears at the grid point; Escape drops an item under way, and a second Escape leaves the tool. Every edit is one engine command
(`lib_item.move`, `lib_item.rotate`, `lib_item.mirror`, `lib_item.delete`, `lib_pin.add`, `lib_shape.add`,
`lib_text.add`), so Undo and the Save button already work; the pin list of the side panel follows the selection and
the selection follows the pin list.

States to design: nothing selected (side panel as in slice 1, hint line in the status bar), item hovered (highlight),
item selected (the highlight, and the side panel names the item: "Pin 3 · IN+", "Rectangle", "Text"), several selected
(count), moving (the items follow the pointer; the status bar shows the offset), a draw tool active (cursor and a
status hint that names the next press), a refusal of the engine (the reason in the status bar, the drawing unchanged),
the library symbol read-only (a derived symbol: the strip dims its tools and names why, and the engine refuses edits of draw items),
a symbol with 500 pins (hit test and highlight stay fast).

### UI slice 2, built (2026-11-19 21:45)

- Render (lane `views` owns `crates/render/src/sch/`; the smallest edit): `Prim.part` (`NO_PART` for none), `tag_part`
  in `gal.rs`; `SchRenderSettings.tag_parts` (off by default; the symbol editor's scene sets it); `draw_symbol` tags the
  primitives of each draw item (its index in the library symbol) and each field (item count plus its index);
  `SheetScene.parts: Vec<PartHandles { item, part, handles }>`; `SymbolScene` adds `parts` and `backgrounds`.
  `SheetContext::library_field_text`: the fields of a library symbol show their plain text (KiCad
  `SCH_FIELD::getUnescapedText` adds the unit letter only for a `SCH_SYMBOL_T` parent), so LM358 unit A reads `U`.
  Test `a_library_symbols_reference_shows_without_the_unit_letter_that_a_placed_symbol_gets`.
- App: `symbol_editor/parts.rs` (one `Part` per draw item and field: id, label, handles, snap anchors; a field has no
  uuid, so `field_id` hashes its name), `symbol_editor/edit.rs` (one engine command per edit; a refusal is a toast),
  `symbol_editor/strip.rs` (the tool strip, as the drawing sheet editor has: Select, Draw Pins, Rectangles, Circles, Arcs,
  Lines, Text; the strip dims on a derived symbol and says why), `shell/tools/symbol.rs` (the `Editor` of the view:
  the closest part wins, the smallest at a tie; box and lasso; anchors; move set), `shell/tools/symbol_draw.rs` (the
  drawing tool: pin, rectangle, circle, arc, lines, text; the preview draws at the width of the real item; the tool stays
  after each item; Escape drops the item, a second Escape leaves). Move, Delete, Rotate (R, Shift+R), Mirror (X, Y)
  use `lib_item.*`; draw uses `lib_pin.add` (next free number, facing the body, the shown unit and body style),
  `lib_shape.add`; Text opens the `lib_text.add` form with the point filled in. Library coordinates are the canvas's
  (the engine holds y down, as KiCad's reader leaves it), so no flip.
- Actions `PlacePin` (P, KiCad's only default key here), `SymbolRectangle`, `SymbolCircle`, `SymbolArc`, `SymbolLines`,
  `PlaceText`, `Rotate`, `RotateCw`, `MirrorH`, `MirrorV` (keys of the schematic scope: they act in the symbol view only;
  the palette says "The symbol editor draws this." elsewhere). Select All, Delete and Undo work in the view; a view
  change ends the running tool.
- Side panel: a selection card (what is selected, Move, Rotate, Delete with their keys); a pressed pin row selects the
  pin on the canvas, and the pin and field rows of the selection are tinted; the pin number column fits the longest
  number (BGA numbers were cut); the pin list takes the room that is left.
- Focus: the field being edited has an accent border (a focused input had only the darker well).

Snapshots judged (`D:/kelvin/symbol-editor/ui/snaps/`, 1440x900 unless named): `symbol-selected`, `symbol-selected-field`,
`symbol-selected-all`, `symbol-tool-pin`, `symbol-tool-rectangle`, `symbol-tool-circle`, `symbol-tool-arc`,
`symbol-tool-lines`, `symbol-de-morgan` (74LS00, body style "Alternate 2 of 2"), `symbol-derived` (7400, tools dimmed
with the reason), `symbol-many-pins` (1924-pin FPGA symbol, 113 pins in unit A), `symbol-many-pins-700` (1440x700),
`symbol-field-2x` (focus ring). Faults found and corrected: the pin ghost had a length of 0.1 mm (it was drawn in
the wrong unit); the preview lines were 2 px at 1484% zoom, while the items are 14 px (now the real width); the number
column cut BGA numbers ("AH..."); the pin list stopped at five rows on a 900 px window (the estimate of the other
sections was 100 px too large); "Delete" showed twice in the selection card (the key reads "Del"); the derived hint wrapped
into two lines; the Reference read `UA`. Not judged: the light theme (waits).

Numbers (release): the many-pins symbol opens in 0.50 s and a pick takes 0.23 ms (test
`a_symbol_of_hundreds_of_pins_picks_within_a_second_and_opens_within_a_minute (open 1.2 s alone, 13 to 18 s beside the other tests of a loaded machine)`).

## Remaining

- The pin table's grid (grouping by name, the unit, body style and selection filters, "Export only shown pins", the
  pin count and duplicate summary): the app's part of the dialog, on `lib_pin.set` and the two table commands.
- Edit with Symbol Editor (`SYMBOL_EDIT_FRAME::LoadSymbolFromSchematic` and
  `SCH_EDIT_FRAME::SaveSymbolToSchematic`): a schematic symbol edited in the editor and saved back; they wait for the
  editor view.
- Export Symbol as SVG and Export View as PNG: the plot owner's `sym export svg` and the render crate.
- Slice 2 (editor view) waits for `app-tools`; slice 3 (viewer, chooser, rescue and remap, compare with library).

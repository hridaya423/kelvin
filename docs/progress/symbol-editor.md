# Stream symbol-editor: library symbol commands and the symbol editor

Branch `t3/symbol-editor-engine-commands`. Build directory `C:/kelvin-build/target-symbol-editor`. Every cargo command: `CARGO_TARGET_DIR=C:/kelvin-build/target-symbol-editor TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo ... -j 4`, debug profile, `-p kelvin-engine -p kelvin-cli -p xtask` for slice 1. Oracle and scratch data: `D:/kelvin/symbol-editor`.

Orchestrator block of 2026-11-17 21:20: slice 1 (engine commands) starts now without `library` and `app-tools`; slice 2 (editor UI) waits for `app-tools` slice 1 on `dev-next`. After slice 1, do the engine side of the later slices (checker, rescue, chooser and viewer queries).

## State

Lane `schematic` (branch `t3/schematic-lane-port`, build directory `C:/kelvin-build/target-schematic`), round 1,
2026-11-18: slice 1 has the commands below and its gate; the open commands of slice 1 are under Remaining. Scratch data
of the gate: `D:/kelvin/symbol-editor/gate`.

## Gate numbers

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

## Remaining

- Save Symbol As and Save Copy As (`saveSymbolCopyAs` with `SYMBOL_SAVE_AS_HANDLER`, `CheckSavingIntoOwnInheritance`,
  `CheckForParentalChainConflicts`, the overwrite and rename strategies).
- Bulk Edit Symbol Fields and Bulk Edit Related Symbol Fields (`DIALOG_LIB_FIELDS_TABLE` over `fields_data_model.cpp`).
- Pin table operations (`DIALOG_LIB_EDIT_PIN_TABLE`: edits of many pins, CSV export and import, replace or append).
- Export Symbols from the schematic to a library (`SCH_EDITOR_CONTROL::ExportSymbolsToLibrary`), Bulk Edit Symbol Library
  Links (`DIALOG_EDIT_SYMBOLS_LIBID`), Edit with Symbol Editor and Edit Library Symbol (a schematic symbol edited in the
  editor and saved back), Add Symbol to Schematic.
- Export Symbol as SVG and Export View as PNG: the plot owner's `sym export svg` and the render crate.
- Save Library As with the table options "Update existing library table entry" and "Add new global library table
  entry".
- Slice 2 (editor view) waits for `app-tools`; slice 3 (viewer, chooser, rescue and remap, compare with library).

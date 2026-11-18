# Stream symbol-editor: library symbol commands and the symbol editor

Branch `t3/symbol-editor-engine-commands`. Build directory `C:/kelvin-build/target-symbol-editor`. Every cargo command: `CARGO_TARGET_DIR=C:/kelvin-build/target-symbol-editor TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo ... -j 4`, debug profile, `-p kelvin-engine -p kelvin-cli -p xtask` for slice 1. Oracle and scratch data: `D:/kelvin/symbol-editor`.

Orchestrator block of 2026-11-17 21:20: slice 1 (engine commands) starts now without `library` and `app-tools`; slice 2 (editor UI) waits for `app-tools` slice 1 on `dev-next`. After slice 1, do the engine side of the later slices (checker, rescue, chooser and viewer queries).

## State

Slice 1 in progress.

## Decisions

- A symbol library is a document of the engine: `DocId::SymbolLib(index)` over `Design::libraries`, a `LibraryDoc` with the nickname, the file, the whole `SymbolLib`, and an optional library table that gets a row at the first save. It is KiCad's `LIB_BUFFER`: the library in memory, written whole on save. `Engine::save` writes it with `write_symbol_lib`, which sorts symbols as KiCad's cache writer does, so the order of `SymbolLib::symbols` in memory does not reach the file.
- Library documents are not in `Design::documents()`: every user of that list expects a screen or the board. Commands name a library by its nickname in the project's tables (`library` argument); `Design::open_library` reads it on first use. Reading is not a change.
- Undo of a library symbol keeps the whole symbol, as `SYMBOL_EDIT_FRAME::SaveCopyInUndoList` does: `Commit::set_library_symbol` records `Picker::LibSymbol` (the picker the schematic cache already used) with the symbol as it was before the commit, once per symbol name.
- KiCad's symbol editor keeps one undo list per open symbol and changes the library buffer (new, delete, rename, duplicate) outside it. Kelvin has one undo list for the project: every command, library operations included, is one undoable commit.
- Draw items of a library symbol have identifiers in memory only. A library file stores none and KiCad makes random ones; `Pin` now has a `uuid` too (`Kiid::NIL` from the reader). The edit buffer gives each item of the file an identifier from the symbol name and the item's place (`design::read_library`), so that a query on a library that is not open and the command that opens it later agree. New items get random identifiers.
- The diff of a library change lists the symbol (kind `lib_symbol`, the symbol name as the identifier) and each draw item that was added, removed, or changed (kinds `pin`, `shape`, `text`, `text_box`, the item identifier).
- A new library (`symbol_library.create`) is a document without a file until the commit; the save writes the library and adds its row to the project's `sym-lib-table`. KiCad writes both at once; here undo can take the library back before a save.

## Remaining

Everything of the brief beyond the infrastructure above; the list follows as commands land.

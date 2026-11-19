# Scope library: library tables, loading, search, previews

Lane `schematic` (`docs/briefs/lane-schematic.md`), brief `docs/briefs/library.md`. Branch `t3/schematic-lane-port`, build directory `C:/kelvin-build/target-schematic`. Scratch data: `D:/kelvin/schematic`; snapshots: `D:/kelvin/snaps/library`.

## State

Slices 1 to 3 of the brief are done (round 1 of the lane, 2026-11-18). Open: the two parity rows of this scope need their KiCad QA tests (see "Remaining").

## For other lanes: the library API

The engine has one library path. `Design::library_manager` (a `library::LibraryManager`) holds the project's and the user's tables and the libraries read so far; `Engine::libraries()` returns it. Commands reach it as `commit.design().library_manager`.

- List the libraries: `LibraryManager::rows(kind)` (every merged row) and `chooser_rows(kind)` (not disabled, not hidden).
- List the items of a library: `symbol_library(nickname)?.infos` and `footprint_library(nickname)?.infos`, in natural name order. A library loads on first use and loads again when its file or directory changed (checked at most once a second).
- Load one item: `symbol(lib_id)` (flattened, `LIB_SYMBOL::Flatten`) and `footprint(lib_id)` (read from its file, with `fpid` set).
- The data a chooser shows: `SymbolLibrary::detail(name)`, `FootprintLibrary::detail(name)`.
- Search: `library::search::search(manager, kind, text, limit, footprint_filter)`.
- After a table file changed: `reload_tables()` (`LIBRARY_MANAGER::ReloadTables`). The symbol editor calls it after it adds a row to the project's `sym-lib-table`.
- Previews (`crates/render/src/library.rs`): `symbol_preview(lib, unit, body_style, size)` and `footprint_preview(footprint, size)`; `kelvin render --symbol LIB_ID [--unit N] [--body-style N] --snap OUT.png` and `--footprint LIB_ID`.
- Queries: `library.list`, `library.items`, `library.item`, `library.search`.

## Done

- `library/tables.rs`: `loadTables`, `loadNestedTables` and `Rows` of `library_manager.cpp`: the user's table, else the stock table; the project table; a project row replaces the global row of the same nickname in its place; nested tables expand in place; disabled and hidden rows; a table that names itself is reported and skipped; `KICAD10_SYMBOL_DIR`, `KICAD10_FOOTPRINT_DIR`, `KIPRJMOD`, and the variables of `kicad_common.json`.
- `library/manager.rs`: the lazy cache with file stamps, `load_all` on 8 threads, `reload_tables`.
- `library/symbol.rs`, `library/footprint.rs`: `FOOTPRINT_INFO`, the symbol data of a chooser, KiCad and legacy symbol libraries, `.pretty` footprint libraries.
- `library/pattern.rs`, `library/search.rs`: `eda_pattern_match.cpp` (the matchers, `EDA_COMBINED_MATCHER`, `ScoreTerms`), `LIB_TREE_NODE_ITEM::UpdateScore`, `LIB_TREE_NODE::Compare`, the footprint filters of a symbol (`FOOTPRINT_FILTER`).
- Previews framed as `SYMBOL_PREVIEW_WIDGET::fitOnDrawArea` (the box, scale divided by 1.2) and `FOOTPRINT_PREVIEW_PANEL::fitToCurrentFootprint` (the footprint box without texts unless the footprint holds only texts, scale times 0.7).
- Merge with sch-edit and pcb-edit (lane base and this slice): `Design::symbol_libraries`, `Design::footprint_libraries`, the private symbol library cache of `Design`, and `core::footprint_libraries` are gone. Symbol placement (`cached_lib_symbol`), footprint placement (`board.place_footprint`, `LoadFootprint` and `LoadFootprintWithOptionalNickname`), the symbol editor's buffers, and cvpcb read through `LibraryManager`.

## Gate numbers (2026-11-18, head `29343596`)

- `cargo xtask library-load`, release: symbol: 223 rows, 223 enabled, 223 loaded, 22,911 symbols, first load 0.50 s; footprint: 155 rows, 155 enabled, 155 loaded, 15,468 footprints, first load 0.57 s; again 0 ms; failures 0. The release run followed a debug run, so the file cache was warm. The debug run (cold): symbols 24.06 s, footprints 269.05 s, failures 0.
- `cargo xtask library-search-cases`, release: the first search, which loads every library, 1.16 s; 20 queries by 2 kinds, the slowest 76 ms (target: under 200 ms). Output: `D:/kelvin/schematic/library-search-cases.log`. Judged by reading: every top row is the item a user means where the query names one (`lm358` gives `Amplifier_Operational:LM358` as the exact match, `crystal` gives `Device:Crystal`, `tssop-20` and `pin header 2x05` give the packages, `usb c` gives the Type-C receptacles). Rows that look odd are KiCad's rules: every word must match, so `0603 resistor` finds no symbol (`Device:R` has no `0603`); a word matches inside a longer token, so `led 5mm` ranks `LED_D1.8mm..._O6.35mm` footprints high.
- Previews: `D:/kelvin/snaps/library/sym_*.png` and `fp_*.png` (6 symbols, 6 footprints), compared side by side with `kicad-cli sym export svg` and `fp export svg` of the same items (copies under `D:/kelvin/schematic/libref/lib`, rasterized by headless Edge: `D:/kelvin/schematic/libref/cmp/*.cmp.png`). Judged by eye: the symbol bodies, pins, pin names and numbers, and fields are in the same places at the same sizes; the footprint pads, courtyard, silkscreen and fab drawings match. Two faults of the symbol previews remain (see "Remaining").
- `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` after the merge of the library paths: 1,193 passed, 0 failed.

## Remaining

- Parity row "Footprint library adapter, library tree and info" (`docs/parity/13-core.md`): port `qa/tests/pcbnew/test_footprint_library_adapter.cpp`: `IsFootprintLibWritable` (false for a library that failed to load or was never seen), `RefreshChangedLibraries` (a changed library is read again, an unchanged one keeps its data), `SaveFootprint` (writes `<name>.kicad_mod` through `Footprint::for_library` and the footprint writer; an error on a read-only file propagates). The footprint editor of lane `board` needs `SaveFootprint`.
- Parity row "Symbol library manager, tree adapter and import manager": port `qa/tests/eeschema/test_symbol_library_manager.cpp` against the symbol editor's buffers (`Design::libraries`), and `symbol_import_manager.cpp`.
- `qa/tests/common/test_lib_tree_model_adapter.cpp`: `SingleLetterSearchMatchesDeviceNameOverKeywordCollision` is ported (`library/search.rs`); `CorruptPersistedColumnWidthIgnoredOnLoad` is a column-width setting of the tree widget and goes with the chooser UI.
- Symbol previews: KiCad's chooser draws the `LIB_SYMBOL` itself (`SCH_PAINTER::draw( LIB_SYMBOL* )`): no pin is dangling (no `IS_DANGLING` flag and `m_IsSymbolEditor` false), and the reference shows the field's own text (`R`, `U`), without the unit letter. Kelvin draws a placed symbol instance, so each pin end gets a dangling circle and a multi-unit reference gets the unit letter (`UA`). The fix is a `draw( LIB_SYMBOL )` entry in `crates/render/src/sch/symbols.rs` (lane `views`); the symbol editor canvas needs the same entry. Requested in the slice report.

## Decisions

- `Engine::open` reads the library tables at open (before: on the first `library.*` query). Table problems are load errors.
- `LoadFootprintWithOptionalNickname` without a nickname considers only enabled rows whose directory holds `<name>.kicad_mod`, in `StrNumSort` order without case. KiCad iterates the libraries that loaded; a library that holds the file loads, so the result is the same without loading every library.
- The previews take no margin argument: the margins are KiCad's factors.
- A library row whose table entry changed is dropped from the cache at `reload_tables`; an unchanged row keeps its loaded library.

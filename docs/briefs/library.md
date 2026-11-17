# Brief: library

Stream name: `library`. Build directory: `D:/kelvin/target-pcb-io-2` (the cache of a finished stream; drive D is short of space). Build `-p kelvin-engine -p kelvin-cli -p xtask`. Milestone 1 stream: report in slices.

## Goal

An agent or a user finds a symbol or a footprint by words and places it. That needs the library tables of the project and of the user, the libraries behind them, KiCad's search ranking, and the data that a chooser shows (description, keywords, pins, footprint filters, a preview). Today a command can place a symbol only if the caller already knows its library id.

## What exists on your branch

- `crates/engine/src/project/` (`docs/progress/project-io.md`): `LibraryTable::read` for `sym-lib-table` and `fp-lib-table`, text variables.
- `crates/engine/src/sch/` (`docs/progress/sch-io.md`): the `.kicad_sym` reader; `sch/legacy_lib/` (from erc): the legacy `.lib` reader. `crates/engine/src/pcb/`: the `.kicad_mod` reader.
- `crates/engine/src/core/` (`docs/progress/engine-core.md`): `COMMANDS`, `QUERIES`. The sch-edit and pcb-edit streams (not merged yet, branches `t3/schematic-edit-commands` and `t3/pcb-edit-commands`) place symbols and footprints; read how they load a library item (`git show <branch>:docs/progress/<stream>.md`) and build on the same function after their merge; do not copy it.
- Stock libraries: `D:/KiCad/share/kicad/symbols` (`.kicad_sym`), `D:/KiCad/share/kicad/footprints` (`.pretty` directories), and the stock tables in `D:/KiCad/share/kicad/template/`.

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- `crates/engine/src/library/` (new)
- `crates/engine/src/core/library.rs` (new): queries and commands, with rows in `QUERIES` and `COMMANDS`
- `xtask/src/library.rs` (plus the smallest edit in `xtask/src/main.rs`)
- `docs/progress/library.md`

## Work, in slices (commit and report after each)

1. Tables and loading: the global and the project table with KiCad's precedence, nested tables, disabled and hidden rows, the environment variables (`KICAD10_SYMBOL_DIR`, `KICAD10_FOOTPRINT_DIR`, `KIPRJMOD`, the user's own from `kicad_common.json`), from `common/libraries/library_table*.cpp` and `library_manager.cpp`; a lazy library cache that loads a library on first use and knows a file's change time; derived symbols resolved (`extends`). Queries: `library.list { kind }`, `library.items { library }`, `library.item { lib_id }` (description, keywords, datasheet, fields, units and pins for a symbol; pads, layers, attributes, 3D model names for a footprint). Then report.
2. Search: KiCad's ranking, ported from `common/eda_pattern_match.cpp`, `common/lib_tree_model.cpp` (`LIB_TREE_NODE::Score`), and `common/lib_tree_model_adapter.cpp`; the footprint filters of a symbol against footprint names (`FOOTPRINT_FILTER`); the query `library.search { kind, text, limit, footprint_filter_for }` returns ranked rows. Port `qa/tests/common/test_eda_pattern_match.cpp` and the lib tree tests. Then report.
3. Previews for a chooser: one function per kind that returns a render scene for a library symbol (unit, body style) and for a footprint, through the existing painters in `crates/render` (smallest edit there; the UI streams mount it). `kelvin render` gets `--symbol <lib_id>` and `--footprint <lib_id>` with `--snap`.

## Gate

- `cargo xtask library-load`: every stock symbol library and every stock footprint library loads with 0 errors; report libraries, items, and the time. A cold `library.search` over all stock libraries answers in under 200 ms after the first load; report the first load too.
- Search oracle: KiCad has no command for it. The ported unit tests pass, and `cargo xtask library-search-cases` prints the top 5 rows for 20 fixed queries ("0603 resistor", "stm32f103", "usb c", "lm358", "tssop-20", and 15 more); judge them by reading and keep the output in the progress file.
- Previews: `--snap` PNG of 6 symbols and 6 footprints under `D:/kelvin/snaps/library/`; open them and judge them by eye against `kicad-cli sym export svg` and `fp export svg` of the same items.
- `cargo test -p kelvin-engine -p kelvin-cli -p xtask -j 4` passes.

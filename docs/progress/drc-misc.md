# Stream drc-misc

Branch: `t3/implement-drc-misc-providers`. Build dir (orchestrator, 2026-11-17 19:08): `CARGO_TARGET_DIR=C:/kelvin-build/target-drc-misc`; run the gate binaries from there. Oracle output and scratch data stay on drive D (`D:/kelvin/oracle/drc-misc/`). Merge `dev-next` before a slice report. Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask` (the gate runs `kicad-cli pcb drc` through `kelvin_cli`, so `-p kelvin-cli` builds too).

Brief: `docs/briefs/drc.md`, part 3.

## Targets (oracle store, 301 reports)

| Provider | Type | Markers | Boards |
| --- | --- | --- | --- |
| schematic_parity | missing_footprint | 261 | 26 |
| | footprint_symbol_mismatch | 247 | 9 |
| | footprint_symbol_field_mismatch | 125 | 5 |
| | extra_footprint | 83 | 9 |
| | net_conflict | 49 | 11 |
| | duplicate_footprints | 1 | 1 |
| library_parity | lib_footprint_issues | 3714 | 176 |
| connection_width | connection_width | 214 | 5 |
| misc | invalid_outline | 90 | 88 |
| | unresolved_variable | 10 | 5 |
| | assertion_failure | 3 | 2 |
| | generic_error | 3 | 1 |
| | generic_warning | 2 | 1 |
| | missing_tuning_profile | 1 | 1 |
| creepage | creepage | 81 | 16 |
| matched_length | length_out_of_range | 34 | 1 |
| | skew_out_of_range | 10 | 3 |
| diff_pair_coupling | diff_pair_gap_out_of_range | 37 | 2 |
| | diff_pair_uncoupled_length_too_long | 6 | 1 |
| sliver_checker | copper_sliver | 7 | 4 |

## State

| Provider | State |
| --- | --- |
| schematic_parity | written (`drc/schematic_parity.rs`, `pcb/netlist_reader.rs`); gate pending |
| library_parity | written (`drc/library_parity.rs`); `FootprintNeedsUpdate` not ported (the oracle has no `lib_footprint_mismatch`: its private copies hold no library folders); gate pending |
| connection_width | written (`drc/connection_width.rs`); gate pending |
| misc | written (`drc/misc.rs`, `drc/misc_outline.rs`, outline error reports in `pcb/board_outline.rs`); drawing-sheet text variables not ported; gate pending |
| creepage | not started (`drc_creepage_utils.cpp` is 3,039 lines) |
| matched_length | written (`drc/matched_length.rs`); time-domain constraints and the `DRC_LENGTH_REPORT` / `FROM_TO_CACHE` names are not ported (no marker reads them); gate pending |
| diff_pair_coupling | written (`drc/diff_pair_coupling.rs`); gate pending |
| sliver_checker | written (`drc/sliver_checker.rs`); textbox, table, dimension and barcode copper is not ported; gate pending |

## Public API

- `pcb::netlist_reader::{read_netlist, Netlist, Component, ComponentNet}`: `KICAD_NETLIST_PARSER` over the tree of `NETLIST_EXPORTER_KICAD`.
- `pcb::drc::job::schematic_netlist(path)`: `generateSchematicNetlist` and `LoadNetlist`, the netlist that the DRC job gives the engine.
- `pcb::drc::schematic_parity::test_netlist(&Board, &Netlist) -> Vec<Violation>`: every board-to-schematic difference as markers (code, message, item uuids, position), before the error limits. The `sync` stream's `sync.status` reads this.
- `BoardState.netlist`: `DRC_ENGINE::SetSchematicNetlist`.

## Decisions

- The netlist reader walks the `XNode` tree instead of formatting it and lexing the text again. The exporter quotes every value, so no value becomes a keyword token; the result is the same.
- Footprint filters match with `WildCompareString` (`libeval::units::wild_compare_string`), which gives the same result as `wxString::Matches` for `*` and `?`.
- `xtask drc-compare` runs our engine on a private copy of the project directory's files, as `xtask oracle` ran kicad-cli. Library and sub-sheet folders stay behind, so every project footprint library fails to load and the oracle reports each footprint as "not enabled". The copy is reused while consecutive boards share a directory (the 144 boards of `qa/data/pcbnew` share 71 MB).
- KiCad orders some item sets by heap address (`std::set<BOARD_ITEM*>`). The board parser allocates items in file order, footprints and their pads before tracks, so the port orders those sets by file order: matched length and diff-pair coupling (the oracle's length markers name the first pad in the file as the main item).
- `connection_width` takes its contributing items from `DRC_RTREE::GetObjectsAt`, an `unordered_set` of pointers. The port sorts them by item id, and the gate compares the items of `connection_width` markers as a set (`HASH_ORDERED_ITEMS` in `xtask/src/drc.rs`).
- The invalid-outline marker on the board item uses the board's uuid, which `BoardState.board_uuid` holds for the run; KiCad positions it at the board bounding box centre, the port at `board_physical_bbox`'s centre.
- `LENGTH_DELAY_CALCULATION::GetLengthCalculationItem` is the router's port (`router::pns_kicad_iface::length_calculation_item`), now a free function that the router method and `matched_length` both call. `BoardState.length_calculation` is `BOARD::GetLengthCalculation`.

## Kept KiCad behaviour

- The value mismatch message has two `%s` and three arguments, so it prints the footprint reference and the footprint value: "Value (R1) doesn't match symbol value (10k)" names the footprint's value, not the symbol's.

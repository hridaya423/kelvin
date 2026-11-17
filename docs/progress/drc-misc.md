# Stream drc-misc

Branch: `t3/implement-drc-misc-providers`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-erc`. Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask` (the gate runs `kicad-cli pcb drc` through `kelvin_cli`, so `-p kelvin-cli` builds too).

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
| schematic_parity | written (`drc/schematic_parity.rs`, `pcb/netlist_reader.rs`); gate not run yet |
| library_parity | not started |
| connection_width | not started |
| misc | not started |
| creepage | not started |
| matched_length | not started |
| diff_pair_coupling | not started |
| sliver_checker | not started |

## Public API

- `pcb::netlist_reader::{read_netlist, Netlist, Component, ComponentNet}`: `KICAD_NETLIST_PARSER` over the tree of `NETLIST_EXPORTER_KICAD`.
- `pcb::drc::job::schematic_netlist(path)`: `generateSchematicNetlist` and `LoadNetlist`, the netlist that the DRC job gives the engine.
- `pcb::drc::schematic_parity::test_netlist(&Board, &Netlist) -> Vec<Violation>`: every board-to-schematic difference as markers (code, message, item uuids, position), before the error limits. The `sync` stream's `sync.status` reads this.
- `BoardState.netlist`: `DRC_ENGINE::SetSchematicNetlist`.

## Decisions

- The netlist reader walks the `XNode` tree instead of formatting it and lexing the text again. The exporter quotes every value, so no value becomes a keyword token; the result is the same.
- Footprint filters match with `WildCompareString` (`libeval::units::wild_compare_string`), which gives the same result as `wxString::Matches` for `*` and `?`.

## Kept KiCad behaviour

- The value mismatch message has two `%s` and three arguments, so it prints the footprint reference and the footprint value: "Value (R1) doesn't match symbol value (10k)" names the footprint's value, not the symbol's.

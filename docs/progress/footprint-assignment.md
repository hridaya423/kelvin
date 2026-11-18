# Stream footprint-assignment

Branch `t3/footprint-assignment-slice1`. Build directory `C:/kelvin-build/target-footprint-assignment` (debug, `-p kelvin-engine -p kelvin-cli -p xtask`). Scratch and oracle data: `D:/kelvin/footprint-assignment`.

Resume lines: (1) slice 1 code is written in `crates/engine/src/sch/cvpcb/` and `crates/engine/src/core/sch_cvpcb.rs`; (2) run the unit tests, then the gate in "Gate" below; (3) merge `dev-next`, write the numbers here, report.

## Slice 1: engine

Done (committed, build result below):

- `sch/cvpcb/netlist.rs`: `COMPONENT` and `NETLIST` as cvpcb reads them from the KiCad netlist that eeschema sends (`parseComponent`, `parseLibPartList` for footprint filters and pin count, `$noname` removed, sort by reference with the MSVC `std::sort` port, `FormatCvpcbNetlist`).
- `sch/cvpcb/footprints.rs`: `FOOTPRINT_INFO`, `FOOTPRINT_LIST`, `FOOTPRINT_FILTER` (symbol filters, pin count of unique copper pad numbers without NPTH, library, text pattern).
- `sch/cvpcb/pattern_match.rs`: `EDA_PATTERN_MATCH_WILDCARD_ANCHORED` and `EDA_COMBINED_MATCHER` (`CTX_LIBITEM`) with `ScoreTerms`.
- `sch/cvpcb/equ.rs`: `.equ` files (`GetQuotedText`, `buildEquivalenceList`, descending sort by value).
- `sch/cvpcb/associate.rs`: `CVPCB_ASSOCIATION`, `AssociateFootprint` (all components that share the first identifier), undo and redo, `AutomaticFootprintMatching`.
- `core/sch_cvpcb.rs`: commands `symbol.assign_footprints` (`AssignFootprints`), `symbol.auto_assign_footprints`, `symbol.import_footprint_assignments` (`.cmp`, `ImportFPAssignments`); queries `footprint.assignments`, `footprint.candidates`, `footprint.auto_associate`.

## Library access (for the `library` stream)

Footprint libraries are read behind two functions in `sch/cvpcb/footprints.rs`: `list_library` (the names of a library) and `load_details` (pad counts, keywords, description of one footprint). They read `design.footprint_libraries` (the enabled rows of the project's `fp-lib-table`) and the `.kicad_mod` files. When `library` is on `dev-next`, replace the two bodies with its adapter and keep the signatures.

## Decisions

- The component list is the output of the engine's own KiCad netlist exporter (`export_loaded`) read back with the cvpcb parser, so it equals what cvpcb receives.
- An unknown reference in `symbol.assign_footprints` is refused; KiCad ignores it.
- `AssignFootprints` hides an empty footprint field without a commit entry; here the hide is part of the transaction.
- The search stack for `.equ` files is the project folder, then the stock data folder and its `template` folder (KiCad's stack is not readable from the source).
- `regex` crate replaces wxRegEx for the text filter.

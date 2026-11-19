# Stream footprint-assignment

Lane `schematic` (branch `t3/schematic-lane-port`, build directory `C:/kelvin-build/target-schematic`) since
2026-11-18; before it, branch `t3/footprint-assignment-slice1`. Scratch and oracle data: `D:/kelvin/footprint-assignment`.

## State

Round 1 of lane `schematic`: slice 1 (engine) is done with the gate below. Slice 2 (the three-pane tool) waits for
`app-tools`.

## Gate numbers

`cargo xtask fp-assign-gate` (2026-11-19, release, head ca4adbb1, the footprint list on the library crate): 10
projects, 546 components compared, 0 projects with a difference, about 8 minutes. Per project (components,
equivalences, compared): CM5_MINIMA_3 84, 37, 74; complex_hierarchy 68, 22, 64; ecc83-pp 15, 11, 15; ecc83-pp_v2 15, 11,
15; interf_u 24, 17, 23; kit-dev-coldfire-xilinx_5213 160, 50, 158; multichannel_mixer 114, 6, 21; pic_programmer 63,
36, 61; RoyalBlue54L-Feather 71, 31, 53; Q17ng 84, 42, 62.

`kicad-cli` has no cvpcb job, so the oracle is the corpus: for each project the gate writes an equivalence file from
the values that map to one footprint, clears every footprint, runs the automatic association, and compares the result
with the footprints that the schematic held; the preview query must equal the applied result, and two undos must give
back the footprints. Each project reads every enabled stock footprint library through the library crate, as cvpcb
reads them at start; that read is most of the run time.

## Slice 1: engine

Done (committed, build result below):

- `sch/cvpcb/netlist.rs`: `COMPONENT` and `NETLIST` as cvpcb reads them from the KiCad netlist that eeschema sends (`parseComponent`, `parseLibPartList` for footprint filters and pin count, `$noname` removed, sort by reference with the MSVC `std::sort` port, `FormatCvpcbNetlist`).
- `sch/cvpcb/footprints.rs`: `FOOTPRINT_INFO`, `FOOTPRINT_LIST`, `FOOTPRINT_FILTER` (symbol filters, pin count of unique copper pad numbers without NPTH, library, text pattern).
- `sch/cvpcb/pattern_match.rs`: `EDA_PATTERN_MATCH_WILDCARD_ANCHORED` and `EDA_COMBINED_MATCHER` (`CTX_LIBITEM`) with `ScoreTerms`.
- `sch/cvpcb/equ.rs`: `.equ` files (`GetQuotedText`, `buildEquivalenceList`, descending sort by value).
- `sch/cvpcb/associate.rs`: `CVPCB_ASSOCIATION`, `AssociateFootprint` (all components that share the first identifier), undo and redo, `AutomaticFootprintMatching`.
- `core/sch_cvpcb.rs`: commands `symbol.assign_footprints` (`AssignFootprints`), `symbol.auto_assign_footprints`, `symbol.import_footprint_assignments` (`.cmp`, `ImportFPAssignments`); queries `footprint.assignments`, `footprint.candidates`, `footprint.auto_associate`.

- Round 1 of lane `schematic`: the footprint list reads the libraries through the library crate
  (`LibraryManager::footprint_library`, `library::footprint::FootprintLibrary`), as cvpcb reads them through the
  footprint library adapter; the temporary listing (`list_library`, `load_details`) is gone. A footprint file that does
  not read is an error of the list, as `FOOTPRINT_LIST::GetErrorCount` counts it, and is not listed.
- `symbol.convert_legacy_footprints` and the query `footprint.legacy`: the conversion that cvpcb offers at start for
  footprints without a library nickname (`readNetListAndFpFiles`, `guessNickname`). Test:
  `sch::cvpcb::associate::library_tests::a_footprint_filter_chooses_among_equivalent_footprints`.

## Remaining

- Slice 2: the three-pane tool, the footprint viewer with 3D preview, focus changes, next and previous unassigned
  symbol, the filter buttons, the equivalence file table dialog (`DIALOG_CONFIG_EQUFILES`: the project's
  `cvpcb.equivalence_files` list), `Save to Schematic` and `Save to Schematic and File` (the engine applies each
  assignment to the schematic at once; the save is `Engine::save`).
- `DIALOG_FP_CONFLICT_ASSIGNMENT_SELECTOR` is not reached in KiCad 10: cvpcb reads the netlist without a `.cmp` file, so
  no component has an alternative footprint. Nothing to port.

## Decisions

- The component list is the output of the engine's own KiCad netlist exporter (`export_loaded`) read back with the cvpcb parser, so it equals what cvpcb receives.
- An unknown reference in `symbol.assign_footprints` is refused; KiCad ignores it.
- `AssignFootprints` hides an empty footprint field without a commit entry; here the hide is part of the transaction.
- The search stack for `.equ` files is the project folder, then the stock data folder and its `template` folder (KiCad's stack is not readable from the source).
- `regex` crate replaces wxRegEx for the text filter.

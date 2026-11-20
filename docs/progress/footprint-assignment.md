# Stream footprint-assignment

Lane `schematic` (branch `t3/schematic-lane-port`, build directory `C:/kelvin-build/target-schematic`) since
2026-11-18; before it, branch `t3/footprint-assignment-slice1`. Scratch and oracle data: `D:/kelvin/footprint-assignment`.

## State

Round 1 of lane `schematic`: slice 1 (engine) is done with the gate below. Slice 2 (the three-pane tool) is done in the app.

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

## Slice 2: the Assign Footprints window (app)

Done (2026-11-20, lane `schematic`; code in `crates/app/src/footprint_assignment/`, test in `crates/app/src/shell/assign_tests.rs`):

- Tools > Assign Footprints opens a modal three-pane window over the engine model (`Assignments`): the symbol list with the assigned footprint of each row, the footprint list with the library list, and a footprint preview that draws the chosen candidate (`footprint_preview`).
- The footprint list reads on a worker thread over a forked library manager (`LibraryManager::fork`, `load_all` in parallel), because a read of the 155 stock libraries takes minutes on the hard disk. While the read runs, the footprint pane shows KiCad's "Load Footprint Libraries" title, the line "Loading footprints... N of M libraries" (the worker counts finished libraries), a progress bar, and a note that the symbols stay usable; the library pane says that libraries appear when loaded. Headless snapshots do not wait for the read (`footprint-assignment-loading` shows the state with fixed counts; the other scenes wait through `fp_wait`).
- Filters: by symbol footprint filters, by pin count, by the selected library; the search box filters the candidates by text. Assign (double click, Enter), delete (Delete), delete all (with a confirm row), automatic association, next and previous unassigned symbol, and the move to the next unassigned symbol after each assignment.
- Undo and redo (buttons, Ctrl+Z, Ctrl+Shift+Z). Save to Schematic and Save to Schematic and File (buttons, Ctrl+S): one `symbol.assign_footprints` call, one undo entry. Close with unsaved changes asks Save, Discard, or Keep editing.
- Test: `shell::assign_tests::the_tool_filters_assigns_undoes_and_saves_to_the_schematic` (filter by pin count, assign and advance, undo and redo, save checked through `read_components`, delete all, discard). The Libraries, Symbols and Footprints lists show whole rows only (the list height is a whole number of rows, the preview well takes the remainder). The three filter pills carry a check mark and a hover hint. Snapshots judged by eye: `footprint-assignment`, `footprint-assignment-loading`, `footprint-assignment-filtered`, `footprint-assignment-assigned` (with `KICAD10_FOOTPRINT_DIR` pointing at a four-library copy, to keep the run short).

## Footprint list reuse (2026-11-20 22:00)

KiCad 10.0.8 has no `fp-info-cache` file reader or writer: `ReadCacheFromFile` and `WriteCacheToFile` do not exist in `pcbnew/footprint_info_impl.cpp`, `common/footprint_info.cpp` or `include/footprint_info.h` (the name `fp-info-cache` appears only in `common/local_history.cpp` and `common/git/git_init_handler.cpp`, which exclude it from history). The only reuse is in memory: `FOOTPRINT_LIST_IMPL::ReadFootprintFiles` returns at once when `FOOTPRINT_LIBRARY_ADAPTER::GenerateTimestamp` (the sum, over the libraries, of `FP_CACHE::GetTimestamp` = `KIPLATFORM::IO::TimestampDir` of the `.kicad_mod` files plus a hash of the nickname) equals `m_list_timestamp`. Kelvin ports that: `footprint_list_timestamp` and `footprint_library_timestamp` in `core/sch_cvpcb.rs`; the app keeps the last list with its timestamp in `State::footprint_cache` and the worker thread reuses it when the timestamp is equal. No file on disk, so a new session reads the libraries again (the operating system file cache is the only help there). Test `a_library_timestamp_changes_with_the_footprint_files_and_not_with_other_files`; test `a_second_open_reuses_the_footprint_list_while_the_libraries_are_unchanged` (runs when `KICAD10_FOOTPRINT_DIR` is set): four libraries, 856 footprints, first open 716 ms, second open 12.8 ms. The 15,472-footprint stock read from a cold drive D was not measured again. If a disk cache is wanted, it is a Kelvin addition, not a port; the format would be ours.

## Equivalence files pane (2026-11-20 23:50)

The toolbar button Equivalence Files of the Assign Footprints window swaps the footprint pane for a list of the project's `cvpcb.equivalence_files`: Up, Down and Remove for each file, an input with Add (Enter adds). Each change calls `footprint.set_equivalence_files` (an undo entry of the project). The button then reads Footprints and returns to the list. Test `the_equivalence_files_pane_adds_orders_and_removes_files_of_the_project`; snapshot `footprint-assignment-equ-1x.png` judged. The search box is 160 px wide to make room for the button.

## Remaining

- Multi-selection of symbols (KiCad assigns one footprint to every selected symbol); the filters are not kept between runs.
- The separate footprint viewer window and its 3D tab; the equivalence file table dialog (`DIALOG_CONFIG_EQUFILES`: the project's `cvpcb.equivalence_files` list); Tab to move focus between the panes (`changeFocus` rows 122 and 123).
- `DIALOG_FP_CONFLICT_ASSIGNMENT_SELECTOR` is not reached in KiCad 10: cvpcb reads the netlist without a `.cmp` file, so
  no component has an alternative footprint. Nothing to port.

## Decisions

- The component list is the output of the engine's own KiCad netlist exporter (`export_loaded`) read back with the cvpcb parser, so it equals what cvpcb receives.
- An unknown reference in `symbol.assign_footprints` is refused; KiCad ignores it.
- `AssignFootprints` hides an empty footprint field without a commit entry; here the hide is part of the transaction.
- The search stack for `.equ` files is the project folder, then the stock data folder and its `template` folder (KiCad's stack is not readable from the source).
- `regex` crate replaces wxRegEx for the text filter.

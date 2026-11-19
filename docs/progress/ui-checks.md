# ui-checks

Lane checks. Brief: `docs/briefs/ui.md`, section ui-checks. Own files: `crates/app/src/shell/checks.rs` and `crates/app/src/shell/checks/`. Engine side: `crates/engine/src/core/checks.rs`, `pcb/drc/`, `sch/erc/`, `progress_reporter.rs`.

Gate: `cargo test -j 4 --release -p kelvin-app` (release only, orchestrator rule of 2026-11-19 06:08), `--snap` PNG files judged by eye; for slice 2, a report saved from the panel equals `kicad-cli pcb drc` and `sch erc` output on five projects, and exclusions written by the panel load in KiCad's order.

## Slice 1 (2026-11-19 06:20 to 07:30)

Scope: both checkers with KiCad's options (refill zones, report all track errors, test schematic parity), progress and cancel, the tabs (violations, unconnected items, schematic parity, ignored tests), severity filters with counts, next and previous marker, markers on both canvases with KiCad's shapes and colours.

Decisions:

- One run path. The panel and the `drc.markers` and `erc.markers` queries run the same engine code: an owned input taken from the engine (`DrcInput`, the ERC's `LoadedSchematic` from `erc_input`), run on the panel's thread with a progress reporter, giving an owned outcome (`DrcMarkers`, `ErcMarkers`) with the markers of every severity. The severity filter then filters that outcome without a new run, as `DIALOG_DRC::UpdateData` filters the providers. Filtering the full list keeps KiCad's order, because both providers filter first and then sort stably by severity. The engine test `reporter_cancels_and_filters_after_the_run` proves the filtered lists equal the queries for five filters.
- The app's own copies of the run (`run_drc`, `run_erc`, `top_names`, `erc_input`, JSON parsing of the report) are removed. They differed from the queries: no drawing sheet, no rule file text from the editor, no schematic parity, no annotation check.
- Progress: a port of `PROGRESS_REPORTER_BASE` (phase message, phase progress, cancel). DRC: the phase message of each provider is KiCad's first `reportPhase` text; cancel is checked between providers. ERC: KiCad's `AdvancePhase` texts of `ERC_TESTER::RunTests`; cancel between tests (KiCad's ERC never stops on cancel; Kelvin stops at the next test). A cancelled run shows what it found, as KiCad's lists do after a cancel, and the status line says so.
- Refill zones: the panel runs the engine command `zone.fill` (an undoable step, as `FillAllZones` pushes "Fill Zone(s)") and then starts the DRC on the filled board.
- The pages are tabs in the panel, as KiCad's notebook pages: ERC shows Violations and Ignored; DRC shows Violations, Unconnected, Parity and Ignored. Each tab shows the count of KiCad's page title (`updateDisplayedCounts`: the filtered count, `N+` past the error limit, "not run" for parity without the test). The badges count every severity, as the dialog's severity check boxes do.
- The DRC options are the dialog's two check boxes and the gear menu's "Report all errors for each track", shown only for DRC with a board, disabled while a check runs. The dialog's "All" check box is not ported: the three severity toggles cover it.
- Board markers: `PCB_PAINTER::draw( PCB_MARKER* )`. A marker whose colour layer is hidden is not drawn. An excluded marker draws only its shadow outline (the painter has no case for `LAYER_DRC_EXCLUSION`), and `LAYER_DRC_EXCLUSION` is hidden by default (`lset.cpp`).
- Next and previous marker: KiCad's `common.Checker.nextMarker` (F8) and `prevMarker` (Shift+F8) actions, on the shown tab's filtered list (`RC_TREE_MODEL::NextMarker`), in the panel header and the command palette.
- A DRC row names the footprint of its first item (by footprint or pad uuid) at the right; an ERC row names the symbol's reference. The message is the row's tooltip and the detail below the list.

Snapshots judged by eye (`D:/kelvin/snaps/checks/`): `pic-drc-1x.png`, `pic-drc-2x.png`, `pic-checks-1x.png`, `pic-checks-not-run-1x.png`, `pic-checks-filtered-1x.png`, `pic-checks-parity-1x.png`, `pic-checks-ignored-1x.png`, `pic-running-drc-1x.png` (progress at 0.1 s), `ch-checks-sheet-1x.png`, `ch-checks-sheet-2x.png` (schematic markers). Defects found and fixed: the truncated DRC segment, sections that hid later pages (now tabs), the truncated "Unconnected" tab, the cut-off filter status, the truncated phase text and the doubled progress label.

## Open

- DRC phases inside a provider (KiCad's second and later `reportPhase` texts) and `reportProgress` inside provider loops: the cancel waits for the running provider.
- Marker path shapes (`LAYER_DRC_SHAPES`, drawn for a brightened marker).
- The zone refill runs on the interface thread.
- ERC "Show all errors" is not ported.
- KiCad's ERC dialog check box defaults come from the saved settings; the panel starts with errors and warnings.
- `LAYER_BOARD_OUTLINE_AREA` is also hidden by default in `lset.cpp`; the layers panel (not this lane's file) shows it.

## Slice 2 (next)

Exclusions with comments, the right-click actions of `DIALOG_DRC::OnDRCItemRClick` and `DIALOG_ERC::OnERCItemRClick`, delete markers, save the report in both formats. Gate: a report saved from the panel equals `kicad-cli pcb drc` and `sch erc` output on five projects; exclusions written by the panel load in KiCad's order.

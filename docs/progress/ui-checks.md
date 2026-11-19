# ui-checks

Lane checks. Brief: `docs/briefs/ui.md`, section ui-checks. Own files: `crates/app/src/shell/checks.rs` and `crates/app/src/shell/checks/`. Engine side: `crates/engine/src/core/checks.rs`, `pcb/drc/`, `sch/erc/`.

Gate: `cargo test -j 4 --release -p kelvin-app` (release only, orchestrator rule of 2026-11-19 06:08), `--snap` PNG files judged by eye; for slice 2, a report saved from the panel equals `kicad-cli pcb drc` and `sch erc` output on five projects, and exclusions written by the panel load in KiCad's order.

## Slice 1 (started 2026-11-19 06:20)

Scope: both checkers with KiCad's options (refill zones, report all track errors, test schematic parity), progress and cancel, the tabs (violations, unconnected items, schematic parity, ignored tests), severity filters with counts, next and previous marker, markers on both canvases with KiCad's shapes and colours.

Decisions:

- One run path. The panel and the `drc.markers` and `erc.markers` queries run the same engine code: an owned input taken from the engine (`DrcInput`, the ERC's `LoadedSchematic`), run on the panel's thread with a progress reporter, giving an owned outcome with the markers of every severity. The severity filter then filters that outcome without a new run, as `DIALOG_DRC::UpdateData` filters the providers. Filtering the full list keeps KiCad's order, because both providers filter first and then sort stably by severity.
- The app's own copies of the run (`run_drc`, `run_erc`, `top_names`, `erc_input`, JSON parsing of the report) go. They differed from the queries: no drawing sheet, no rule file text from the editor, no schematic parity, no annotation check.
- Progress: a port of `PROGRESS_REPORTER_BASE` (phase message, phase progress, cancel). DRC: the phase message of each provider is KiCad's first `reportPhase` text; cancel is checked between providers. ERC: KiCad's `AdvancePhase` texts of `ERC_TESTER::RunTests`; cancel between tests. A cancelled run shows what it found, as KiCad's lists do after a cancel.
- Refill zones: the panel runs the engine command `zone.fill` (an undoable step, as `FillAllZones` pushes "Fill Zone(s)") and then starts the DRC on the filled board.
- Board markers: `PCB_PAINTER::draw( PCB_MARKER* )`. A marker whose colour layer is hidden is not drawn. An excluded marker draws only its shadow outline (the painter has no case for `LAYER_DRC_EXCLUSION`), and `LAYER_DRC_EXCLUSION` is hidden by default (`lset.cpp`).
- Next and previous marker: KiCad's `common.Checker.nextMarker` and `prevMarker` actions, on the shown tab's filtered list (`RC_TREE_MODEL::NextMarker`).

Status: in progress. Nothing committed yet.

## Open

- DRC phases inside a provider (KiCad's second and later `reportPhase` texts) and `reportProgress` inside provider loops: the cancel waits for the running provider.
- Marker path shapes (`LAYER_DRC_SHAPES`, drawn for a brightened marker).
- The zone refill runs on the interface thread.

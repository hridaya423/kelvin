# Finish: checks

## Closed

- Router: PNS regression logs compared with a KiCad 10 log: `cargo xtask pns-regressions` 10 of 10 strict; evidence in the ledger row.
- Router: differential pair to a target on the 45 degree diagonal of the start pad: KiCad 10.0.8 in the container (cases `diffpair_diagonal1`, `diffpair_offdiagonal1`, boards and screenshots in `docs/progress/pns-logs/diagonal/`): the head stops short at the exact diagonal and reaches the pads one millimetre beside it, as Kelvin.
- Update All Tuning Patterns, Rebuild All Generators, Rebuild Selected Generators: KiCad 10.0.8 GUI oracle (`cargo xtask generators-gui`, `docs/progress/tuning-gui/`); 2026-11-25: all 12 boards equal on every generator and track (drc_skew 3 of 3, jetson 167 of 167, vme-wren qa and demos 89 of 89, the others as before). Causes: drc_skew was the order of the obstacles in `find_lines_from_via` (KiCad walks heap addresses; Kelvin now visits arcs first, `docs/deviations.md`); the 1 nm of the vme-wren patterns and the jetson `target_delay` were an artefact of the gate (the oracle file was read with KiCad's cut of mm times 1e6 to an integer). Numbers: `docs/progress/generators.md`.
- `kicad-cli pcb drc` zone-fill digit: `cargo xtask cli-jobs-compare "pcb drc" openair-max` 8 cases, 2 equal, 6 equal apart from the violation order, 0 different (the last digit of a zone point is equal; the lane board fixed the cause on 2026-11-23). `pcbnew-compare` on issue12831: `edit.zone_fill.digest` was equal in the fill; the digest differed in random v4 UUIDs of footprint properties that the source file lacks, which both sides generate at load; the digest of `xtask/fixtures/pcbnew/calls.py` skips them now. 63,043 of 63,045 calls equal; the two others are one crash at `pad2.mut.clone.bad.angle` that the oracle and Kelvin both show (exit code 1 on both sides).
- IPC API `HitTest` of a tuning pattern: `PCB_TUNING_PATTERN::HitTest` (the outline of `getOutline()` from the `base_line` that the board file keeps, then the copper of the members) answers; the five failures of the whole-corpus gate were the chord midpoint of an arc member in the gate's case, and the missing outline. Whole corpus `cargo xtask api-compare`: 168,430 responses, 168,430 equal, 0 failures (2026-11-26, 810 s). The first run after the merge of `dev` found 166 failures of `SaveCopyOfDocument (project file)` and a polygon closing point (the python lane made the whole-footprint resend keep stored details for every client; now for a pcbnew Python session only, and the gate expects the project as a save completes it: `ProjectFile::complete_for_save`).
- BOM `--variant`: `${VARIANT}` is expanded (the job set no current variant on the schematic). `cargo xtask variants` whole corpus: equal 280, different 0, kicad failed 0; the 30 BOM cases count. Open: 3 board SVG cases `Lite/svg-fab` still print WAITING (board plot with a variant: `<desc>LITE-FP` and the texts of the variant field; not a BOM case).
- Interactive tests (`crates/app`): the Explorer window is found by class `CabinetWClass` and the folder title with ` - File Explorer`; the plugin directory test closes its window; the Gerber dialog test types two paths (commit `cf0ae5b0e`). Not run here (no desktop session).

## Moved to other agents (orchestrator, 2026-11-24)

- `pcbnew` board read calls, drc-rules fixtures `geometry` and `via-count` (`matched_length.rs`), DRC rule editor `mains1`.

## Container

- My container work is finished. No container of mine runs.

## Ledger against KiCad's lists (read-only, 2026-11-26)

Method: a script over `D:/kelvin/ref/kicad` (`eeschema`, `pcbnew`, `common`, `kicad`, `gerbview`, `pagelayout_editor`, `pcb_calculator`, `cvpcb`, `3d-viewer`, `include`) against the feature and source cells of every row of `docs/parity/*.md`. A KiCad entry has a row when its class name or the stem of its source file appears in the feature or source cell of a row.

Dialogs and panels: 300 `dialog_*` and `panel_*` source stems, 538 `DIALOG_*` and `PANEL_*` class names (`.fbp` and headers). 268 stems have a row. These 32 have none:

- Declared in KiCad and never built or used (no `.cpp`, no `.fbp` in a build list, no use): `DIALOG_IMAGE_EDITOR` (`include/dialogs/dialog_image_editor.h`), `PANEL_GENERATE_COMPONENT_CLASSES` (`include/dialogs/panel_generate_component_classes.h`), `PANEL_GLOBAL_LIB_TABLE_CONFIG` (`include/dialogs/panel_global_lib_table_config.h`), `PANEL_STARTWIZARD_PCM` (`kicad/widgets/panel_startwizard_pcm_base.fbp`), `DIALOG_CHOOSE_SYMBOL` (`eeschema/dialogs/dialog_choose_symbol.h`, header only), `DIALOG_SHIM` (base class).
- Built dialogs with no row of their own (a row for the feature mentions the dialog in a note, or the feature has a row and the dialog has none): `DIALOG_EXPORT_3D_IMAGE` (`3d-viewer/dialogs/dialog_export_3d_image.cpp`, used by `eda_3d_controller.cpp`), `DIALOG_GENCAD_EXPORT_OPTIONS` (`pcbnew/dialogs/`), `DIALOG_MAP_LAYERS` (`pcbnew/dialogs/`), `DIALOG_PRINT_PCBNEW` (`pcbnew/dialogs/`), `DIALOG_PRINT_GERBVIEW` (`gerbview/dialogs/`), `DIALOG_SELECT_ONE_PCB_LAYER` (`gerbview/dialogs/`), `DIALOG_MULTI_UNIT_ENTRY` (`common/dialogs/`), `DIALOG_GIT_PROGRESS` (`common/dialogs/git/`), `PANEL_GIT_REPOSITORIES` (`common/dialogs/git/panel_git_repositories_base.fbp`), `PANEL_DESIGN_BLOCK_CHOOSER` (`common/widgets/`), `DIALOG_BOM_HELP_MD`, `DIALOG_DRC_JOB_CONFIG`, `DIALOG_ERC_JOB_CONFIG`, `DIALOG_REMOTE_SYMBOL_CONFIG` (named in the notes of other rows, which name the code that ports them).
- Text pages of the custom rule help (`pcbnew/dialogs/panel_setup_rules_help_1clauses.h` to `_10documentation.h`, 10 files; `panel_setup_condition_help_1clauses.h`, `_6notes.h`): the notes name the syntax help of `panel_setup_rules` and the rule editor, not the pages.

File formats: every `PCB_IO_MGR::PCB_FILE_T` (16 types) and `SCH_IO_MGR::SCH_FILE_T` (12 types) has a row in `08-formats.md`; every `PCB_IO`, `SCH_IO`, plotter, `NETLIST_EXPORTER_*` and exporter class has a row, except `SCH_IO_ALTIUM_LIB_CACHE` (`eeschema/sch_io/altium/sch_io_altium_lib_cache.h`, a helper of the Altium importer). The `.cpp` files of the plugin, plotter and exporter directories that no row names are helpers of a plugin with a row (parsers, loaders, builders, `u3d` bit writer, `step` model files, `common/io/*` parsers); none is a format of its own.

Actions and `kicad-cli` commands: checked 2026-11-25 in `finish-gates-sch.md` (906 of 907 actions, 43 of 43 commands).

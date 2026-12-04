# v0.2 parity lane

Scope: a KiCad 9 (or older) project opened and saved through Kelvin must end as KiCad 10.0.8 leaves it. Started 2026-12-04 from the diff lane's report: an MCP open and save of `jetson-agx-thor-baseboard` deleted its schematic bus aliases.

## Done

### 1. Bus aliases of KiCad 9 sheets (fixed)

Root cause. KiCad's parser hands each `(bus_alias` to `SCH_SCREEN::AddBusAlias`, which forwards to `SCHEMATIC::AddBusAlias` (eeschema/schematic.cpp). That keeps one ordered list per schematic (`m_busAliases`: the project's aliases first, then each sheet's in parse order, an identical name and member list only once) and rewrites the project's `schematic.bus_aliases` from it (`updateProjectBusAliases`: the first definition of a name wins). The KiCad 10 writer never writes `bus_alias`; the GUI save (`SCH_EDIT_FRAME::SaveProject`) then writes the `.kicad_pro`. Kelvin kept the aliases on `Screen::bus_aliases`, its writer dropped them, and nothing moved them into the project file. The reporter's reading was right.

Fix (commit ad6512fca):
- `crates/engine/src/sch/bus_aliases.rs`: port of `AddBusAlias`, `loadBusAliasesFromProject`, `updateProjectBusAliases`, and the alias cache of `CONNECTION_GRAPH::buildItemSubGraphs` (last definition of a name wins there).
- `sch::Schematic::bus_aliases` is KiCad's `m_busAliases`. The hierarchy loader moves each sheet's aliases into it as it parses the sheet; `eeschema_helpers::loaded_from` (port of `LoadSchematic`) puts the project's aliases in front.
- `Engine::open` writes the project map into `schematic.bus_aliases` when it differs. The project file is then written by the next save that writes a document, as KiCad's `SaveProject` does when the root is older or the content changed. An unedited KiCad 10 project still writes nothing.
- A project edit (`bus_aliases.set` and the other setup commands, and their undo) reloads the list from the project only when the project map changed, as the setup dialog's `SetBusAliases` does.
- Sheet import, design-block placement and drawing a sheet from a file add the loaded sheets' aliases to the project in the same commit (`LoadSheetFromFile` parses into the open schematic). Undo removes them.
- The Altium importer's harness aliases (and CADSTAR's names) reach the imported project's map by the same rule.
- Connectivity (engine, render, netlist) reads the one list; the render API no longer takes a project for it.

Evidence (PC, KiCad 10.0.8 `kicad-cli` through `C:/kelvin-build/kcli`, `~/kelvin-build/tmp-parity/repro.sh`):
- Before, on a copy of jetson, MCP open + save: `m2.kicad_sch` 12 `(bus_alias` → 0, root 1 → 0; `.kicad_pro` not written and without `bus_aliases`; `kelvin sch export netlist` of the saved copy differs from the original's in 7505 lines.
- After: the same steps write the 15 sheets and `jetson-agx-thor-baseboard.kicad_pro`; it holds 16 aliases (CAM_CTRL, CAN, CSI, DP, GPIO, HDMI, I2C, I2S, M2_E, PCIe, RGMII, SFI, SPI, UART, USB, USBSS); the netlist of the saved copy differs from the original's in 0 lines. The other changed lines of the `.kicad_pro` are the defaults that every Kelvin project save already adds (`apply_defaults`).
- `kelvin sch upgrade --force` on the jetson root equals `kicad-cli sch upgrade --force` byte for byte on every file of the folder. Both drop the root's one alias, because `JobUpgrade` never saves the project. That is KiCad's own loss; it explains the diff lane's "12 added, 12 changed". Kelvin keeps it (porting rule: no file may differ).

Tests (commit f6d4e58c0), fixture `crates/engine/tests/data/bus-alias-v9` (a KiCad 9 root with alias DATA[D0 D1] and a sub-sheet with ADDR and DATA[D0 D1 D2]):
- `core::bus_aliases_tests::kicad_9_bus_aliases_move_into_the_project_file_on_open_and_save_and_the_first_definition_of_a_name_wins_there`: the loaded list, the saved `.kicad_pro` map `{ADDR: [A0, A1], DATA: [D0, D1]}`, the root equal to `alias.kicad_sch.expected` (the `kicad-cli sch upgrade --force` output, CR removed) plus `(embedded_fonts no)`, no alias left in the sub-sheet, the reopened list, and an unedited resave that writes nothing.
- `core::bus_aliases_tests::a_kicad_9_sheet_imported_into_a_project_adds_its_bus_aliases_to_the_project_and_undo_takes_them_back`.
- `cargo test -p kelvin-engine --lib -- bus_alias sch_import_tests`: 11 passed. `-- bus netlist connection sch_connection`: 61 passed.

### 2. Corpus check: `cargo xtask sch-open-save [filter]` (commit 00088978f)

For each corpus `.kicad_sch` older than KiCad 10, it copies the hierarchy and its `.kicad_pro`, runs `Engine::open` and `save`, and compares the saved file with the cached `kicad-cli sch upgrade --force` output (the oracle of `sch-roundtrip`). It also checks that every `(bus_alias` name in the hierarchy's files reaches the saved project file.

| | before the fix | after |
| --- | ---: | ---: |
| files older than KiCad 10 | 355 | 355 |
| with their own `.kicad_pro`: equal / different | 106 / 55 | 106 / 55 |
| without a `.kicad_pro`: equal / different | 20 / 174 | 20 / 174 |
| files with bus aliases kept in the project file | 3 | 15 (12 written by the save, 3 already listed) |
| files with bus aliases lost | 34 | 22 |

The `.kicad_sch` counts are the same before and after: the fix changes no schematic byte.

Causes of the remaining text differences. None is a bus alias, and none comes from this lane. kicad-cli is not an exact oracle for the editor's save:
- Every file opened as the root: the Engine writes `(embedded_fonts …)`/`(embedded_files …)`, kicad-cli does not. `JobUpgrade` reloads the file into a second, detached `SCH_SHEET`, so `GetTopLevelSheet(0) == aSheet` fails in `SCH_IO_KICAD_SEXPR::Format`. The check strips that block before it compares.
- The same detached reload skips `LoadSchematic`'s fix-ups, which the Engine (like the GUI's `OpenProjectFiles`) applies. The 55 with-project differences group by first differing token: `sheet_instances` and its masked `<end>` form (the detached sheet has no root instance, so `HasRootInstance()` is false), symbol `(instances` (UpdateSymbolInstanceData from the root's `symbol_instances`), Reference and unit values (same source), page numbers (`RepairPageNumbers`: vme-wren 71 vs 26, CM5_MINIMA_3 2 vs 7), `Value` (FixLegacyPowerSymbolMismatches, legacy_power), `Sim.*` fields (MigrateSimModels, legacy_pot).
- Files without a `.kicad_pro` (174) are mostly sub-sheets opened alone. kicad-cli keeps the instances stored in the file, with their project names and paths. The Engine opens the file as a project-less root and writes `(project "")` instances for that root.
- The editor-path oracle (the GUI save) cannot be run headless, and the existing `sch-roundtrip` gate compares Kelvin's own upgrade path with kicad-cli byte for byte (vme-wren: 38 identical, 0 different).

### 3. Sweep of the class

Screen data that the reader keeps and the KiCad 10 writer drops or moves:
- `bus_aliases`: fixed above.
- `legacy_symbol_instances`, `legacy_sheet_instances` (root `symbol_instances`/`sheet_instances` of files before 20221002/20221110): already moved into the hierarchy by `loaded_from` (port of `LoadSchematic`).
- `embedded_fonts`, `embedded_files` of any sheet: already moved to the schematic level by the hierarchy loader (`move_to_schematic`, formerly `take_embedded`) and written on the first top-level sheet, as KiCad does.
- Board: legacy view settings already go to the `.kicad_prl` on open. Legacy net classes and design settings (`board.legacy.loaded_net_settings`, `design_settings_loaded`) reach the project only on the import path (`store_loaded_settings`), not on `Engine::open` (`BOARD::SetProject` does it on every load). The only corpus board with a project and `(net_class` (qa/data/pcbnew/issue18839, KiCad 8) has a Default class that already equals the project's, so no loss shows. Not changed: latent, recorded below.

### 4. The two suspected drifts (lane/ship has no commit on them; checked with `git log lane/ship`)

Jetson board, `kelvin pcb upgrade --force` and `kicad-cli pcb upgrade --force` three times each on copies (`~/kelvin-build/tmp-parity/pcb-up.sh`):
- pass 1: 140,308 changed lines against the source in both; pass 2: 280,574; pass 3: 2. Kelvin equals kicad-cli byte for byte after every pass (0 differing lines).
- `target_delay_max 130.2` → `130.199999` (pass 2) → `130.199998` (pass 3) in KiCad too. Cause: `STRING_ANY_MAP::get_to_iu` (include/string_any_map.h) assigns `number * m_iuScale` to an integer, which truncates 130199999.99… to 130199999, so a tuning pattern loses 1e-6 per save (pcb_tuning_pattern.cpp:1886). The track order also changes between passes 1 and 2 in KiCad itself.
- `.kicad_prl`: kicad-cli creates it too (`PGM_KICAD::OnPgmExit` → `SETTINGS_MANAGER::Save` saves the project local settings); Kelvin's file equals KiCad's byte for byte. `kicad-cli sch upgrade` creates the same `.kicad_prl` (2312 bytes, identical).
- An unedited MCP save of the jetson project writes no board: three saves in a row leave the board byte-identical.

Kelvin ports KiCad's behaviour exactly here; a fix would make Kelvin's file differ from KiCad's, which the deviation rule forbids. Decision for the orchestrator if wanted.

### Checks

Phase 2: `cargo xtask comments`: 0 forbidden. `cargo check --workspace --all-targets`: passes. `cargo test -p kelvin-engine --lib`: 2845 passed, 14 failed before the test updates; after them the 12 line-end tests and the 3 new board-project tests pass, and the 2 remaining failures are listed under Remaining (not this lane's). `cargo test -p kelvin-render --lib`: 84 of 84; `--test shader_cache`: 3 of 3 runs pass.

## Phase 2: the orchestrator's four decisions (2026-12-04)

### Decision 1, schematics: the premise does not hold (no change, ruling needed)

KiCad's schematic editor does not create a `.kicad_pro` for an existing schematic opened without one. `SCH_EDIT_FRAME::OpenProjectFiles` (eeschema/files-io.cpp, about line 210) runs `if( !pro.Exists() && !legacyPro.Exists() && !( aCtl & KICTL_CREATE ) ) Prj().SetReadOnly();`, and on save `saveProjectSettings` → `SETTINGS_MANAGER::SaveProject` returns at `if( aProject->IsReadOnly() ) return false;`. So KiCad 10.0.8 itself drops the bus aliases of the 22 project-less corpus schematics (none has a legacy `.pro` either). Phase 1's note that "the GUI creates the project file" was wrong and is corrected here. Kelvin ports KiCad exactly and writes no project file; keeping the aliases would need a deviation (rule 37), which is the orchestrator's to decide.

### Decision 1, boards: ported

KiCad's board editor does create the project. `PCB_EDIT_FRAME::OpenProjectFiles` (pcbnew/files.cpp) loads an in-memory default project, `SetBoard` → `BOARD::SetProject` moves the legacy net classes into it and keeps the board's legacy design settings as the project's, legacy design settings or legacy view settings mark the board modified, and `SavePcbFile` calls `SETTINGS_MANAGER::SaveProjectAs` when `<name>.kicad_pro` does not exist, which writes `<name>.kicad_pro` and `<name>.kicad_prl`.

Port (`crates/engine/src/core/board_project.rs`, `core/mod.rs`, `pcb/setup.rs`, `pcb/legacy_settings.rs`):
- The board parser now keeps every legacy setup value that `parseSetup`/`parseDefaults` put in `BOARD_DESIGN_SETTINGS`: user track widths (with KiCad's leading 0), user vias (leading 0 0), diff pairs, zone clearance, pad size and drill, per-layer-class line widths, text sizes, thicknesses, italic and upright, dimension units and precision. Before, it read and dropped them.
- `Engine::open` marks a board with legacy design settings or legacy view settings modified, as KiCad does.
- A save that writes a board without a project file creates both files when `<name>.kicad_pro` does not exist: default project, the constructor values of the design settings (`upright` false, pad 1.27 x 1.27 drill 0.8), the legacy values, the legacy net classes with priority -1, and a `.kicad_prl` with the legacy view. A legacy `<name>.pro` seeds the project through `ProjectFile::migrate_from_legacy`.

Oracle: KiCad's own Python `pcbnew.LoadBoard` + `pcbnew.SaveBoard` (pcbnew_scripting_helpers.cpp; `SaveBoard` calls `SaveProjectAs` like the editor) run on copies on the PC with the private settings folder. Its files are the test fixtures in `crates/engine/tests/data/board-project/` (`*.expected`, LF as KiCad writes JSON).
- `board_project_tests::saving_a_kicad_5_board_without_a_project_creates_the_project_files_that_keep_its_legacy_settings_as_kicad_does`: `legacy.kicad_pcb` is issue4139 with two user track widths, a user via, a user diff pair and a second net class `Power` added. Kelvin's `.kicad_pro` and `.kicad_prl` equal KiCad's byte for byte.
- `saving_an_edited_kicad_10_board_without_a_project_creates_default_project_files_as_kicad_does` (issue19405_roundrect_teardrop): byte-equal to KiCad; an unedited board writes nothing; a second save does not create the project again.
- Before this change both tests fail: Kelvin wrote no project file, so the net class `Power`, the track widths, vias and diff pairs and the design rules were gone after the save.

The three KiCad 5 corpus boards: issue4139 is covered by the fixture above (same board plus additions). issue4257 has a legacy `issue4257.pro`: KiCad's Python `LoadBoard` crashes on it (exit 139, a segfault while migrating the `.pro`), so it has no oracle; Kelvin migrates only the text variables of a `.pro` (the port that existed). ZoneFill-4.0.7 (KiCad 4): KiCad's Python `LoadBoard` did not finish in 1800 s (timeout 124), so no oracle; `cargo xtask pcb-open-save` checks that its legacy values reach the new project file. The editor infers the copper edge clearance of a board without one (`inferLegacyEdgeClearance`); Python's `LoadBoard` does not. Kelvin follows the editor.

### Decision 3: legacy board settings with a project, ported

`Engine::open` with a project now runs `board_project::set_project` (port of `BOARD::SetProject`): legacy net classes replace the project's net classes, and legacy design settings replace `board.design_settings` (constructor values plus the board's values). The project and, when the board had legacy view settings, the `.kicad_prl` are written with the board's save, as `SETTINGS_MANAGER::SaveProject` does. Before, the engine moved only the view settings, into memory, and never wrote the `.kicad_prl`.
- `board_project_tests::opening_a_kicad_5_board_with_a_project_moves_its_net_classes_and_design_settings_into_the_project_on_save`: the same constructed board beside a project with a text variable. Kelvin's `.kicad_pro` and `.kicad_prl` equal KiCad's (Python `LoadBoard` + `SaveBoard`) byte for byte; the text variable stays.
- That test found a second gap: `PROJECT_FILE::LoadFromFile` gives a project with an empty `top_level_sheets` the default sheet `<name>.kicad_sch` (nil uuid), and saves it. `Project::open` now does the same in memory (`project/open.rs`), after the root lookup, so which schematic opens does not change.
- Board text: KiCad's Python `SaveBoard` also writes `(property "REVISION" "B")` from the text variable (`SynchronizeProperties`). That is the scripting path; `kicad-cli pcb upgrade`, the oracle of `pcb-open-save`, does not. Not compared further.

### Decision 2: line endings, ported

KiCad 10.0.8 writes CRLF on Windows for every text file that goes through `FILE_OUTPUTFORMATTER` or `PRETTIFIED_FILE_OUTPUTFORMATTER` (common/richio.cpp; both open their file with the default mode `"wt"`): boards, schematics, symbol libraries, footprints, library tables, drawing sheets, netlists. JSON settings (`.kicad_pro`, `.kicad_prl`, design-block JSON) go through `KIPLATFORM::IO::AtomicWriteFile` in binary mode, so LF; the custom rules editor writes its text raw with `AtomicWriteFile`, and the save-as of rules is `KiCopyFile`, so raw bytes. Measured on the PC, kicad-cli output, CR count / line count: `.kicad_sch` 13885/13885, `.kicad_pcb` 21277/21277, `.kicad_sym` 14804/14804, `.kicad_mod` 597/597, `.kicad_prl` 0/105; KiCad's Python `SaveBoard` output: `.kicad_pcb` 926/926, `.kicad_pro` 0/341, `.kicad_prl` 0/103.

Port: `crates/engine/src/richio.rs` (`text_mode`, `write_text_file`) and every engine, CLI, API and app writer of those formatter files goes through it; JSON and rules writers stay binary. The gates compare unstripped on the platform where they run: `pcb.rs` (`read` keeps `\r`; a current-version source is compared as `text_mode(source)`), `sch.rs` (library, editor and upgrade comparisons; a line-end count check reports a CRLF mismatch first), `sch-open-save` and the new `pcb-open-save` compare the saved bytes with kicad-cli's bytes. Engine tests that compared a saved file with LF text now expect `text_mode` of it (11 tests), and the bus-alias test compares the root sheet's bytes with `text_mode` of the oracle.

### Decision 4: the flaky shader-cache test, cause in the test, fixed

Two causes, both in the test (`a_picture_is_the_same_without_a_shader_cache_with_a_kept_one_and_with_a_damaged_one`):
- Line 390 compared each recompiled shader file with the first compile's bytes. FXC does not give the same bytes twice in a debug build: a diagnostic run on the PC showed every recompiled file at the same length, but with a different DXBC checksum (bytes 4 to 19 of the container) and different bytes only inside the `SPDB` chunk, the embedded PDB debug info, which carries a new signature for each compile. So that assertion could never hold. In its own process it failed 3 runs out of 3.
- Line 375 failed in the lib test binary only. `keep_compiled_shaders_in` fills a process-wide `OnceLock` (`vendor/wgpu-hal/src/dx12/shader_disk_cache.rs`), so the render tests running in parallel threads compile into the same folder; a thread whose first load ran before a file existed compiles that key again and replaces the file with new debug bytes between the test's two reads. Which assertion failed depended on the thread timing.

Fix: the test moved to its own integration-test binary (`crates/render/tests/shader_cache.rs`), so it owns its process and cache folder, and it now asserts what the cache must do: each damaged file is replaced, and a further render reads the replaced files as they are (no rewrite) and gives the same picture. 3 of 3 runs pass; `cargo test -p kelvin-render --lib` passes 84 of 84 without it.

### Corpus numbers after phase 2 (PC, unstripped bytes)

`cargo xtask pcb-open-save` (new): every corpus board older than KiCad 10 is copied with its project files, opened by the Engine, marked edited and saved; the saved bytes are compared with the cached `kicad-cli pcb upgrade --force` bytes (CRLF on the PC, new UUIDs masked, KiCad's heap-order fallback), and a board with legacy settings must have its net classes and track widths in the project file.
- 214 boards opened and saved (91 KiCad 10 boards skipped, 2 rejected by kicad-cli and Kelvin alike).
- With a project file: 153 equal kicad-cli byte for byte, 0 different. Without: 61 equal, 0 different.
- Legacy settings kept in the project file: 4, lost: 0. Project files created for boards without one: 61. Errors: 0.

`cargo xtask sch-open-save`, now on unstripped bytes: 355 files older than KiCad 10 (70 KiCad 10 files skipped). With a project file: 106 equal, 55 different; without: 20 equal, 174 different; 0 differ in line-end style; bus aliases kept in 15 files (12 project files written), lost in 22 (the project-less files of decision 1); errors 0. The same counts as phase 1: the remaining differences are the detached reload of `kicad-cli sch upgrade` explained in section 2.

## Phase 3: project-less schematics with bus aliases (the orchestrator's ruling of 2026-12-04)

Ruling: a deviation is allowed, but no file Kelvin writes may differ from KiCad's; Kelvin writes what KiCad writes and does not lose the aliases silently. Entry: `docs/deviations.md`, "Lane parity".
- Engine (`core/sch_project.rs`): `bus_aliases_lost_without_project` (the alias names a save of a project-less schematic drops), `save_warning` (the one warning text), `create_schematic_project` (port of `SCH_EDIT_FRAME::SaveProject` with Save As and "Create a new project for this schematic" under the same name: the default project with the schematic settings, `schematic.bus_aliases`, the hierarchy's `sheets` with the root named "Root" as `OpenProjectFiles` names it, `meta.version` 3, empty `top_level_sheets`, and a default `.kicad_prl`; then the project is loaded so later saves keep the aliases). `unverified: ` the bytes of that project file against KiCad: the Save As dialog is GUI-only and no agent machine runs KiCad's GUI (the PC's agent session is not a desktop; the Mac mini has no KiCad).
- MCP (`crates/cli/src/session.rs`) and attached agents (`crates/app/src/shell/attach.rs`): `save` keeps KiCad's writes and adds `warnings`; new tool `create_project`.
- App (`crates/app/src/shell/project_less_save.rs`): Save and Save All ask first, with "Create project file" as the default. Not covered: the save inside the "Save changes before closing?" prompt saves as KiCad does without the notice (it needs a synchronous answer).
- Tests, one per path, all pass on the PC: engine `a_save_without_a_project_drops_the_bus_aliases_as_kicad_does_and_its_warning_names_them_and_the_recovery_call` and `create_project_writes_the_project_file_with_the_bus_aliases_and_the_sheets_and_the_save_after_it_keeps_them`; MCP `a_save_of_a_schematic_without_a_project_warns_of_its_bus_aliases_and_create_project_keeps_them`; app `saving_a_schematic_without_a_project_names_the_bus_aliases_it_drops_before_the_write_and_creates_the_project_by_default` and `save_without_them_writes_what_kicad_writes_and_no_project_file`.
- The full app suite found five regressions of phase 2, fixed in `a19d09bad`: the legacy design settings grew `Board`, which `State` holds inline, past the stack limit of `stack_tests` (29,072 bytes of 28,864; `Board::legacy` is now boxed); four app tests compared saved files with LF text (`board_save_tests::save_a_copy_...` and three `symbol_editor::dialog_tests`).
- Four app tests fail at the lane base `cc9e2735b` too, run alone on the PC: `control_tests::kicad_control_openproject_and_opendemoproject_...` (demos folder), `find_things_tests::the_status_bar_says_which_keys_are_on_...` and `audit_fix_tests::no_view_tab_is_lit_...` (element not on screen), `net_color_tests::while_a_net_is_highlighted_...` (highlight colour). Plus the known `a_dropped_svg_...` and `simulator_tests::the_plot_fills_while_the_run_goes_...` (timing under load, listed as known in `fix-small-faults.md`). Not this lane's.
- Final run on `a19d09bad`: `kelvin-app` 1,658 passed, 6 failed (the six above), 28 ignored; `kelvin-engine` bus_aliases, board_project and setup tests 47 passed; `kelvin-cli --test mcp` 2 passed; `cargo check --workspace --all-targets` passes; `cargo xtask comments` 0 forbidden.

## Remaining (with reasons)

1. Schematics without a `.kicad_pro` (22 corpus files) lose their bus aliases in KiCad 10.0.8 too. Ruled and done in phase 3: the save still writes what KiCad writes, and it names the aliases first. The project file that `create_project` writes is `unverified: ` against KiCad bytes (GUI-only in KiCad).
2. issue4257 (KiCad 5 board with a legacy `.pro`): no oracle, KiCad's Python crashes on it. Kelvin's `.pro` migration covers the text variables only.
3. GUI-only open fix-ups that `LoadSchematic` lacks (`RecalculateConnections(GLOBAL_CLEANUP)`, the `UpdateSheetInstanceData` version gate of `OpenProjectFiles`) were not compared: no headless oracle.
4. `core::pcb_courtyard_conflicts_tests::a_drag_of_three_footprints_...` fails on the PC at the lane's base commit too (`cc9e2735b`): it reads `C:/kelvin-build/bench/boards/jetson-agx-thor-baseboard/...`, which is missing there, so it sees one board without conflicts. `core::sch_symbol_editor_tests` share one temp folder per process and race in a full run (passes alone). Neither is this lane's change.

## For the orchestrator

`sh C:/kelvin-build/user-files-check` reported after this lane's first `kcli sch upgrade` call (2026-12-04 05:58 UTC): `USER KICAD SETTINGS FILES CHANGED: now 2026-11-20 01:23:13 2026-11-24 22:24:35, baseline 2026-11-20 01:23:13 2026-11-21 14:45:02`. The changed time of `kicad_common.json` is 2026-11-24 22:24:35, ten days before this lane started, and it did not move during the lane's later calls. This lane's calls all went through `C:/kelvin-build/kcli`: `kcli sch upgrade --force <copy>` (jetson root, the fixture root and sub-sheet) and `kcli pcb upgrade --force <copy>` (jetson board, three times). The user's file was not touched or repaired.

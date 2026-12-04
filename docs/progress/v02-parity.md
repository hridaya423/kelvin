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

`cargo xtask comments`: 0 forbidden in 0 files. `cargo check --workspace --all-targets`: passes. `cargo test -p kelvin-render --lib`: 84 passed, 1 failed (`headless::tests::a_picture_is_the_same_without_a_shader_cache_with_a_kept_one_and_with_a_damaged_one`, a D3D shader-cache test in a file this lane did not touch. It failed at two different assertions in two runs, lines 375 and 390, so it depends on the machine).

## Remaining (with reasons)

1. A file opened without a `.kicad_pro` loses its bus aliases (22 corpus files, all listed by `cargo xtask sch-open-save`) and, for a KiCad 5 board, its legacy net classes and design rules (issue4257, issue4139, ZoneFill-4.0.7). KiCad's GUI keeps them: `PROJECT_FILE` is built with createIfMissing and createIfDefault both true, so `saveProjectSettings` creates `<name>.kicad_pro` on the first save. Kelvin never creates a project file for a project-less document. That is a product change (a new file appears beside a lone schematic or board) for the orchestrator to decide; `kicad-cli sch upgrade` loses the aliases too.
2. Legacy board net classes and design settings on `Engine::open` with a project (`BOARD::SetProject`): latent, no corpus loss (see the sweep). Port it with the item above if wanted.
3. Line endings: kicad-cli and the KiCad editor write through text-mode `FILE_OUTPUTFORMATTER` (`"wt"`), so on Windows every `.kicad_sch`/`.kicad_pcb` ends lines with CRLF. The Engine's `atomic_write` writes LF on every platform, and the gates strip `\r` before they compare. That is not a data loss, but a Windows save is not byte-identical to KiCad's. Cross-cutting; not this lane's to change.
4. GUI-only open fix-ups that `LoadSchematic` lacks (`RecalculateConnections(GLOBAL_CLEANUP)`, the `UpdateSheetInstanceData` version gate of `OpenProjectFiles`) were not compared: no headless oracle.

## For the orchestrator

`sh C:/kelvin-build/user-files-check` reported after this lane's first `kcli sch upgrade` call (2026-12-04 05:58 UTC): `USER KICAD SETTINGS FILES CHANGED: now 2026-11-20 01:23:13 2026-11-24 22:24:35, baseline 2026-11-20 01:23:13 2026-11-21 14:45:02`. The changed time of `kicad_common.json` is 2026-11-24 22:24:35, ten days before this lane started, and it did not move during the lane's later calls. This lane's calls all went through `C:/kelvin-build/kcli`: `kcli sch upgrade --force <copy>` (jetson root, the fixture root and sub-sheet) and `kcli pcb upgrade --force <copy>` (jetson board, three times). The user's file was not touched or repaired.

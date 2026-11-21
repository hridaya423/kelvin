# Stream: project-io

Branch `t3/project-io`. Build with `CARGO_TARGET_DIR=D:/kelvin/target-project-io CARGO_BUILD_JOBS=4 cargo ... -p kelvin-engine -p xtask`.

## Done

All code is in `crates/engine/src/project/` plus `xtask/src/project.rs`. One dispatch line in `xtask/src/main.rs`.
One shared-file edit: `crates/engine/Cargo.toml` enables `serde_json/float_roundtrip` so that floats parse exactly as nlohmann reads them.

| File | Port of | Content |
| --- | --- | --- |
| `json.rs` | `json_settings.cpp` (`formatFileContents`) | nlohmann `dump(2)` layout: sorted keys, 2-space indent, float layout (`1.0`, `1e-05`, `1e+21`), final newline. Dotted-path `at` and `set`. |
| `project_file.rs` | `project_file.cpp`, `net_settings.cpp`, `board_project_settings.cpp`, `board_design_settings.cpp`, `schematic_settings.cpp`, `erc_settings.cpp` | `ProjectFile` keeps the whole JSON document. Typed readers: sheets, boards, top-level sheets, text variables, pinned libraries, drawing-sheet paths, bus aliases, net settings, board rules, track widths, via and diff-pair dimensions, severities, exclusions, ERC pin map, schematic drawing, layer presets. Typed writers: text variables, net settings (four keys only), severities. Unmodelled keys survive. |
| `local_settings.rs` | `project_local_settings.cpp` | `LocalSettings` for `.kicad_prl`: board visibility, selection filters, opacity, net colour mode. |
| `library_table.rs` | `library_table.cpp`, `library_table_parser.cpp` | Reader, writer (version 7, `/` in URIs, `FormatMode::LibraryTable`), options map, URI resolution. |
| `env_vars.rs` | `env_vars.cpp`, `KIwxExpandEnvVars` in `common.cpp` | `Environment`, `${VAR}` / `$(VAR)` / `%VAR%` expansion, escapes, `KICAD*_SYMBOL_DIR` style fallbacks to the current version, stock directory defaults. |
| `drawing_sheet/` | `common/drawing_sheet/*` | Item model, reader (all item kinds, legacy `%` variables, legacy overbar), writer, `format_double` (`FormatDouble2Str`), built-in default and empty sheets. |
| `open.rs` | `project.cpp`, `paths.cpp`, `library_manager.cpp` | `Project::open`: board file, root schematics, `.kicad_prl`, drawing-sheet paths, project and global library tables (user config dir, then stock template), text variables, `KIPRJMOD`. |

## Gate numbers (`cargo xtask project-roundtrip`, 447 files)

| Kind | identical | older-format | different | error |
| --- | --- | --- | --- | --- |
| `.kicad_pro` | 312 | 21 | 1 | 0 |
| `.kicad_prl` | 0 | 2 | 0 | 0 |
| `.kicad_wks` | 0 | 40 | 0 | 0 |
| `sym-lib-table` | 5 | 39 | 0 | 0 |
| `fp-lib-table` | 6 | 21 | 0 | 0 |
| total | 323 | 123 | 1 | 0 |

Older-format reasons:

- `.kicad_pro` x20 and `.kicad_prl` x2 and one table of each kind: CRLF line endings (hand-authored templates in `D:/KiCad/share/kicad/template`). Content equals our output after CRLF to LF.
- `.kicad_pro` x1: no `meta.version`.
- `.kicad_wks` x37: file version 0 (`page_layout`), x2: version 20220228, x1: `cern-ohl-left.kicad_wks` is identical except `generator_version "7.99"` and a missing final newline.
- `sym-lib-table` x38 and `fp-lib-table` x20: KiCad 6-9 row layout (`(name "x")(type "y")` with no spaces, or 2-space indent). KiCad 10 writes spaced rows with tab indent.
- Every older-format output was also re-read and re-written: the second write equals the first.

Different (1): `qa/data/pcbnew/keepout_disallow/keepout_disallow.kicad_pro` has `keepout_disallow` out of key order in `rule_severities`. nlohmann sorts keys, so KiCad 10 cannot have written this file. It is hand-edited or written by a dev build.

No `.kicad_prl` and no `.kicad_wks` in the corpus carry the KiCad 10 header, so the writers for these two are verified only on the older files above and on the built-in sheet. The 5 + 6 KiCad-10 tables and 312 `.kicad_pro` are byte-identical.

`kicad-cli` has no command that re-saves a `.kicad_pro` (`sch upgrade` leaves it alone and writes a `.kicad_prl` instead), so older project files have no oracle. Per the task, schema versions other than 3 are reported as older-format.

## Project open (same command)

334 of 334 projects open. Board file found for 226, root schematic for 237, neither for 10 (qa projects with other file names). `.kicad_prl` found for 2.
Global tables (stock template, since `%APPDATA%/kicad/10.0` holds none): 378 library rows, 0 missing on disk.
Project-scope rows: 498, 22 missing on disk. They are absolute paths from other machines, libraries that the corpus does not ship, and `$(KISYSMOD)` which KiCad also leaves unexpanded without that variable.

## Remaining

- Schema migration of a project file from version 1 or 2 to 3 (`board.layer_presets` rewrite: `MigrateToV9Layers`, `MigrateToNamedRenderLayers`) and of the nested net settings (versions 0 to 5). No oracle exists to check the result, so they are not written.
- Filling default values for params that a file lacks (KiCad writes every param on save). Needs the full default table of `board_design_settings.cpp`; no oracle.
- Typed access for `component_class_settings`, `tuning_profiles`, `time_domain_parameters`, viewports and 3D viewports: kept as raw JSON through `ProjectFile::get`.
- `pngdata` legacy bitmaps read (test `a_legacy_pngdata_bitmap_reads_its_hex_bytes_and_writes_them_as_base64_data`). An `end` keyword without parentheses in drawing-sheet items: no corpus file uses it, so it returns an error.
- Font faces in drawing sheets are stored as the file names them. KiCad replaces a missing font by its default font; that belongs to the font module.

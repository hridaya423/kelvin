# g-scaf-eng: scaffold package for crates/engine

Package: `~/kelvin-build/gardening/tasks/scaffold.md` (engine part only). One commit per
top-level module of `crates/engine/src`. Batches by module, `cargo check -p kelvin-engine
--tests` after each batch on the PC, full verify at the end.

## Helper

`crates/engine/src/test_ref.rs`: `pub fn scratch(name: &str) -> PathBuf` exactly as the
package spec (pid + atomic counter, remove + create). Commit `557876385`.

## Rules applied

- Test code only. Plain local `fn scratch` deleted, calls rewritten to
  `crate::test_ref::scratch(...)` keeping the test's own name string.
- Decorated `fn scratch` that also writes fixture files or returns a file path / tuple /
  `(Cache, Scratch)` kept as a one-line delegate to `test_ref::scratch` (ax/tests,
  cache/tests, core/drawing_sheet/tests, core/embedded_sheets_tests, core/sch_wire/tests,
  core/tests, database/tests_odbc, geom/shape_file_io, import/ltspice/tests,
  pcb/model3d/x3d_tests, import/altium/tests_sch `private_dir`, vcs/tests `Temp::new`).
- Inline `temp_dir().join(...)` + create/remove became `test_ref::scratch(name)`; the
  now-redundant remove/create lines for that variable were dropped. File paths inside a
  scratch folder via `.join("<file>")`.
- Orphaned per-file counters (`COUNTER`/`NEXT`/`COUNT`/`COPIES`) and their atomic imports
  removed where the transform left them unused.

## Kept exceptions (temp_dir stays)

Production code (test scaffold never replaces it):

- `core/symbol_edit/files.rs` `lib_symbol_export_svg` staged export file
- `fab/ibom/geometry.rs` `plotted` ibom staging folder
- `import/common/embedded_files.rs` `temporary_file_name` temp fallback
- `offline.rs` `record_refusal` log (and its test reads that same log path)
- `parts/fetch.rs` `private_cache` fallback cache (its test asserts the exact prefix)
- `pcb/model3d/vrml/mod.rs` `load` temp base for gunzip output
- `project/embedded_sheet.rs` `materialize` shared `kelvin-embed/<hash>` cache
- `settings/settings_manager.rs` `calculate_user_settings_path` protected-settings fallback
- `sim/lib_mgr.rs` `embedded_library_path` shared `kelvin-embed` folder
- `vcs/diff/source.rs` `Scratch::new` production diff workspace
- `vcs/preferences.rs` `default_git_author` temp cwd
- `vcs/ssh.rs` `askpass_script` production askpass script

Tests that depend on the exact temp path:

- `pcb/model3d/stock_tests.rs` whole file: asserts `!dir.exists()` after a failed fetch,
  so its no-create `fn scratch` stays.
- `project/env_paths.rs` tests: temp dir is the value of `KICAD10_SYMBOL_DIR` and the base
  the assertions compare against.
- `core/embedded_sheets_tests.rs:57`: asserts the embedded path starts with the production
  shared `kelvin-embed` folder.
- `parts/fetch.rs` test above.
- Shared folder on purpose (helper and test compute the same `name + pid` folder):
  `core/sch_import_tests.rs` `project(name)` + `core/sch_table_cells_tests.rs`
  `a_covered_cell_that_holds_text_is_empty_in_the_saved_file_after_table_edit` reopens
  `project("sch-table-saved")` by recomputing its folder; `core/sch_text_tests.rs`
  helper `engine(name, ..)` + `a_template_field_that_the_symbol_lacks_..` opens the
  helper's `t.kicad_sch` by recomputing its folder. Both pairs keep `temp_dir()`.

Fixes found by the first full test run (commits `974283b56`, `54dd0b28b`, `2c4821bec`):

- geda `delete_library` on a missing folder must stay missing: the scratch folder is
  joined with `missing` so the path does not exist.
- cvpcb test: the dropped `create_dir_all(&dir)` was for the joined `L.pretty` folder;
  restored.

## Commits (base `14eb8c1c5`, 168 files, +308/-694 before the fixes above)

- `557876385` helper in test_ref (1 file, +9)
- `305674340` action (1, +1/-1), `35a5ab59a` ax (2, +2/-6), `98aba9cc1` cache (1, +1/-4),
  `5e850baaf` database (3, +4/-12), `ff6c9ca88` design_block (1, +6/-12),
  `a8743ac36` fab (2, +3/-6), `2a38b1a5b` geom (1, +1/-2), `179458196` http_lib (1, +4/-11),
  `e09159238` jobs (1, +5/-15), `8e4af6fdf` libeval (1, +2/-2), `72ed5b714` library (3, +4/-9),
  `8c04657f5` parts (3, +3/-7), `89d3e31d2` print (1, +1/-2), `7591643b1` remote_provider (2, +15/-27),
  `8a6cb4ec7` settings (2, +11/-19), `532a79c11` sim (3, +5/-14), `bf8bba231` vcs (3, +6/-18),
  `4d40e3188` root files atomic_file/command_line/fs_retry (3, +6/-14),
  `239f51e92` core (94, +131/-318), `5e7e2e857` import (11, +15/-41),
  `de0da9f59` pcb (14, +21/-48), `2b46966a8` project (6, +33/-61), `42f019042` sch (8, +19/-45)

## Numbers

- `temp_dir()` sites in `crates/engine/src`: 248 before, 24 after (12 production +
  helper itself + 11 kept test sites above, counting the shared-folder pairs).
  Local `fn scratch*` definitions: 28 before, 11 after (10 decorated delegates +
  stock_tests keep; the one helper in test_ref excluded).
- Test count (`cargo test -p kelvin-engine -- --list | grep -c ': test$'`): 3472 before, 3472 after.
- Verify on PC: `cargo check -p kelvin-engine --tests` ok; `cargo check --workspace
  --all-targets` ok; `cargo xtask comments` 0 forbidden.
- Full lib run 1 (before fixes): 3299 passed, 5 failed (the 4 fixed above + fuzz timing).
  The 4 fixed tests and fuzz pass alone. Lib run 2 (after fixes): 3304 passed, 0 failed,
  30 ignored; `parts::stock::tests::stacked_and_derived_stock_pins_are_found_by_number` ok.
- Lib run 3: 3303 passed, 1 failed (`fab::house_rules::copper_near_the_board_edge_..`:
  `remove_dir_all` InvalidFilename while its engine is still open, a load flake in the
  pre-existing shape; passes alone 3 times). No temp-folder test failed in runs 2-3;
  `stacked_and_derived_stock_pins_are_found_by_number` ok in both.
- Gates: `cargo xtask roundtrip` byte-identical 767, legacy 351, failed 1 (the known
  fakeboard) — equal to base. `cargo xtask netlist-compare` 0 different in all formats —
  equal to base.
- Final head after the three fix commits and this file: see `git log` on
  `t3/garden-scaffold-engine-tests` (base `14eb8c1c5`). `core/design.rs` untouched
  (g-eng4 splits it in parallel).

- Review fixes (orchestrator): `core/vcs_tests.rs` `missing_source` back to its fixed path (one URL per test, so the credential asserts bind again); five unused `PathBuf` imports removed; `scratch(&format!("settings-{}", "x"))` written as `scratch("settings-x")`.

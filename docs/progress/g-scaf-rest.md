# g-scaf-rest: scaffold package (one scratch helper per crate)

Branch `t3/g-scaf-rest` from v02 (14eb8c1c5). Test code only; no production function touched
(g-rest4 merges production helpers in render/api in parallel).

## Helpers added (one per crate, package text verbatim)

- app: `crate::test_ref::scratch` + `crate::test_ref::copy_dir` (engine copy_dir body), both `#[cfg(test)]` in `crates/app/src/test_ref.rs`. The atexit sweep in `remove_copies` (cfg(test) block) now also matches `kelvin-...-{pid}-...` names so scratch folders are cleaned up.
- ax: `crate::ax::tests::scratch` in `crates/ax/src/ax/tests.rs` (the file with most test helpers); `mod tests` in `ax/mod.rs` bumped to `pub(crate)` (cfg(test) only).
- cli: `crate::replay::scratch` in `crates/cli/src/replay.rs` (`#[cfg(test)] mod replay`, already holds the crate's one `copy_tree`, kept as is).
- plugins: `crate::testing::scratch` (`#[cfg(test)]` item in `crates/plugins/src/testing.rs`; the module's production items unchanged).
- api: `crate::tests::scratch` (`pub(crate)`) in `crates/api/src/tests.rs`, next to the existing `copy_dir` (kept body).
- render: `crate::model3d::synth::tests::scratch` in `crates/render/src/model3d/synth/tests.rs` (most test helpers); `mod tests` in `synth/mod.rs` bumped to `pub(crate)` (cfg(test) only).
- xtask: existing `crate::oracle_run::fakes::scratch` is the one helper; the duplicate in `crates/xtask` `pcb.rs` tests mod deleted, its 2 callers (fp_edit, pcb_edit) moved to fakes.

## Decisions

- Helper body everywhere is the package's verbatim snippet. In app/sdk crates the static counter type is spelled fully qualified so no import changes were needed.
- Redundant `remove_dir_all` + `create_dir_all` pairs right after a scratch binding were dropped (scratch already creates a fresh unique folder). Pairs after a chained `.join(...)` were kept.
- Sites whose bound variable is a file became `scratch(name).join("<file>")`.
- app non-creating local scratches (adapter, appearance, plugin_directory) deleted; callers now get a created folder. Two call sites that write a file at the returned path (plugin_directory "blocked", leaving "leaving-export", datasheet interactive "{name}.txt") became `scratch(...).join(...)`.

## Kept exceptions (own temp_dir code stays, with reason)

Production code (not test code): all `scenes.rs` scene functions and scene staging in app (sim_model_dialog, preferences/scenes, start_wizard/scenes, scene_table, agentbar/scenes, plugins/scenes, workspace/scenes, support::scene, embedded_files scenes, vcs scenes, database_settings scenes, shell/export failed scene, shell/mod.rs scene-repeat-layout, project_manager template-recent scene arm, tools/mod.rs image_properties_scene, symbol_editor export-view scene arm, dialogs/sch sample_project fns called by scenes, tools/point_edit gradient_png called by a scene, gerbview own_files, shell/plot Snapshot, shell/datasheet embedded_file, shell/scene_dir SceneDir, interactive_bench is cfg(test) so migrated); ax jobset_run temp dir, ax plugin png defaults; plugins python cache_base/cache prefix (production fns); api nng default_socket_path; render pcb3d Staging.

xtask gate/bench command functions are the tool's production code and stay (bench, bench_app, route_bench work folder, sch/pcb open-save, cache_compare, sync, package check, frame_times, sim ibis work, kipy TMP, main log/scratch/copies, settings_migrate, generators work, oracle_run folder/log, zones_attack scratch (production command), api/common_script scratch (gate helper: no dir creation, TMP-based), pcb.rs tests script folder `kelvin-gate-test-scripts` (shared on purpose, ONE_WRITER lock)).

Test code kept as-is:
- app viewer3d/studio `fresh_folder`: tests assert `!folder.exists()` after a cancelled turntable; scratch() would create the folder.
- app menu_reach_tests kelvin-reach.json / kelvin-context.json: #[ignore] dump tests whose known temp path is the deliverable (xtask/src/context_reach_md.py consumes kelvin-context.json).
- app plot_tests bare `read_dir(temp_dir())` scan and manager_tests `starts_with(temp_dir())` assert: not folder creation.
- app test_ref internals (copies_of_this_process, cleanup scan): the mechanism itself.
- Integration tests (package rule): app tests/first_picture.rs, tests/plugin_watch.rs (no shared mod common); cli tests/mcp.rs; api tests/plugin_python.rs (own scratch + offline LOG_NAME read at temp root); render tests/shader_cache.rs.
- render synth/tests bare `temp_dir()` as ModelCache base: no folder is created there and the cache reads/writes share that base.
- cli replay `copy_tree` body kept (the crate's one test copy; differs from engine's only in not skipping `~*`/`*.lck`).

- app `shell/mod.rs`: `#[cfg(test)]` added to `mod symbol_viewer_tests;` (the one test module declared without it; its helpers are private to the file). Without it the non-test bin build cannot see the cfg(test) helper.
- app `gerbview/tests.rs` plot-folder test: reverted to its own `temp_dir().join(format!("kelvin-gerber-scene-{}", pid))`. The folder path is shared with production `open_plotted_board_in_gerber_viewer` by design and the test asserts that exact folder is gone after the state drops (first full run failed; exact-path exception).
- app `simulator_tests::missing_library`: reverted to `temp_dir().join("kelvin-no-such-ngspice.dll")`. The test calls it twice and compares the two strings; a fresh scratch folder per call makes them differ (exact-path exception).
- app `theme/frame_touch_budget.txt`: two counts lowered (remote_panel/interactive.rs file 6->5, vcs/tests_dialogs.rs file 12->10) as the budget test demands when counts go down.

## Numbers

- temp_dir() occurrences before (14eb8c1c5) -> after (HEAD): app 213 -> 42, ax 16 -> 4, cli 4 -> 3, plugins 11 -> 6, api 10 -> 4, render 10 -> 4, xtask 39 -> 24. After counts include each crate's one helper plus the kept exceptions above.
- fn scratch definitions: app 13 -> 1 (+ scratch_settings kept as a builder on top of scratch), ax 1 -> 1 (moved to ax/tests.rs), cli 0 -> 1, plugins 2 -> 1, api 2 -> 1 in src (integration tests/plugin_python.rs keeps its own), render 0 -> 1, xtask 4 -> 3 (fakes + production common_script/zones_attack stay).
- copy_dir/copy_tree test copies: app 4 -> 1 (test_ref::copy_dir, engine body); api 1 -> 1 (unchanged, now beside scratch); cli 1 -> 1 (unchanged); xtask production copies untouched.
- Test list counts (`cargo test -p <crate> -- --list | grep -c ': test$'`) before -> after: kelvin-app 1587 -> 1587, kelvin-ax 84 -> 84, kelvin-cli 55 -> 55, kelvin-plugins (baseline line lost in log; #[test] grep count 111 at base and at HEAD, diff has zero #[test] line changes) -> 109, kelvin-api 27 -> 27, kelvin-render 152 -> 152, xtask 52 -> 52.

## Commits (one per crate)

- 0370c73f8 garden scaffold plugins: one scratch helper in testing (5 files, +41/-50)
- db8cc4655 garden scaffold api: one scratch helper in tests (3 files, +17/-27)
- 0922db85a garden scaffold render: one scratch helper in synth tests (5 files, +16/-17)
- d9157b23c garden scaffold cli: one scratch helper in replay (2 files, +10/-4)
- 5156f2dd7 garden scaffold ax: one scratch helper in ax tests (9 files, +26/-45)
- ed8440c3f garden scaffold app: one scratch helper in test_ref (104 files, +237/-533)
- fbaeca0a7 garden scaffold xtask: one scratch helper in oracle fakes (17 files, +21/-38)

## Verify (PC, lane g-scaf-rest, disk 28 GB free at build start)

- `cargo check -p <crate> --tests` per crate: pass (one fix: render synth helper return type qualified).
- `cargo check --workspace --all-targets`: pass (after the symbol_viewer_tests cfg(test) fix).
- Full suites: kelvin-plugins/api/render/cli/ax/xtask in one run: all ok (EXIT=0; plugins 109 passed, render 149+1, xtask 52, ax 84, cli 47+4, api 21+5). kelvin-app: 1506 passed, 4 failed on first run (gerbview exact-path, simulator exact-path, theme budget — all fixed and rerun alone: pass; autoroute esc timing test failed under load and passes alone, per scaffold.md).
- `cargo xtask comments`: 0 forbidden.
- Engine lib tests twice more (scaffold.md verify): run 1 `3304 passed; 0 failed; 30 ignored` (1200 s), run 2 `3304 passed; 0 failed; 30 ignored` (1177 s). `parts::stock::tests::stacked_and_derived_stock_pins_are_found_by_number` passed in both runs; no temp-folder test failed in either run.
- No mutation step (package: no test changes what it checks).

- Review fix (orchestrator): `shell/tools/board_pick_tests.rs` keeps `temp_dir()/board_pick_record.txt`, the fixed path a developer copies over the committed record to re-record (exception, like gerbview and simulator). Unused `static COPIES` in `focus_tests.rs` deleted.

# Lane slop-b (gardening, package slop-ab lane B)

Base: v02 at `10e46f52c`. Branch `t3/slop-b`. Package: `~/kelvin-build/gardening/tasks/slop-ab.md` lane B items 1-4. Six test-cut lanes run beside this lane and touch only test code; this lane touches tests only where item 1 or 2 names them (two silencer sites in test files, one new API test, one extended gerber test).

## Item 2: API drops a bad library `origin` argument

`crates/api/src/pcb/query_library.rs`, `format`: a non-empty `origin` that does not parse now returns `bad_request("the origin footprint does not parse: {error}")`, as the other arguments of the file do. New test `a_bad_origin_argument_is_a_bad_request` sends origin `not a footprint` and pins status `AsBadRequest` and the message prefix. Mutation: restoring `.ok()` on the parse makes the test fail (the format succeeds); restored after seeing the failure. (Run recorded in the lane report.)

## Item 3: gerber gate hides KiCad's error text

`xtask/src/gerber_export.rs`, `kicad_oracle`: stdout and stderr are captured to sibling files (as `oracle_run::store_run` does), removed after the run, and the last three non-empty lines are appended to the failure after "while it wrote {what}:". With no output the failure text is unchanged. The existing gate test was extended with a noisy oracle run (exit 3, `oracle-text` on stderr) and pins that the text reaches the failure. Mutation: dropping the tail from the failure makes the extended test fail; restored after seeing it.

## Item 4: test hooks in product code

- `crates/engine/src/router/router_tool.rs` `world_digest`: now `#[cfg(test)]`. Grep over `crates/` and `xtask/`: callers are `route_world_digests` (already `#[cfg(test)]` in `engine_route.rs`) and engine tests only.
- `crates/engine/src/core/engine_route.rs` `route_world_digests`: already `#[cfg(test)]` on the base. No change.
- `crates/app/src/shell/tools/mod.rs` `delete_at_for_tests` re-export: already `#[cfg(test)]` on the base. No change.
- Sweep for more `_for_test` / `_for_tests` outside `#[cfg(test)]` (`grep -rn "fn .*_for_test"` over `crates/`): `finish_autosave_for_test` (`autosave.rs`), `save_in_background_for_test` and `open_for_test` (`shell/mod.rs`), `finish_zone_fill_for_test` (`shell/zone_fill.rs`), `set_footprint_autozoom_for_test` (`footprint_editor/mod.rs`), `set_for_test` (`setup/zone_defaults.rs`) are all already `#[cfg(test)]`. No other item found.

## Item 1: silenced errors (64 sites in `xtask/checks/swallow.txt` at the base)

Fixed (22 sites removed from the list; list now totals 42):

- Bare silencers deleted, the binding kept used or renamed with a leading underscore: `board_statistics/view.rs` (`line_key`), `fields_table/export_view.rs` (`preview_key`), `fields_table/view.rs` (`grid`), `footprint_viewer/view.rs` (`focus_after`), `shell/chooser_columns.rs` (`menu`), `shell/net_navigator_tests.rs` (test), `vcs/tests.rs` (test).
- Bare silencers deleted with their dead store: `engine/src/core/ar_matrix.rs` (`dy` after rotation was never read), `engine/src/import/kicad_legacy/board.rs` (via end point unused in that branch, used by the track branch), `engine/src/sim/serializer.rs` (redundant `let _ = start`), `engine/src/pcb/export/gendrill_writer_base.rs` (outer `total` of the drill report match was never read; the match is now a statement).
- `engine/src/properties/acc_board.rs`: deleted the never-called `attribute(name, flag) -> None` stub and its `let _ = attribute;` keeper line. Grep on the base: no caller of `attribute(` besides the definition.
- Thread spawns now report: `shell/ghost_diff.rs` (spawn failure sets `Drc::Unavailable` instead of checking for ever), `shell/attach/wire.rs` (eprintln naming `kelvin mcp --attach`, listener continues), `shell/agentbar/run.rs` (`spawn_reader` returns `io::Result`; the prompt thread and both readers propagate after killing the child; the caller already shows "{agent} did not start: {error}. Check {program}.").
- Writes now report: `engine/src/vcs/local_history.rs` (history init returns `false` when `.gitignore` or `README.txt` cannot be written, the channel the function already uses), `engine/src/kprobe.rs` line 311 (a failed `KPROBE_OUT` write prints the failure instead of "report written"), `xtask/src/barcode.rs` case board write (`.expect`, as the directory create above it), `xtask/src/frame_times.rs` log write (returned as `cannot write {log}: {error}`).

Kept, with the reason now in `xtask/checks/swallow.txt` (42 sites):

- Scenes: `project_manager/jobset.rs` (2), `project_manager/mod.rs` scene files (1), `shell/mod.rs` multichannel scene copy (1), `shell/tools/draw_import.rs` scene writes (1).
- Best-effort cache and previews: `canvas/picture.rs` (first-picture cache store; nothing waits on it), `project/pcm.rs` (3, PCM cache files), `parts/fetch.rs` silencer (private cache directory), `project_manager/welcome.rs` and `start_wizard/pictures.rs` (decorative previews; a missing one stays a placeholder).
- Self-recovering or already reported: `core/route_steps.rs` (2, a failed spawn drops the tool on the calling thread), `pcb/zone_fill/memo.rs` (idle cleanup thread, nothing waits), `project/embedded_sheet.rs` (the `is_file` check after the write turns failure into `None`), `jobs/project_files.rs` (default `.kicad_prl`; retried next job, no result depends on it), `kprobe.rs` (2, diagnostic trigger reports).
- xtask gate dumps and records (the gate result never depends on the dump): `barcode.rs` (2 region dumps), `connectivity.rs` and `zones.rs` (`.fail` record, the failure is returned), `import_compare.rs` (4 diff dumps), `import_misc.rs` (1 kept svg copy), `pcb.rs` (2), `pcb_edit.rs` (4: 2 diff dumps, 2 scratch copies whose failure fails the open below and is tallied), `properties_sweep.rs` (2), `specctra.rs` (1), `text_vars.rs` (1), `weird.rs` (2), `zones_attack.rs` (2 harness scratch/state files).

Deviations added under "Lane gardening (v0.2)" in `docs/deviations.md`: one for background threads that do not start (ghost diff, agent bar, attach), one for the probe report write. The history-init, barcode and frame_times fixes use existing error channels or gate output and add no product message.

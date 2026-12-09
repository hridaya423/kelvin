# g-rest1 gardening lane

Branch `t3/g-rest1` from v02 `b83877a0d`. Packages: Prest-01, Prest-02, Prest-03, then rulings O7, O9, O8, O4, O5. One commit each: `garden <package>: <what changed>`.

## Decisions

- O8 fix lives in ax (`jobset_run::run` checks the project file exists before `load_project`), not in engine: engine `load_project` writes the `.kicad_prl` before its `is_file` check, and this lane must not touch `crates/engine`. Recorded here per brief.
- O5 user line: `eprintln!` in `trust_in`. The pub `trust()` signature cannot change (app calls it; app is out of scope), so stderr is the only channel both callers (ax CLI, app) reach.
- O7 api `schema_file()` (two copies: `crates/api/src/plugin/tests.rs`, `crates/api/tests/plugin_python.rs`): switch from `KELVIN_KICAD_REF` with a hardcoded default to `KELVIN_REF` with `expect`, matching `.cargo/config.toml` and the rest of the tree. Tests only.
- Render `paint/mod.rs` KELVIN_REF silent return: outside the O7 crate list in the task (ax, cli, plugins, api); left, noted here.

## Baseline (base `b83877a0d`, PC, recounted at the base commit)

kelvin-ax 85, kelvin-cli 61, kelvin-plugins 109, kelvin-render 158, kelvin-api 26.
(An earlier background delivery reported ax 338 / cli 82 / plugins 84 / render 360 / api 144; that run raced another pc-sh user of this lane checkout. Discarded; the recount at the base commit is the baseline.)

## Gate numbers (PC)

- `cargo xtask render3d-compare` (Prest-03): 6 pictures within 2 % coverage, largest colour difference 3.0, 0 failed; one-process-per-board pass: 60 pictures, 60 within 2 %, largest 3.0, 0 failed.
- `cargo check --workspace --all-targets`: exit 0, no errors (PC, lane head).
- `cargo xtask cli-jobs-compare jobset` at lane head: 80 cases, 61 equal, 2 order-only, 17 different (10 `missing-*.kicad_prl` only-KiCad from the O8 deviation + 7 `out/cad/*.cad` PART diffs). At base `b83877a0d` (kelvin rebuilt beside xtask first — the gate runs the kelvin.exe beside the xtask binary, so a stale lane-head binary otherwise leaks into a base run): 71 equal, 2 order-only, 7 different, the same 7 cad diffs. Delta is exactly the O8 deviation.
- `cargo xtask cli-jobs-compare "pcb render"` at lane head: 13 cases, 13 equal, 0 different.
- roundtrip / netlist-compare / erc-compare / DRC oracle: not run — no engine file touched; ax changes are test-only plus the O8 missing-project guard and the trace_picture wrapper removal, both covered by the ax/cli suites above and the two filtered cli-jobs gates. Marked unverified for the full-corpus gates.

## Prest-01 — `b4214256a` (27 insertions, 152 deletions, 8 files)

Files: `crates/ax/src/{codemode.rs, do_tool.rs, ax/tests.rs, cli/pcb_render.rs}`, `crates/cli/src/{replay.rs, session.rs}`, `crates/plugins/src/sandbox.rs`, `docs/ax/bench-replay.sh`.
Tests: ax 85→84, cli 61→55, plugins 109→108. Verify: `cargo test -p kelvin-ax -p kelvin-cli -p kelvin-plugins` all pass on PC (cli bin 47 passed + 4 ignored t02/t05/t11/t12, mcp 4).
Mutations (each seen FAIL, restored): do_tool.rs:102 plugin object check → default; replay footprint script name → C_Disc_MISSING (panic at new board assert); fab house 'nope'; do_tool.rs:290 plan preview false (panic at new byte assert_eq); replay summary U2:99 (panic at new error assert); codemode INSTRUCTIONS lengthened (panic at session.rs:393 budget assert).
Skipped: none.

## Prest-02 — `07361d6e0` (930 insertions, 1166 deletions, 9 files; net −236 lines plus 923-line pure move)

Files: `crates/render/src/{headless.rs, headless/tests.rs (new), renderer/channels_truth.rs, diff/mod.rs, pcb/mod.rs, pcb/weird_tests.rs, model3d/gpu.rs}`, deleted `diff/switch_timing.rs`, `pcb/occupancy_tests.rs`.
Tests: render 158→153 (`--list` at this commit, observed).
Arc test strengthened differently from the package text: `scene.bounds()` for this fixture is the full-circle bound saturated at i32 (shape_bounds Arc arm), and hit-query near the arc is empty for the same reason (probed on PC). The test now asserts bounds().is_some(), the Track(0) item has painted handles, and item_of round-trips. Mutation: gal.rs stroke_arc radius<1e9 skip → FAIL at bounds assert, restored.
Move note: one `include_str!` path in the moved tests gained `../` (color_preview_board.kicad_pcb).

## Prest-03 — `499228c85` (9 insertions, 151 deletions, 11 files)

Files: raytracing `bbox_2d, bbox_3d, ray, container_2d, shapes_2d, fastmath, scene, shapes_3d/plane, shapes_3d/triangle`, `render_3d_opengl.rs`, `sch/pins.rs`.
Tests: render 153→152 (sphere test deleted; bbox_2d ray test renamed to a_ray_segment_reports_whether_it_reaches_the_box; fastmath test renamed dropping the LCG restatement).
Extras beyond package text: private `classify` in shapes_2d.rs deleted with its only caller; `IntersectionResult` enum kept (pub, unnamed in package); unused `Mat4` import in bbox_3d.rs and `IntersectionResult` import in container_2d.rs removed. Colour test rewritten to set_vertex_colors([1,0,0],[0,1,0],[0,0,1]) — pack_color gives the identical packed values as the three rgba literals, expected blend unchanged.
Verify: combined tree (Prest-02+03) `cargo test -p kelvin-render` on PC: lib 149 passed, 0 failed, 2 ignored (+1 passed other binary), exit 0. Prest-02's own tree counted 153 via --list; its suite-green evidence is the combined run (disjoint files) plus the arc test alone green/red under mutation. Correction to an earlier session message that said "150 passed": the combined lib result is 149 passed (150th is the deleted sphere test, present at Prest-02).
Gate: `cargo xtask render3d-compare` running.

## O7 — `77e32ac47` (65 insertions, 65 deletions, 4 files)

`Replay::on` returns `Replay` (no Option): missing KELVIN_REF is an `expect` naming KELVIN_REF; 45 call sites + 1 tuple destructure converted; `pic()` likewise. `crates/cli/tests/mcp.rs` (2 sites) and both api `schema_file()` copies (`crates/api/src/plugin/tests.rs`, `crates/api/tests/plugin_python.rs`, which used KELVIN_KICAD_REF with a hardcoded D:/ default) now expect KELVIN_REF.
Verify on PC: `cargo test -p kelvin-cli -p kelvin-api` green (cli bin 47 passed + 4 ignored, mcp 4, api lib 20, api other 5 + 1 ignored). Direct binary runs with `env -u KELVIN_REF`: cli replay test and api `a_scan_loads_what_kicad_loads` both FAILED printing `KELVIN_REF is set (see .cargo/config.toml): NotPresent`.

## O9 — `2c0a926fa` (1 insertion, 1 deletion)

Warm-check test: `< 5 ms` assert replaced by `warm.as_u64().is_some()` (the check still reports took_ms). Plugins suite green on PC (109 passed, with O5 in tree).

## O8 — `2c1b4d602` (6 insertions, 2 deletions)

Reproduced pre-fix on PC: `kelvin jobset run -f none.kicad_jobset no-such-project.kicad_pro` → exit 3 and `no-such-project.kicad_prl` (2302 B) written. Root cause: engine `load_project` calls `write_local_settings` before its `is_file` check (engine untouched by this lane). Fix in ax `jobset_run::run`: existence check before `load_project`. Post-fix binary run: exit 3, directory empty. Test renamed `a_jobset_of_a_missing_project_is_refused_and_writes_no_local_settings` asserts no file; with fix stashed it FAILED at the new assert; restored, ax suite green (84 passed).

## O4 — no code change (ruling's condition does not hold)

KiCad (`C:/kelvin-build/kcli jobset run`, scratch copies of pic_programmer.kicad_pro, `timeout 60`, user-files-check clean after every run) never fails on an unreadable jobset:
- missing file: exit 0, stdout and stderr empty.
- valid JSON `{}` / `[]` / `{"jobs":[],"outputs":[]}`: exit 0, silent.
- malformed entry `{"jobs":[{"bad":1}],"outputs":[]}`: exit 0, silent, file kept.
- unparseable content (`not json{`, garbage, 0-byte file), relative path: exit 0, stdout empty, stderr one wx line `HH:MM:SS: Error: Directory '' couldn't be created (error 3: The system cannot find the path specified.)`, file kept.
- unparseable content, path with a directory (absolute or `sub/...`): exit 0, silent, and the broken jobset file is DELETED (KiCad JSON_SETTINGS legacy-migration save + cleanup removes it; source: common/settings/json_settings.cpp LoadFromFile/migrateFromLegacy, kicad/cli/command_jobset_run.cpp ignores LoadFromFile's false result).
Kelvin today: empty jobset, silent, exit 0, file kept — matches KiCad's exit code and job execution in all variants. The two differences are the accidental wx stderr line and KiCad's file deletion (user-data loss; deliberately not reproduced). No test added (nothing to revert). The deletion mechanism is the one the userdata lane already entered in docs/deviations.md ("A settings file that does not parse is kept before it is written over", same JSON_SETTINGS::LoadFromFile); Kelvin's jobset load keeps the file, as its settings load now does. No new entry for O4.

## O5 — `d0ec4c74c` (95 insertions, 3 deletions, 1 file)

`read_list` splits clean/missing from damaged (unparseable file or entry, or read error other than NotFound). Before a trust write replaces a damaged list, the old bytes are kept aside as `<file>.unreadable-<YYYY-MM-DD>` (date from `kelvin_engine::vcs::format_iso_combined`; same damage reuses the same aside, different damage walks `-1`, `-2`...), then one stderr line: `the trust list <file> was unreadable; Kelvin kept it as <aside>`. Trust stays empty for a damaged list (safe), valid entries of a partially damaged list are kept. Aside failure refuses the write (`cannot save the trust list`) instead of clobbering. KiCad has no trust list, so no deviations.md entry.
Verify: plugins suite green (109 passed). Mutation: `if damaged && false` → new test `an_unreadable_trust_list_is_kept_aside_before_it_is_replaced` FAILED at the aside-count assert; restored. (Session note: a `git checkout` during the mutation briefly discarded the uncommitted O5 edits; they were re-applied identically, re-verified green, then committed.)

## Final counts (PC --list at lane head)

kelvin-ax 84 (base 85), kelvin-cli 61→55, kelvin-plugins 109 (base 109: Prest-01 −1, O5 +1), kelvin-render 152 (base 158: Prest-02 −5, Prest-03 −1), kelvin-api 26 (base 26).
Commits: Prest-01 `b4214256a`, Prest-02 `07361d6e0`, Prest-03 `499228c85`, O7 `77e32ac47`, O9 `2c0a926fa`, O8 `2c1b4d602`, O5 `d0ec4c74c`, O8 deviations entry (own commit), this progress file.
O4: no commit (no code change; see O4 section).

## Items

Done. Report to orchestrator.

## Review round 2 (2026-12-09, after Sonnet review)

1. O8 reverted (`98040aebd`, `46f4fb498`): KiCad writes the `.kicad_prl` itself, so Kelvin keeps KiCad's behaviour; the test keeps its cleanup line and its original name.
2. O9 (`cfd91d319`): deterministic engine test `a_preview_that_takes_the_revision_back_replaces_the_newer_built_scene` beside the State test (`state.store` 8 then 7, `built_revision() == Some(7)`); plugin warm test deleted. Mutation: the 649f88d57 guard restored in `State::store` → new test FAILED at the revision assert, restored.
3. Warnings (`68fac5064`): ray.rs `dot`/`sub` imports, sandbox `Ran.took` field (+ its `started`), `IntersectionResult` enum deleted. Workspace check exit 0; none of the three warnings in the log.
4. Parity (`51f044145`): 11-dialogs.md 3D-opengl row now says the counts test was removed 2026-12-09 and rests on the judged `3d-aa-2x`/`3d-aa-8x` snapshots.
5. O7 render (`9d34a5004`): patch.rs `pic_programmer` and dangling.rs `corpus` expect KELVIN_REF (assert on the demo path too); both tests FAILED naming KELVIN_REF in direct-binary runs without the env, pass in the suite.
6. Api (`307919d28`): `manager()` returns `PluginManager`; five dead `else { return }` sites removed.
7. O5 assert (`fac455968`): `a_trust_list_with_one_bad_entry_is_unreadable_and_kept_aside`. Mutation: entry-error arm no longer sets `damaged` → FAILED at the aside assert, restored.
Verify (PC; builds started only at ≥25 GB free on C:, 37–49 GB during the runs): workspace check exit 0; `cargo test -p kelvin-engine --lib ax::` 118 passed; plugins 109, render 149+1, api 20+5, cli 47+4 passed; `cargo xtask comments` 0 forbidden; `cli-jobs-compare jobset` (kelvin rebuilt beside xtask first) back to base: 71 equal, 2 order-only, 7 different, no prl diffs. Build dir `C:/kelvin-build/target-v02-g-rest1` (13 GB) deleted at the end; 62 GB free on C: after.

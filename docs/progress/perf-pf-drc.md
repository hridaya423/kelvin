# Lane pf-drc: region DRC after one edit and the full DRC phase

Brief: `docs/briefs/perf-lanes.md`. Builds and runs on the PC through `~/kelvin-build/pc-sh pf-drc` (engine and xtask only).

## Tooling added (commit 1)

- `pcb/drc/phase.rs`: `phase(name)` prints `phase <name>: <ms>` under `KELVIN_DRC_TRACE` (the existing trace switch), nothing otherwise.
- Phases in `ax/scene.rs` (`Scene::build`, `Scene::updated`), `core/checks.rs` (`ScopedDrc::run`) and `pcb/drc/run.rs` (cache generation).
- `ax/tests/profile.rs`: ignored test `a_profile_of_one_edit`. `KELVIN_PROFILE_BOARD=<demo dir>:<stem>`, `KELVIN_PROFILE_STEPS=n`; it builds a full scene, then moves a middle track n times and times `scene_input` and `Scene::of` for each. Run: `KELVIN_DRC_TRACE=1 cargo test --profile perf -p kelvin-engine --lib -- --ignored --nocapture --test-threads=1 a_profile_of_one_edit`.

## Profile, jetson, one track moved 0.1 mm (RAYON_NUM_THREADS=1, loaded PC, indicative; ms)

| Step | ms |
| --- | ---: |
| `scene_input` (board clone, `DrcInput::new`, `BoardItems` map of every item rebuilt per revision) | 87 |
| `build: scoped` (drawing sheet, design settings, library table) | 16 |
| `build: diff` (`changes`: hash maps over all 25k tracks, twice, plus `shares_a_uuid`) | 55 |
| `updated: carry connectivity` (`pcb_carry::plan` hash maps over every list) | 38 |
| whole pass: load and connectivity | 20 to 35 |
| whole pass: `find_isolated_islands` (run though StarvedThermal is skipped) | 15 |
| whole pass: `narrow` (`names.track_boxes` rebuilt for 25k tracks per edit) | 50 to 60 |
| whole pass: expr board (courtyards of 1,125 footprints, classes, layer choices) and rules | 44 to 51 |
| whole pass: tests | 100 (silk and mask skipped), 150 to 800 otherwise |
| whole pass: `ReportContext::new` (a map of every item) | 80 to 95 |
| whole pass: collect | 12 |
| `splice and sub board` | 13 to 16 |
| local pass: load and connectivity | 6 to 19 |
| local pass: expr board and rules | 11 to 14 |
| local pass: tests (copper_clearance 140 to 230, disallow 80, edge_clearance 60) | 160 to 390 |
| total `Scene::of` | 830 to 1400 |

Full scene of jetson on one thread: 20.5 s (copper_clearance 12.4 s, connection_width 2.1 s, disallow 1.2 s, silk 1.2 s, edge 0.9 s).
CM5, default threads: updated scene 245 to 270 ms (whole pass 150 to 180, local pass 54 to 107).

## Leads: verdicts so far

| Lead | Verdict |
| --- | --- |
| whole-board diff with hash maps (`paired`, `shares_a_uuid`) | confirmed, 55 ms |
| `carry_connectivity` plan maps | confirmed, 38 ms |
| `ReportContext::new` item map | confirmed, 80 to 95 ms |
| `find_isolated_islands` although skipped | confirmed, 15 ms |
| `names.track_boxes` rebuild per edit | confirmed, inside `narrow` 50 to 60 ms |
| courtyards built for every footprint per run | confirmed, in expr board 44 to 51 ms |
| `BoardItems` per revision | confirmed, in `scene_input` 87 ms |
| error-limit guard `within_limit` | dead for scenes (`report_every_error`), to remove with a test first |

## Findings done (after numbers, jetson, one track moved, loaded PC, indicative)

| Commit | Change | Before | After |
| --- | --- | --- | --- |
| `659a9d635` | `ReportContext` builds its uuid map only on demand; the scene resolves marker uuids by scans on the board (`ax/sought.rs`) instead of a `BoardItems` map of every item per revision; `changes` and the connectivity carry align the lists by index (no hash maps) when the base's uuids are known unique; `shares_a_uuid` with a small array | `scene_input` 87 ms, diff 55 ms, carry 38 ms, `ReportContext::new` 80 to 95 ms (1 thread) | input 1.1 ms, diff 8.7 ms, carry 9 ms, report context 0 ms (default threads); 1 thread: diff 12, carry 17 |
| `f844c1401` | box tables (parts, wholes, tracks) carried from the base scene and patched at the changed indices, seeded into `Names` | `narrow` 50 to 60 ms (1 thread) | `narrow` 5 ms (1 thread) |
| `03e9f20ca` | one scan resolves all uuids of a pass (`Sought::prime`, `ReportContext::prime`) | collect 45 ms in the local pass (24 scans) | collect 6 ms |

Scene totals: `Scene::of` for a track move on jetson 830 to 1400 ms (1 thread) became 410 ms (1 thread); default threads 157 to 228 ms on the loaded PC. Full scene 754 ms (default threads). Gate: `cargo test --profile perf -p kelvin-engine --lib -- ax:: core::checks drc::describe drc::report`: 78 passed, 0 failed, 3 ignored (the seeded walks, the all-checks walk and the one-via test included).

## Remaining profile (default threads, ms)

scoped 6 to 10, diff 9 to 11, carry 8 to 9, whole pass 46 (silk and mask skipped) to 160 (run), splice 7 to 9, local pass 36 to 78 (copper_clearance, edge_clearance and disallow are flat floors of 20 to 60 ms each on one thread).

## Status

Work goes on in the order: silk and mask in the whole pass, local pass floors (edge tree and outline, disallow rules per item, copper zones), `scoped()` and the diff, then the full DRC phase (rule machine, courtyards, keepouts, ratsnest), then the guards (`within_limit`, `silk_pending`, renetted ids) and the two requests of lane pf-ax (published touched box of a `Diff`, `zone.fill` modified footprints, `find` angle and side, `check` ids).

## Tried and reverted

- Silk and mask checks in the local pass (sub-board) instead of the whole pass: the property test (`a_chain_of_edits_with_every_check_reporting...`, pic_programmer edit 11, turn a footprint) found a `silk_overlap` marker at a different position (y 74449190 against 75687285, same two items). The position that the silk check reports depends on the traversal order of the R-tree over all items, and a sub-board holds a different tree. The silk pass stays whole-board (with its carry); its cost must come down inside the provider.

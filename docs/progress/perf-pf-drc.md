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

## Which providers are local (first table of the 1000x order of 2026-12-06)

Local means: the markers of a changed item depend only on that item and the items within a fixed reach of it (the largest clearance of the board, or the item's own rules), so a maintained result can drop the markers of the changed items and test only those items against their neighbours. The middle column says what in the provider is not local; the last says what the scene does today. Read from the providers of `pcb/drc/registry.rs`; the equality gate decides every row that is marked "exact only with".

| Provider (codes) | Local? | What is not local | Scene today |
| --- | --- | --- | --- |
| annular_width, hole_size, via_diameter, track_width, track_segment_length, text_dims, text_mirroring | per item, no neighbour | the rules that read the item (a condition may read other items: then the reach of the rule) | local pass, sub board |
| track_angle | per joint | the tracks that meet at a vertex | local pass |
| footprint_checks, library_parity | per footprint | library parity reads the library table once per run | local pass (library parity is in `REGION_SKIPS`) |
| copper_clearance, physical_clearance, hole_to_hole | per pair within the largest clearance | the order in which the R-tree yields pairs decides which item reports and where; the largest clearance is a whole-board number (carried since `ScopedDrc::run`'s `board_max_clearances`) | local pass; flat 10 to 70 ms |
| edge_clearance | per item against the edge items within its clearance | the outline polygon is whole-board (built per run, 47 ms single thread for the items loop) | local pass |
| disallow, keepouts | per item against the rule areas that reach it | a keepout zone can span the board; the implicit keepout is skipped for an item that cannot reach it (`keepout_reaches`, this lane) | local pass; 59 to 79 ms single thread before the shortcut: 135 to 204 |
| courtyard_clearance | per footprint pair within their courtyards | courtyards are built for every footprint when the expression board is built (44 to 51 ms) | local pass; sub board has the courtyards of the sub board only |
| connectivity: dangling track, dangling via, track not centred, post machined | per track and its end points | the tracks meeting at a joint; the examined set (`Narrowing.tracks`) is the changed items plus the tracks in reach | whole pass, narrowed to the examined tracks (off when the base has too many of them) |
| connectivity: isolated copper, unconnected items | per net (a cluster of the net) | clusters cross the whole net; the ratsnest is per net | `REGION_SKIPS`: carried from the full scene or refreshed by a full run |
| connection_width | per net and layer | the union of the copper of the net | whole pass; since this lane only for the nets of the changed items |
| zone_connections (starved thermal) | per zone and pad of the same net | `find_isolated_islands` clusters the whole board once (11 ms single thread) | whole pass; since this lane only for the nets of the changed items |
| solder_mask (mask bridge, silk to mask) | per pair of apertures, but the union polygon of all apertures is built whole and its triangulation order decides the reported position | the union is not maintainable with the same bytes: the vertex order of a boolean result depends on every input | whole pass; skipped when the edit cannot reach a mask or silk item (`reaches_silk_or_mask`); 120 ms when it runs |
| silk_clearance | per pair; the R-tree traversal order decides the position (the local pass test failed on it) | the layer trees (carried: `SilkCarry`) | whole pass with the carry; skipped when unreachable; 140 ms when it runs |
| misc (invalid outline, text on Edge.Cuts, assertions) | invalid outline: whole (one polygon from every Edge.Cuts item); the rest per item | | invalid outline skipped when no outline item changed |
| matched_length, diff_pair_coupling | per net or net pair | lengths add along the whole net | `REGION_SKIPS` |
| sliver_checker | per copper layer, whole (a polygon union of the layer) | | `REGION_SKIPS` |
| creepage | whole (graph over the board) | | `REGION_SKIPS` |
| schematic_parity | whole (against the schematic) | | `REGION_SKIPS` |

Reading: of 27 providers, 17 are local by item or pair (the connectivity provider counts here for its dangling checks), 4 are local by net (connection width, thermal, matched length, diff pair), and 6 are whole by construction (silk and mask by the output order, outline in misc, slivers, creepage, parity). A maintained result for the 17 (and the 4 by net) would take the per-edit cost to the edit's neighbourhood. The cost that remains is the whole-board work that each run does before a provider starts (rules, expression board with courtyards, caches, report context, 107 ms single thread in the whole pass) and the whole pass of the five whole providers.

## Remaining profile (default threads, ms)

scoped 6 to 10, diff 9 to 11, carry 8 to 9, whole pass 46 (silk and mask skipped) to 160 (run), splice 7 to 9, local pass 36 to 78 (copper_clearance, edge_clearance and disallow are flat floors of 20 to 60 ms each on one thread).

## Status

Work goes on in the order: silk and mask in the whole pass, local pass floors (edge tree and outline, disallow rules per item, copper zones), `scoped()` and the diff, then the full DRC phase (rule machine, courtyards, keepouts, ratsnest), then the guards (`within_limit`, `silk_pending`, renetted ids) and the two requests of lane pf-ax (published touched box of a `Diff`, `zone.fill` modified footprints, `find` angle and side, `check` ids).

## Tried and reverted

- Silk and mask checks in the local pass (sub-board) instead of the whole pass: the property test (`a_chain_of_edits_with_every_check_reporting...`, pic_programmer edit 11, turn a footprint) found a `silk_overlap` marker at a different position (y 74449190 against 75687285, same two items). The position that the silk check reports depends on the traversal order of the R-tree over all items, and a sub-board holds a different tree. The silk pass stays whole-board (with its carry); its cost must come down inside the provider.

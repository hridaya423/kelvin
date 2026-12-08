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


## Round 2 (1000x order of 2026-12-06): findings, verdicts on the Neon design, blockers

### Findings of this round (jetson, one thread, loaded PC; counts are exact, times indicative)

| Commit | Change | Before | After |
| --- | --- | --- | --- |
| `256867925` | `zone.fill` does not report a footprint whose only difference is the pad zone overrides that the fill clears (`{layer: None}` against `{}`; 63 of 63 footprints of pic_programmer were reported modified, probe on the PC) | 63 of 63 footprints in `Diff.modified` | 0 (test `a_zone_fill_reports_no_footprint_as_modified_for_the_overrides_it_clears`) |
| `c465adb29` | `kelvin.apply` returns `touched`, the box that the change touched in mm (`ax::touched_box`), for `.drc.local({box})` | none | test `kelvin_apply_reports_the_box_that_the_change_touched` (106.2, 24.2, 108.8, 25.8 for a 1 mm via move) |
| `20e7eed7a` | `check` rows carry `ids`; `find` part rows have `angle`, pad rows have `side` | names only | test `a_check_row_carries_the_ids...` |
| `f956f31b9` | an updated scene runs connection width and starved thermal only for the nets of the changed items and carries the other markers; off when the rules name a thermal, spoke or connection width constraint, when an item was renetted, or when a change has no known net | whole board each edit (zone_connections 10 ms, connection_width 20 to 30 ms default threads) | gate: 81 passed (the ax walks) |
| `b074181aa` | one connectivity build per `drc` run: `DrcBoard::new` builds it, the five `DrcInput` entry points and `job_export_drc` (without a refill) call `finish_connectivity` (islands and unconnected edges) in place of `rebuild_connectivity` (a second `ConnectivityData::build`); phases `connectivity: build*` count the builds | 2 builds per run (1.26 s for the first on jetson, one thread) | 1 build (a refill still rebuilds) |
| `eea2b743b` | fill counters removed: the edge fill path is not reached on jetson | | |
| (this commit) | copper clearance: a track or pad is tested against the copper zones that its box reaches (a vector of zone boxes in `DrcCaches`) in place of all 97 zones | zone loop 10.35 s over 5.29 M calls, 2 us each | 5.68 s over 303,788 calls (the calls that remain are real: 18 us each, the rule lookup against the zone) |
| (this commit) | copper clearance: a candidate pair is not evaluated when the shapes (and the holes of vias and drilled pads) are farther apart than the largest clearance that any rule can give a pair of items (`DrcCaches::item_clearance`: board minimums, pad overrides, every clearance and hole clearance constraint except those whose condition needs `A.Type == 'Zone'` or `B.Type == 'Zone'`, which no item of the item tree can satisfy) | visits 1,949 ms over 196,936 pair calls | 471 ms (same 196,936 calls, 379 markers) |
| (this commit) | rule lookup: the netclass fast path of `eval` serves a pair with no zone when every explicit clearance rule needs a zone (jetson: one rule) | 19 us per pair eval | not measured (the PC disk floor stopped the build; see below) |

Gates run this round: `cargo test --profile perf -p kelvin-engine --lib -- ax:: core::checks drc::describe drc::report pcb_zone_merge`: 81 passed, 0 failed, 3 ignored (net narrowing). `pcb::drc:: ax::`: 293 passed, 0 failed, 3 ignored (after the pair prefilter). Full jetson scene: 379 markers before and after each step. `cargo xtask drc-compare` was not run: the PC refused builds from 14:55 on (disk floor, below).

### Verdicts on `~/kelvin-build/perf/neon2/drc.md`

| Claim | Verdict |
| --- | --- |
| one zone-only rule (`hs_zone_clearance`) sets `has_explicit_clearance_rules` and kills the netclass fast path | confirmed in `eval.rs`; fixed for pairs with no zone (last row above) |
| the expression machine costs 10 to 15 us per pair | confirmed: 19 us per visit measured (3,781 ms over 196,936 visits) |
| 675,590 different-net pairs at 2 mm | changed: the visitor sees 196,936 pairs, because `query_colliding` collides the shapes at the 1 mm clearance before it calls the visitor; the 2 mm box only costs bounding-box tests in the tree (query phase without visits 1.4 s of the 5.2 s) |
| the tree inflates twice (insert and query) | confirmed in `rtree.rs`; not changed, because the tree layout decides the order of hits, which `report_all_track_errors = false` (kicad-cli's default) exposes; the prefilter keeps the tree and the order |
| the zone loop (60k items x 97 zones) is most of the 12 s | confirmed and larger: 10.35 s of 15.6 s of the track pass; 5.29 M calls; fixed to the 304 k calls whose box reaches a zone; those cost 18 us each and are the next cost |
| keepout tree in `disallow.rs`: 1,220 ms to under 5 ms | not done; the implicit keepout shortcut (`keepout_reaches`) cut the local pass 135 to 204 ms down to 59 to 79 ms single thread |
| 250 of 250 conditions compile to bit masks; SoA kernel with zero false negatives | not verified, not built (no build possible after 14:55); the kernel claim needs the test against the engine's own functions first |
| `MaintainedDrc` 0.05 to 0.18 ms per track edit | not built: this lane's edits kept the sub-board design; the provider table in this file says which 17 providers and 4 per-net providers could move; silk and mask stay whole by the traversal order of the tree (reverted attempt above) |
| seven blind spots of `ax/tests/narrow.rs` | confirmed by reading (`compared()` sorts; `report_every_error`; `report_all_track_errors: true`; REGION_SKIPS; no rule edits); none closed this round |

### Blockers
- From about 14:55 `pc-sh` refuses every command: "disk floor (C 18091 MB of 20000, D 19269 MB of 15000)", and `mini-sh` too (13,858 MB of 15,000 on the mini). The two last changes (the fast path of the rule lookup and the removal of the temporary counters) have a Mac `cargo check -p kelvin-engine --lib --tests` and nothing else. They need: `pcb::drc:: ax::` (expect 293 passed), the jetson profile (expect 379 markers, zone loop and visit times), and `cargo xtask drc-compare`.

### Round 3 (Mac only; PC refused again at 21:2x: C 19,801 MB of 20,000)
- The gate run of the three unbuilt commits did not run: the build guard of `crates/engine/build.rs` panicked (disk floor), `pc-sh` now refuses (exit 75). Still unrun, in this order: `pcb::drc:: ax::` (expect 293 + 2 passed), the jetson profile (379 markers), `cargo xtask drc-compare` on the whole corpus. Commits that have only a Mac `cargo check`: memo (`07c8fc8fb`), `Examined::run` single build (`fe452d67e`), canonical order (`7574638c4`), extended walks (`5c98979e2`).
- `ax::scene`: the findings of every scene path are sorted by (code, position, detail, severity, sheet, uuids; the outline code without uuids) by `canonical_order`; the walk tests (`compared`) no longer sort, so they now prove the order too.
- Blind spots of `narrow.rs` closed in code, unrun: report order (above); edits of severity (`drc.set_severity`), constraints (`constraints.set`), Edge.Cuts lines, keepout rule areas, zone fills (new `KINDS`); a walk on pic_programmer with five custom rules (`WALK_RULES`). Still open: `report_all_track_errors:false` (a whole-board `check` path, not a scene path), 18 `REGION_SKIPS` codes (a scene never reports them by design), net-stealing of free pads and duplicate-UUID boards, exclusions.

### Round 3, Mac green (lane-cargo, debug)
- Provider tag on every violation and finding (`Violation.provider`, `Found.provider`; the walks compare it).
- `MaintainedDrc` first slice: eight per-item providers (annular_width, hole_size, via_diameter, track_width, track_segment_length, track_angle, text_dims, text_mirroring) run in the whole pass of an updated scene on the full board, restricted by `DrcEngine::examine_items` to the changed items plus the re-netted ones (`Narrowing.items`); the sub-board pass skips them (their codes join its ignored list); the carried findings of these providers are those that touch no examined item. `ax/check.rs` has the list (`MAINTAINED`). Test `the_per_item_providers_examine_only_the_items_they_are_given` (small board, rules that make each provider raise): restricted run = full run filtered by first item, for no, one, all and strided item sets. Walks (pic_programmer, 40 edits each: plain, every check reporting, custom rules; edits now include severities, constraints, edge lines, keepouts, zone fills): ordered equality with a full run, 5 passed; the reporting walk asserts that maintained findings occur in updated scenes.

### Gates on the PC, head `ce6746e77` (2026-12-06 22:40 to 23:30; perf profile)
- `pcb::drc:: ax::`: 299 passed, 0 failed, 3 ignored (293 + the 6 tests of round 3).
- jetson profile (one thread): full scene 15,811 ms, 379 markers (unchanged). First update after it: 1,142 ms (cold: the whole pass 564 ms of which expr board and rules 423 ms; the local pass 406 ms: disallow items 124 ms, copper pads 108 ms, edge items 73 ms; sub board 22 footprints, 263 tracks, 10 drawings, 90 of 125 zones hidden). Only one step was run, so these are first-update numbers; the next profile gets the new `plan:` timers (clearances, named, members) to split the 423 ms.
- `cargo xtask drc-compare` (whole corpus, perf profile, built 19 min): boards equal 301, different 0, no oracle 6, errors 0; the differences file is empty. So `b074181aa` (one connectivity build per run) stays.

### Why the pair providers did not move (round 3 decision, with the numbers)
- A restricted whole-pass run of copper_clearance, physical_clearance and hole_to_hole would build their R-tree over the whole board for every update (copper tree 60k items, 78 ms in the full scene), where the sub board builds it over 263 tracks (1.5 ms). Their move needs a tree that survives edits (insert and remove the changed items by uuid, keyed so that board index shifts do not matter). Without it the move is a loss.
- edge_clearance, disallow and courtyard_clearance would only change who iterates: the restricted set is the same set of items as the sub board, so their 73, 124 and ~0 ms floors stay. They need a smaller region than the sub board (changed items and the neighbours that their rule reads), then a gain appears.
- The hooks for the three (item filters in `edge_clearance.rs`, `disallow.rs`, `courtyard_clearance.rs`) are kept as a patch in `~/kelvin-build/tmp-pf-drc/pf-drc-regional-hooks.patch`, not in the code: nothing would call them.
- Margin gap: refuted. `max_clearance_value` (`pcb/drc/cache.rs`) already takes the largest of clearance, physical clearance, physical hole clearance, hole clearance, edge clearance and hole to hole (rules and board setup), and the pad and zone overrides; `reach_needed` adds silk and courtyard. Two tests with a 3 mm physical clearance rule and a 3 mm hole to hole rule on items 2.25 and 2.5 mm apart (margin 3,000,000 in the trace) equal the full scene.

### What sets the floor now (jetson, one thread, first update after a full scene, loaded PC)
whole pass 564 ms (expr board 53, rules 8, the rest of "expr board and rules" 423 ms is split by the new `plan:` timers in the next profile), local pass 406 (disallow 124, copper pads 108, edge 73), diff 18, carry 30, narrow 15, scoped 15, splice 19. The state that a 1 ms update needs and does not have: the expression board, the rules, the copper tree and the courtyards kept across edits and patched for the changed items.

### Next, in order
1. The 304 k item-against-zone rule lookups (18 us each, 5.7 s): memoise `eval(Clearance)` by (kind, net, layers, local override) of the item and the zone when every rule condition for the type reads only `Type`, `NetClass`, `NetName`, `Net`, `Layer`, `inDiffPair`, `isCoupledDiffPair`; test: the memoised and the machine value on every pair of the corpus boards.
2. `disallow` items (59 to 79 ms single thread in the local pass): index the keepouts.
3. `edge_clearance` items (37 to 47 ms): the items loop builds a shape per item; skip items farther than the largest edge clearance from the outline box.
4. Close the seven blind spots of the walk tests before replacing the scoped run.
5. The cold floor (Neon: 35 to 80 ms on 32 threads: connectivity, connection width over 523,351 fill vertices, silk and mask polygons) and what a saved snapshot must hold, under "For another lane".

## Critic round on the candidate (c-drc, `~/kelvin-build/critic/pf-drc.md`): fixes

Each fix is a commit on `t3/drc-candidate` with the critic's attack as a suite test.

| Finding | Cause | Fix | Test |
| --- | --- | --- | --- |
| B1, B2 | `track_angle` reports the pair `[X, Y]`, reads the other track through connectivity and reads pads by position; the restricted run carried it by the first item only | `track_angle` leaves the restricted set (`MAINTAINED` has seven providers); its hook is gone; it runs in the local pass and is carried by the dirty boxes | `a_track_angle_pair_keeps_both_findings...`, `a_track_angle_finding_follows_a_pad...`, `a_track_angle_rule_walk...`, the restricted walks |
| B5 | `b5ec9a24b` let a board with only zone-only clearance rules use the netclass fast path, which sets no `parent_rule`: the message and rule line changed (`Local override` for `netclass 'Default'`). `drc-compare` compares the message text (and ran on `ce6746e77`, which held `b5ec9a24b`). Checked on 2026-12-07: of the 54 corpus rule files, 14 have a clearance rule; only jetson's has none but zone-only ones, and KiCad's stored report of jetson has 0 clearance markers that name a netclass, so no corpus marker could change | reverted: the fast path serves only a board with no explicit clearance rule (as in `v02`); the memo serves the rule machine | `a_zone_only_clearance_rule_leaves_the_text_of_a_netclass_clearance_violation_to_the_rule_machine` (message and rule name equal to the machine path) |
| B3 | lead: `renetted()` covers tracks and drawings, not pads | refuted by test: propagation never changes a pad's net (`renetted_items` stays empty for the free pad) and a rule reads the pad's own net name (`unconnected-(J1-Pad1)`) in either track order, so no finding of a restricted provider on a pad depends on a track. No code change (a pad branch in `renetted()` would be dead code) | `a_free_pad_keeps_the_findings_of_net_conditioned_hole_rules_while_the_tracks_that_it_takes_its_net_from_change_in_either_order` (the rules fire; asserts the pad is never renetted) |
| I1 | `RuleReach::of` took the name before each `(` by hand; `intersectsCourtyard ('U1')` was missed | the condition texts come from the rule file lexer (`condition_texts`) and the function names from the expression lexer (`Compiler::called_functions`): the lexers that compile the rules | `a_space_before_the_parenthesis_of_a_rule_function_reads_the_same_as_none` |
| I2 | dead engine API | removed `examine_region`, `examined_region`, `examines_region_item`, `skip_providers`, `skipped_providers`, `runs_provider`, `Examining.region`, `Members::uuids` (a `HashSet` of every member uuid was built per update) | compiler: no new warning from the lane's code |

### What each restricted provider reads besides the items its finding names

A finding of a restricted provider is carried when none of its uuids is in `examined` (changed items and renetted items). A provider stays restricted only if everything it reads is either in the finding or is covered by the changed-set of the edit.

| Provider | Finding names | Also reads | Covered by |
| --- | --- | --- | --- |
| `track_width` | the track | its own width and net class (through the rule condition) | the track itself; net class and rule changes are not an item edit (`same_source` forces a full run) |
| `track_segment_length` | the track | its own geometry | the track itself |
| `via_diameter` | the via | its own size and layers | the via itself |
| `hole_size` | the pad or via | its own drill; its own net name when a rule reads it (propagation changes track nets, never a pad's) | the item; vias are tracks and are in `renetted` |
| `annular_width` | the pad or via | the pads of the same footprint with the same number (`same_num_pads`); its own net name | a footprint change holds the ids of all its children; vias are in `renetted` |
| `text_dims` (height, thickness) | the text | for outline fonts the shown text: fields of its own footprint, board and project variables, and the fields of **any footprint that the text names** (`${R2:VALUE}`) | own footprint: a footprint change holds all its children; variables: frame or project change, full run; another footprint: a board with such a reference anywhere is not updated, it is run in full (`has_cross_references`). The first version of this table missed the last case |
| `text_mirroring` | the text | its own layer and mirror flag | the text itself |
| `track_angle` | the track pair | the connected tracks, pads by position | not covered: left the restricted set |

Rules whose conditions read other items (`intersectsCourtyard`, `insideArea`, ...) make `reads_places()` true, which forces a full run when a footprint or zone moves (`forces_full`); `RuleReach::local` is false for any function the walks cannot place.

## Second critic (c-drc2, `~/kelvin-build/critic/pf-drc-2.md`, on `650f484dd`): fixes

Verdict: merge after fixes; B1, B2, B5, I1, I2 of the first round hold. Each test below fails without its fix (run on the Mac, 2026-12-08), N5's by the critic's run.

| Finding | Cause | Fix | Test |
| --- | --- | --- | --- |
| N1 (was B4, whose retraction was wrong) | the clearance memo key did not hold the layer of a pad's footprint, which `A.Layer` reads on a pad: findings lost or invented, by thread order, and other zone fills | `RuleSide::footprint_layer` | `a_memoised_clearance_tells_apart_pads_of_front_and_back_footprints` |
| N2 (regression of the I1 fix) | `condition_texts` read conditions, not constraint assertions | it reads both | `the_functions_of_a_constraint_assertion_reach_the_update_guard`, `an_assertion_that_reads_a_courtyard_follows_the_courtyard` |
| N3 | the custom component class conditions of the project did not reach `RuleReach` | `RuleReach::read(component_class_conditions)` | `a_component_class_from_a_courtyard_condition_follows_the_courtyard` (updated equals full at every step) |
| N4 | `${R2{colon}VALUE}` | `names_another_footprint` unescapes first | `a_cross_reference_written_with_an_escaped_colon_gives_the_findings_of_a_full_run` |
| N5 | `requires_a_zone` split `&&` at any depth | it splits outside parentheses and strings | `only_a_conjunction_with_a_zone_term_needs_a_zone` |
| ax rows | full uuids in every `check` row | removed; lane pf-ax adds short handles for items without a name on its own branch (`t3/pf-ax-agent-surface-perf`) | `a_find_row_carries_the_angle_and_side_by_name` |
| memo memory | cap 4,000,000 entries, memory unmeasured. Measured (Mac, perf profile, key 64 B, value 64 B): +21 MB at 100,000 entries, +75 MB at 250,000, +206 MB at 500,000, +466 MB at 1,000,000, +853 MB at 2,000,000. jetson holds between 40,000 and 50,000 | cap 250,000 | |

## Tried and reverted

- Silk and mask checks in the local pass (sub-board) instead of the whole pass: the property test (`a_chain_of_edits_with_every_check_reporting...`, pic_programmer edit 11, turn a footprint) found a `silk_overlap` marker at a different position (y 74449190 against 75687285, same two items). The position that the silk check reports depends on the traversal order of the R-tree over all items, and a sub-board holds a different tree. The silk pass stays whole-board (with its carry); its cost must come down inside the provider.


## Round 4: the maintained state (design note, 2026-12-07)

Branch `t3/drc-maintained` on the candidate `7547db28d`. Fix commit for the candidate: `b7718a0d1` (tests for physical clearance and hole to hole rules above every net clearance, for the first-error-only run, a free pad with teeth, the patch file removed from the tree; the margin gap was refuted by reading `max_clearance_value`). The v02 test merge of `edbad0526` is clean and `cargo check -p kelvin-engine --lib --tests` passes on it.

Steady-state profile of one track edit on jetson (one thread, loaded PC, `ce6746e77`, steps 1 to 3 of 4, 750 to 1,200 ms): build scoped 14, diff 23, carry connectivity 21, load 10 to 12, islands 8, narrow 8, expr board 32 (courtyards of all 10k footprints, now carried: `be2b243b6`), rules 6, plan clearances 30 (`max_clearances` over every item and override), plan members 14, whole-pass providers 75, report context 11, collect 15, splice 16, local pass 455 (disallow 72, copper tracks 58, copper pads 182, edge items 77).

### What is kept, in the scene, between two updates (`Scene` holds it; the base scene is the only source)
| Piece | Today | Kept | Invalidated by | Equal to a fresh build, tested by |
| --- | --- | --- | --- | --- |
| courtyards (a part of the expression board) | rebuilt for all footprints per update | `Vec<Arc<Courtyard>>` per scene, reused for every footprint that the diff calls unchanged | the footprint list not aligned (add, delete, reorder), a changed footprint, `max_error` (project and frame guards of the diff) | done (`be2b243b6`): the walks compare the Debug text of every courtyard with the full scene's after each edit, and count the shared `Arc`s |
| compiled rules (`DrcEngine`) and the engine's memo | recompiled per update (6 ms) plus the memo and the own-clearance cache start empty | the engine, with its per-run knobs reset | the rules text, design settings, net settings and classes, the board's nets, any keepout zone or rule area (the implicit keepout rules read the zones), the layer set; per item: the own-clearance cache entry of a changed uuid | the rule list and constraint table of the kept engine equal a fresh one (Debug) after every walk edit; undo and redo are walk edits |
| max clearances (`plan: clearances`, 30 ms) | whole board scan per update | the value, plus the per-item and per-zone contributions | any zone, pad override or rule edit recomputes; a track edit changes nothing unless a netclass override changes | the value equals `max_clearances` of a fresh engine after every edit |
| copper R-tree | built per run over the sub board (1.5 ms) or the board (78 ms) | a tree keyed by uuid, insert and remove for the changed items | layers of the board, clearance bound (`max_clearance`) grows beyond the inflation of the stored boxes | the tree answers the same query for every item as a fresh tree, after every edit |
| connectivity | carried (8 ms build keeping nets) | already kept | not an edit that adds or removes a net | existing walks |
| zone trees, narrow spots, text shapes | `RunCaches`, keyed by content, evicted per scene | already kept | content | existing |

Order of the work: (1) rules and clearance bound kept (the 30 + 6 ms and the memo), (2) the copper tree and the move of copper, physical and hole to hole to the changed set, (3) edge items and disallow to a region that is smaller than the sub board, with the numbers from the accrued timers (added in this round: `accrued ...` lines under `KELVIN_DRC_TRACE`), (4) connectivity.

### Shared structures (read of the progress files of pf-edit and pf-mem)
- pf-edit rebuilds `SnapIndex` (41 MB), `board_item_map` (33 MB) and `each_child_id` (21 MB) after every edit in `prepare_board_lookups_later`; pf-mem keeps a `BoardItems` sorted vector (26.7 MB) and a lazy courtyard session (21.7 MB, built when the pointer enters a footprint). The scene here holds three more things of the same kind: `Names` boxes, `Sought` (uuid to item) and the courtyards. One structure is the right answer for two of them: **one `Arc<Courtyard>` vector per board, owned by the engine and patched with the same footprint diff** (the scene reads it, pf-mem's session reads it, `pcb_courtyard_conflicts` already builds the same vector with `ExprBoard::with_courtyards`; since `be2b243b6` the vector is `Vec<Arc<Courtyard>>`, so sharing costs a clone of the pointer). And **one uuid to (item, box, layers) index per board, patched by the diff** for `board_item_map`, `Sought`, `Names` and the snap index. I will not build a second one here: this lane keeps its pieces in the scene behind the diff, and exposes them as `Arc`s so that the engine can own them later. pf-edit and pf-mem have not landed their versions; I will not wait for them.
- Memory: pf-mem releases `RunCaches` after 30 s idle. The kept pieces (courtyard `Arc`s, engine, tree) are released in the same place.

### Interface contract for the two shared structures (what pf-mem builds to; state of `t3/drc-maintained`, 2026-12-07)
The scene never mutates a structure that it did not build, never stores a reference to one past the update that took it, and holds each as an `Arc`. Both structures are indexed by a board *value*: the board that the scene is built for (the edited board, then the board with propagated nets: same footprint, track and drawing order, same uuids).

**1. Courtyards: `Vec<Arc<Courtyard>>`, entry `i` for `board.footprints[i]`.**
- I read: the whole vector, as a slice, once per DRC run (expression board: `insideCourtyard`, `intersectsCourtyard` and the courtyard R-tree; the courtyard clearance and overlap providers; `pcb_courtyard_conflicts`). Reads are shared across threads; nothing is written.
- Must be current: when a scene (full or updated) starts, entry `i` must equal `Courtyard::build(&board.footprints[i], design.max_error)` for the board of that scene. The walks assert this: they compare the Debug text of every entry with a fresh build after every edit, and count how many `Arc`s are shared with the previous scene.
- An edit invalidates: entry `i` when footprint `i` differs from the previous board's footprint with the same uuid (`**a != **b`: pose, side, any graphic, pad, field, zone of it; the diff does not look inside, so a pad edit rebuilds that courtyard too: coarse and correct); all entries when `design.max_error` changes or the footprint list is not the same list of uuids in the same order (add, delete, reorder: then the owner patches by uuid and I accept any vector for which the equality above holds).
- What I give back: nothing. The owner is `Engine` (pf-mem's session may hold the same `Arc`s). My entry point to take them is `ExprBoard::with_courtyards(.., Vec<Arc<Courtyard>>)`; today the scene builds the vector itself from `Narrowing.courtyards: Vec<Option<Arc<Courtyard>>>` (`None` = build).

**2. One uuid to (item, box, layers) index.**
- I read three things that this index would replace: (a) `uuid -> ItemId` (`ExprBoard::items_by_uuid`, `Sought`), (b) the box of each item for the region plan and the dirty boxes (`ax/names.rs` `Boxes`: footprint body box, whole box with text, track box, drawing box, pad box), (c) the layer set of each item (`ItemLayers`: tracks, drawings, zones, and per footprint `Arc<FootprintLayers>` with fields, pads, drawings, zones).
- Must be current: for the board value of the scene, before the whole pass starts (the plan reads boxes and layers before any provider runs). `ItemId` is positional (`Track(i)`, `Pad { footprint, pad }`), so an index that stores positions is valid for exactly one board value; an index keyed by uuid that returns the position through the board's own order is valid for any board with the same uuids. I need the second form.
- An edit invalidates: the entries of the changed items (tracks and drawings by uuid; a footprint and all its children), plus the zone layer sets when the set of hidden zones changes (`hide_zones`: a hidden zone has an empty layer set), plus the positions of every later item when an item is added or removed. A track whose net propagation changes keeps its box and layers (only the net differs).
- Duplicate uuids exist in corpus files (tested: `a_board_with_one_uuid_on_two_tracks...`); the index must return all items of a uuid or say that the board is not unique (`Scene.unique`: then I do a full run).
- Memory: entries are `Copy` boxes and `Lset`s except the per-footprint `Arc<FootprintLayers>`; the structure is released with the rest of the scene.

## Round 5: steady update towards 16 ms (design, 2026-12-08, branch `t3/drc-maintained` with v02 `cc4ac5bd9`)

Ordered by the orchestrator on 2026-12-08: jetson takes about 600 ms per steady update against the 16 ms bar, so "When to stop" does not apply. Gates for every stage: byte comparison (240 + jetson 25, now with `--schematic-parity`) identical, `drc-compare` 301 equal, an attack test for each invalidation path seen failing first. Report: `input + scene` p50 and p95 of 20 track moves on jetson on the Mac (`a_profile_of_one_edit`, default threads), and the peak memory of the kept state.

Where a steady update goes (step 1 of `macprof6`, one thread, 604 ms): scoped 7, diff 22, carry connectivity 8; whole pass 248 (connectivity load 44, isolated islands 41, expression board and rules 44, providers 65, collect 14, the rest plan and narrow); splice and sub board 14; local pass 332 (connectivity of the sub board 27, triangulation 9, expression board 15, zone fills 22, providers 220: pads 88, disallow 46, tracks 38, edge 26; collect 35).

### The core: what decides that a finding may be carried

An update is `carried findings + findings computed again`. A finding is carried only when nothing that it was derived from changed. Both critic rounds found every fault in this decision (guards and memo key), so every kept piece below is listed with its inputs first, and a piece whose inputs cannot be listed is rebuilt.

| What a finding can read besides the items it names | How an edit changes it | What decides today | Where it must hold for kept state |
| --- | --- | --- | --- |
| the functions of rule conditions, assertions and component class conditions | a footprint or zone moves (courtyard, area); anything (a function the walks cannot place) | `RuleReach`: `reads_places` forces full on a footprint or zone change; `local == false` forces full | kept engine, kept memo, kept expression board |
| text of another footprint (`${R2:VALUE}`) | a field changes | `has_cross_references` forces full | kept text shapes, kept silk hits |
| rules file, project settings, design settings, net classes | a settings edit | `same_source`, `same_frame` | every kept piece |
| the net table and the class of each net | a net is added, removed or renamed | `same_frame` (to check: it must compare the table, or the memo's `net` code names another class) | the memo key holds the net code |
| nets given by propagation | a track starts or stops touching a pad | `renetted` | kept tree, kept connectivity |
| zone fills | a refill, a zone edit | a zone change is in the diff (`full` for rule areas and outline layers) | kept zone trees, kept islands |
| state that a provider keeps while it walks the items (which track claimed a free pad, pairs already reported) | the set of items walked | nothing: today every item of the sub board is walked | stage 1 |

Rule for new kept state: its invalidation is one function that takes the `Diff` and `RuleReach` and returns keep or rebuild; a test compares the kept value with a fresh build after every edit of the seeded walks; an attack test for each reason to rebuild fails with that reason removed.

### Stages (stage 1 done; stages 2 to 5 are under Later since the wind-down of 2026-12-08)

1. **Walk only the items that can give an affected finding** (no new state). In the local pass, findings are kept only when their position is in a dirty box or they name a changed or renetted item; so a unit (pad, track, edge item, disallow item) whose box, inflated by the margin, meets no dirty box can only give findings that are thrown away. The filter must be geometric and the same from both sides of a pair. Exceptions, to be read per provider before its loop is filtered: order-dependent state (`free_pads_usage` in the track loop: no filter when the board has a free pad, unless proven otherwise; the report sets of `edge_clearance`, `hole_to_hole`, `physical_clearance`), and findings whose position can lie farther than the margin from their items. Expected: pads, tracks, edge and disallow 198 ms to under 15 ms.
2. **Keep the rule engine, its memo and the board's largest clearances** in the scene. Rebuild on: rules text, project, net table, any zone change (implicit keepout rules and zone clearances), a footprint change that carries a local clearance override. Expected: about 50 ms. From pf-fill (2026-12-08): rule evaluation for item clearances is about 19 % of CPU in a warm zone refill of vme-wren. The stage 2 design must say whether the zone filler can reach the kept engine and memo, with the refill number if it can and the reason if it cannot.
3. **Keep the expression board's parts and the islands**: pad shapes, zone outlines and fills keyed by content, courtyards and layers (kept already); isolated islands only for zones of touched nets. Expected: about 80 ms.
4. **Keep the copper tree** (insert and remove by uuid) and run the local providers on the whole propagated board with the stage 1 filter; the sub board, its connectivity, its expression board and its zone fills go. Expected: about 120 ms.
5. **The rest**: dangling, connection width and starved thermal from the touched clusters; the diff from the command's touched items instead of a compare. Expected: about 60 ms.

Honest floor: after stage 5 the estimate is 50 to 80 ms on one thread. 16 ms needs every whole-pass provider to be incremental and no per-update clone or walk of the board's lists; whether that is reachable is decided from the numbers after stage 4.

Memory of the kept state is measured as the resident memory that a held scene adds over the engine without it (stage 2 on).

### Stage 1: done (2026-12-08)

What it does: in the local pass, the pad, track, edge item and disallow item loops skip an item whose box meets no dirty box inflated by the margin once more. A shared uuid in the edge check and a track that touches a free pad (it can claim the pad) are never skipped. In debug builds and in tests the local pass also runs without the filter and asserts the same findings; the profile test turns that off with a test-only field of the scene input.

Measured on the Mac (perf, default threads, loaded; indicative): the local pass of 20 track moves on jetson, filtered and unfiltered in one process: p50 87.6 to 36.7 ms, p95 124.0 to 49.6 ms.

Checks on the merged head `d2faf5638` (v02 `949103be0` merged in): `ax:: pcb::drc::` 325 passed, 0 failed, 4 ignored, with the cross-check on; `cargo xtask comments` 0 forbidden. Whole edit (input and scene), 20 track moves on jetson, load about 24: p50 251.9 ms, p95 297.3 ms, max 302.3 ms (before this round: 335.2, 447.5, 481.8 at load about 20, on a head without the newer v02 commits, so the two are not a clean pair). Walks on seven demos (`walks_on_a_sample_of_demos_give_the_scene_that_a_full_run_gives`): pic_programmer, complex_hierarchy, video, cm5_minima, royalblue54L_feather, stickhub, jetson: 96 edits, 61 updated, every one equal to a full run. With the near boxes cut to the bare boxes of the changes, 6 walk tests fail on the cross-check. With the free-pad exemption removed the cross-check fails (`the_track_that_claims_a_free_pad_is_walked_even_when_it_is_far_from_the_edit`). The shared-uuid exemption has no test of its own: it only walks more.

## Later (not built; the design above is the plan)

| Stage | Expected gain on one thread (estimate, jetson) | Size | Open points |
| --- | --- | --- | --- |
| 2. keep the rule engine, memo and largest clearances | about 50 ms | medium; keeps state between calls, needs a critic | does `same_frame` compare the net table and the class of each net? Resolve first, with an attack test (a net changes class and keeps its code). pf-fill: item clearance rules are about 19 % of CPU in a warm refill of vme-wren; say whether the filler can use the kept engine |
| 3. keep the expression board's parts and the islands | about 80 ms | medium | islands only for zones of touched nets |
| 4. keep the copper tree, drop the sub board | about 120 ms | large; needs a critic | |
| 5. the global providers and the diff incremental | about 60 ms | large | after these, 50 to 80 ms is the estimate; 16 ms needs every whole-pass provider incremental |

The first speed target left in the whole pass: `silk_clearance` (about 100 ms) and `solder_mask` (about 90 ms), one thread, on an edit that reaches silk or mask.

## Third critic round (c-drc3, 2026-12-08): lost findings after an edit

Report `~/kelvin-build/critic/pf-drc-3.md`, verdict "merge after fixes". The update dropped a base finding when its position stood in a dirty box or one of its items changed, then recomputed only what the sub board held and, with stage 1, only what the near boxes met. A finding drawn away from its item was therefore dropped and never found again.

| Case | Source | Fault before the fix |
| --- | --- | --- |
| hidden field, private-layer drawing far from its footprint, footprint moved | stage 1 (B1) | finding lost |
| footprint arc (position is the arc centre), edit near the centre | stage 1 (B2) | finding lost |
| board arc track or arc graphic, edit near the centre | older, on `v02` (I1, I2) | finding lost |
| hidden field far from its footprint, edit beside the field | older, on `v02` (I3, no fix in the critic's diff) | finding lost |

Fix (`ax/scene.rs` `recomputed`, `ax/region.rs` `Members::keep`): every item that changed, changed its net, or is named by a base finding that the update drops is put into the sub board. Where its box meets no dirty box, the box joins the near boxes of the local pass, and the box of such a pad also joins the reach that picks the sub board (a free pad is claimed by a track beside it). The rule does not ask what kind of item it is or where its finding is drawn, so it replaces the critic's three arc and position hunks.

The critic's tests are in `ax/tests/narrow/places.rs`; the three long walks are ignored tests. With `scene.rs` and `region.rs` taken back to the head before the fix, 6 of the 11 quick tests fail (private-layer drawing, hidden field, footprint arc, board arc track, board arc graphic, edit beside a hidden field); with the fix all 11 pass.

Merged head `45ed2b867` (`v02` `8000155c5`): `ax:: pcb::drc::` 350 passed, 0 failed, 7 ignored (Mac, dev). The checks below ran before that merge, on the fix with `v02` `fc01ba44e`; the walks, the comment check and the two comparisons were not run again after it.

Checks (v02 `fc01ba44e` merged in): `ax:: pcb::drc::` 336 passed, 0 failed, 7 ignored (Mac, perf, cross-check on); the five ignored walk tests of `ax::tests::narrow` 5 passed, 0 failed; `cargo xtask comments` 0 forbidden; byte comparison against a `v02` program, dev profile, on pic_programmer, complex_hierarchy, stickhub, multichannel, openair-max and the crafted boards: 155 identical, 0 differ, 0 failed; `drc-compare` on component_classes_drc, multinetclasses_drc, orientation_drc, keepout_no_clearance, severities, issue6945, issue7567, issue11814, issue7325, issue6879, issue24078 and jetson: one board each, no difference and no error in any run (the count line was cut by the output filter; each name has one board with an oracle file). The rerun for the count lines was refused by the disk floor of drive C. No timing run, by the orchestrator's order, so the cost of the added walk over the item list is not measured.

## State on 2026-12-08: lane closed (wind-down)

`t3/drc-candidate` is merged (`cc4ac5bd9`). `t3/drc-maintained` is the last candidate (with the fixes of the third critic round above): rounds 4 and 5 (courtyards and item layers kept in the scene, the barcode, edge and keepout shortcuts, the stage 1 filter). `cargo xtask drc-compare` on `51614541f` (all of its full-DRC changes): 301 equal, 0 different, 6 without oracle, 0 errors; not run again after the v02 merges. The third critic measured the kept courtyards and layers table of jetson: 7.7 MB.

### Mac measurements of 2026-12-07 night (jetson, one track moved, perf, one thread, loaded Mac; indicative)
| Part | Before | After | Commit |
| --- | --- | --- | --- |
| `plan: max physical` (a walk over every geometry item that only asked whether a barcode exists) | 18 to 20 ms | 0.0 ms | barcode commit |
| `edge item`, steps 0 / 1 / 2 (shape built for items not tested and for copper items with no edge box near) | 56 / 34 / 91 ms | 42 / 18 / 38 ms | edge commit |
| whole scene update | 583 / 850 / 665 ms | 465 / 728 / 689 ms | too noisy to credit |
Markers 379 both times. `pcb::drc::` (perf, Mac) 230 passed, 0 failed.

Keepout shortcut (`0544994f2` and `51614541f`), same setup, 2026-12-08 01:29: `disallow: items` 852 to 254 ms in the full run and 306 / 40 / 277 ms to 39 / 56 / 52 ms in update steps 0 / 1 / 2 (the middle "before" figures are of the first version, which rebuilt a footprint box per pad). Markers 379.

Where a steady update step goes now (step 1 of `macprof6`, 604 ms, one thread, load average about 15): whole pass 248 (connectivity load 44, isolated islands 41, expression board and rules 44, providers 65, collect 14), local pass 332 (pads against the copper tree 88 for 928 pads, disallow 46, of which 25 evaluations cost 38, tracks 38, connectivity 27, zone fills 22, edge 26, collect 35), diff 22. `plan: members` costs 90 ms in the first update only (the boxes of 334 board drawings, text shaping) and 10 to 16 ms after.

Floor: the bar of 16 ms is not reachable by more shortcuts. Every part above builds state per update (connectivity, islands, expression board, copper tree, zone fills) or tests every item of the sub board. The next gain is the design note's step 2 and later: state kept between updates, and copper clearance restricted to the changed set.

Bar (brief, "When to stop"): a DRC update after an edit under 16 ms on every board. jetson is far above it, so the maintained state goes on.

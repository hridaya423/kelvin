# Lane checks

Branch `t3/lane-checks-continuation` (continues `t3/port-checks-lane`). Build directory `C:/kelvin-build/target-checks`. Brief `docs/briefs/lane-checks.md`. Scopes in round order: drc-clearance, drc-misc, properties-2, erc, drc-rule-editor; ui-checks waits for slice 2 of `app-wire` on `dev-next`.

## Reports

Newest first.

### 2026-11-20 17:00, round 33 order: private work folders for the gates (model `claude-sonnet-5-5`)

Heads: `ok/checks` at this commit (`dev-next` `56d73206` merged without conflicts; check on engine, render, cli, xtask and app; tests: engine 1,745, app 190, cli 17, render and xtask pass, 0 failed; `cargo xtask comments` 0 forbidden; reference tree clean).

Order of the orchestrator (15:10), done in `xtask/src/main.rs`, `drc.rs`, `drc_rules.rs`, `erc.rs`: every run keeps its private copies and Kelvin's output in a folder named with the process id (`$TMP/drc-compare-<pid>`, `$TMP/drc-rules-<pid>`, `<oracle>/erc-work/gate-<pid>`, `oracle-<pid>`, `proof-<pid>`, and `work-<kind>-<pid><worker>` of `xtask oracle`), removed after a pass (drc-compare and drc-rules keep it after a failure, for inspection). The listings have the process id in their names (`$TMP/drc-compare/differences-<pid>.txt`, `erc-work/differences-<pid>.txt`, `pointer-order-<pid>.txt`). Cache files of `kicad-cli` output (`<oracle>/drc/**.json`, `erc/**.json`, `drc-rules/<fixture>.json` and its `.fixture` marker, `erc-work/pointer-proof/**/run<n>.json`) are written by `publish` (`main.rs`): a copy beside the target under a temporary name, then a rename; `kicad-cli` writes into the private folder, not into the cache. `equals_a_proof_run` reads only `.json` files. The ERC masks (`<WORK>` in the stored messages) now match `gate-<digits>`, `proof-<digits>`, `oracle-<digits>` as well as the old fixed names, so stored oracle files keep matching. Other gates searched: `cli_jobs.rs` already names its scratch folder by process id; `board_plot.rs`, `fab_export.rs`, `generators.rs`, `vcs.rs` and `netlist.rs` belong to other lanes and are not changed. Run after the change (release): `drc-rules` 33 fixtures equal; `drc-compare` 301 equal, 0 different, 6 without an oracle, 0 errors; `erc-compare` 360 equal, 61 pointer order, 1 different (`erc_test_dynamic_power_symbol_subsheet`, as before), 0 failed; no folder with a process id is left under `$TMP` or `erc-work` after the runs.

### 2026-11-20 11:30, round 17 slice: time-domain length constraints (model `claude-sonnet-5-5`)

(a) drc-misc: the `length` provider measures `totalDelay` for time-domain constraints (`checkLengths`, `checkSkews`), with TIME messages in ps and the net class of each item for the tuning profile. Fixtures `time-domain` and `time-domain-violations` equal (length 2/2, skew 1/1). Gates (release): `drc-rules` 29 fixtures equal; `drc-compare` 301 equal, 0 different, 6 without an oracle, 0 errors; engine tests 1,655 pass, 0 failed; `cargo xtask comments` 0 forbidden; reference tree clean. (b) drc-clearance: fixture `via-count` (too_many_vias 7/7) and `courtyard-cases` (the cases of the KiCad courtyard invalid and overlap tests; courtyards_overlap 2/2, malformed_courtyard 3/3, missing_courtyard 1/1) equal against `kicad-cli`; the `length` provider row is done. Also ported: the courtyard chaining and index tests (unit tests, `footprint_courtyard.rs`, `tests_clearance.rs`) and the silk rule area test (fixture `silk-rule-area`, equal). (c0) drc-misc: `interactive_courtyard_conflicts` (`DRC_INTERACTIVE_COURTYARD_CLEARANCE::Run`) is ported with three tests; engine tests 1,661 pass, 0 failed; comments 0 forbidden. The row of `06-drc.md` is `partial` (the move and router tool callers and the highlight are app work).

(c) drc-misc: `enclosedByArea` on a footprint includes the mask and paste margins of pads and the texts, text boxes, barcodes and fields of the layers of the area (shared with the plot port); fixture `enclosed-by-area-margins` equal (assertion_failure 2/2); the `enclosedByArea` row of `13-core.md` is done. Gates (release) after it: `drc-rules` 33 fixtures equal; `drc-compare` 301 equal, 0 different, 6 without an oracle, 0 errors; `board-plot-compare` all 8 modes equal (svg 39, ps 312, dxf 312, pdf 312 and 39, gerbers 57, 8 and 44 files); engine tests 1,658 pass, 0 failed; `cargo xtask comments` 0 forbidden. No KiCad code reads `DRC_LENGTH_REPORT` outside the provider (its log lines go to the aux reporter only), so the `Length report` row has no observable output. Next: the other open rows of `06-drc.md` (DRC marker items, length report, interactive courtyard clearance) and `07-erc.md`.

### 2026-11-20 09:30, round 17 continued (model `claude-sonnet-5-5`)

Heads: `ok/checks` at `372e7842` (check on engine, render, app, cli and xtask; tests: engine 1,555, app 152, render, cli and xtask pass, 0 failed; `cargo xtask comments` 0 forbidden; reference tree clean). Gates (release): `drc-compare` 301 equal, 0 different, 6 without an oracle, 0 errors; `drc-rules` 27 fixtures equal; `cli-jobs-compare "pcb drc"` 73 cases: 55 equal, 17 equal apart from the order, 1 different (the zone filler digit), 0 not run.

(d) drc-misc: the polygon arms of text boxes, table cells, tables, targets, dimensions and barcodes in `ExprBoard::transform_shape_to_polygon` (sliver checker and every provider that calls it); fixture `sliver-copper-items` equal. The `Violation report` row of `06-drc.md` is done on the 73-case gate above.

(e) Fixed: a polygon that crossed a table gave three `shorting_items` markers in Kelvin and one in KiCad; `textbox_shown_effective_shape` used the clamped `width()` instead of the raw stroke width, so table cells (stroke -1) had an outline. The table is in the `sliver-copper-items` fixture; 27 fixtures equal.

### 2026-11-20 07:55, round 17 (model `claude-sonnet-5-5`)

Heads: `ok/checks` at `53fe671d` (`dev-next` merged at `fb98d142`; check on engine, render, app, cli and xtask; tests: engine 1,555, app 152, cli and xtask pass, 0 failed; `cargo xtask comments` 0 forbidden). Earlier today: `c5db38c9` entered `dev` (orchestrator, 06:45).

(a) properties-2: the rotated-cell branch of `PCB_TABLE::Normalize` is ported (`pcb/table.rs`); two unit tests stand in for an oracle (no corpus table has a rotated cell). Rows `PCB_TABLECELL` "Column Width" and "Row Height" done.

(b) drc-misc: `GetPostMachiningKnockout` is ported once (`pcb/post_machining.rs`) and used by `IsBackdrilledOrPostMachined` of pads and vias and by the renderer; fixture `post-machining` equal with `track_on_post_machined_layer` 5/5. Fixture `net-tie-groups` equal with `footprint` 2/2. `cargo xtask drc-rules`: 26 fixtures equal. The solder paste margin rule rows are done on a source reading: no `kicad-cli` job sets `m_DRCEngine`, so no CLI output shows the margin (see `drc-misc.md`, round 17).

(c) Surprise: the `cargo xtask` alias in `.cargo/config.toml` is `run -q -p xtask --` without `--release`, so the gates I ran that way (`drc-compare`, `drc-rules`) ran as debug builds with overflow checks (they took 40 minutes instead of 10); the `debug` tree is deleted again and the gates now run as `cargo run --release -q -j 4 -p xtask --`. `drc-compare` after (b) gave 300 equal and 1 error: the `VCU118` board panicked with `attempt to add with overflow` in `diff_pair_coupling.rs`. KiCad sums the coupled lengths in an `int`, which wraps; the port now wraps too. `VCU118` alone: equal; 301 equal, 6 without an oracle, 0 errors in total.

### 2026-11-20 04:30, jobset DRC order class and the rule editor sentence

The orchestrator's 04:15 correction: no per-case proof is needed. In one line: `same_report_in_other_order` compares the violation blocks of each section as a multiset, so a value that only one side has keeps the case in "different". The proof below stays for reference. `ok/checks` is at `fd65f905` (check, tests: engine 1,543, app 152, cli and xtask pass; comments 0 forbidden). The rule editor snapshots (Show Matches (240) on `pic_programmer`, the empty-state sentence) are in `drc-rule-editor.md`. ERC: `TestTextVars` library symbol texts and the rule-area part of `ResolveExcludedFromSim` are ported with tests and `kicad-cli` checks; `erc-compare` 360 equal, 61 pointer order, 1 different (the known `bus_to_net_conflict` case), 0 failed.

### 2026-11-20 03:50, proof for the jobset DRC order class (reply to the orchestrator of 03:40)

Question: do KiCad and Kelvin hold the same violations in the three DRC reports of `cli-jobs-compare jobset` (`every-job`), or is there a real difference? Answer: the same multiset in all three. Evidence: the report files of the 02:10 run, `D:/kelvin/oracle/cli-jobs/diff/<case>/{kicad,kelvin}/changed/out/drc/<name>.rpt`. Each report is split into blocks (the `[type]: message` line, the rule line, the severity, and every item line with its position), tagged with the number of its `** Found` section, and the two lists are compared as multisets with Python's `Counter`.

| Case | Blocks in KiCad | Blocks in Kelvin | Multiset | Only in KiCad | Only in Kelvin | Block positions that differ |
| --- | --- | --- | --- | --- | --- | --- |
| `microwave` | 24 | 24 | equal | 0 | 0 | 8 |
| `multichannel_mixer` | 103 | 103 | equal | 0 | 0 | 4 |
| `One-Air-Max` | 477 | 477 | equal | 0 | 0 | 19 |

`multichannel_mixer`: the lines "actual 0.2000 mm" and "actual 0.2250 mm" are not a value that one side has. Both sides hold both: 7 blocks with "actual 0.2000 mm" in KiCad and 7 in Kelvin; 2 blocks with "actual 0.2250 mm" in KiCad and 2 in Kelvin. At line 10 of the report, KiCad lists a 0.2000 block and Kelvin a 0.2250 block; the other block stands at another place in each file.

Why the order may differ: KiCad runs the copper clearance, hole clearance and mask providers on a thread pool, and the `pcb drc` job of the same gate already has this class (55 equal, 17 equal apart from the order). I did not run KiCad several times on these three boards to show that its own order changes between runs; the proof above is about the content, not about the cause. The comparator accepts an order difference only when `same_report_in_other_order` finds equal sorted blocks per section; a value that one side lacks would make the sorted lists differ and the case would fail. Reproduce: `python` over the three file pairs as above, or `cargo xtask cli-jobs-compare jobset` (70 cases, 66 equal, 4 equal apart from the order, 0 different at `6011b65d`).

The fourth case (`One-Air-Max all-destinations`, `out/erc.rpt`) is a different kind: KiCad names `#PWR066` and Kelvin `#PWR091` as the second driver of one `multiple_net_names` marker, because KiCad iterates `std::set<SCH_ITEM*> m_drivers` in address order. The comparator compares the blocks of the types of `POINTER_ORDER_TYPES` by header, severity line and item count only, as the `sch erc` gate does (`multiple_net_names` is proven by `issue22694`). The two blocks differ in one item line; every other block of the file is equal as text.

### 2026-11-20 02:30, round 10 (model `claude-sonnet-5-5`)

Heads: `ok/checks` at `1dc9e2ab` (`dev-next` 472c7dab merged; check on engine, app, cli and xtask; tests: engine 1,445, app 149, cli and xtask all pass, 0 failed; `cargo xtask comments` 0 forbidden); an xtask commit follows it.

(a) drc-clearance: effective shapes of text boxes, tables and dimensions; solder mask expansion of tracks by rule. `drc-compare` 301 equal, 0 different, 6 without an oracle, 0 errors. Ledger: clearance, edge_clearance, physical_clearance, silk_clearance, solder_mask_issues and `solder_mask_expansion` done.

(b) drc-misc: tuning profile implicit rules (`tuning-profile` fixture equal) and the Show Matches engine port (`drc_rules.matches`). Rows `tuning_profile_track_geometries` and the implicit rules row done.

(c) properties-2: group Position is masked by KiCad, so no accessor. Position X and Y rows done.

(d) erc: `extra_units` and `unit_value_mismatch` rows done on a unit test (the CLI does not call `CheckAnnotation`).

(e) drc-rule-editor: the Show Matches button, in `setup/rule_editor`.

(f) Orchestrator items 1 to 4 of 02:10: all four are order differences, not wrong results. The sorted violation blocks of the three DRC reports are equal (24, 103, 477 blocks). The ERC difference is `multiple_net_names`, a proven pointer-order type (`std::set<SCH_ITEM*> m_drivers`). `cli-jobs-compare jobset`: 70 cases, 66 equal, 4 equal apart from the order, 0 different.

Drive C: 53 to 60 GB free during the round; my build directory lost the `debug` tree (2.1 GB) and 84 old binaries (0.7 GB) at 01:20.

### 2026-11-19 19:50, steps a to e (model `claude-sonnet-5-5`)

Heads: engine and docs at `77587ceb` plus the ui-checks commits to `HEAD` of the branch; `dev-next` merged at 17:07 (the four colliding tests are fixed there). Drive C: the `debug` build directory is deleted (orchestrator, 19:26); every build and test since runs in `release`.

(a) ui-checks slice 2, done (`ui-checks.md`, "Slice 2"). Exclusions with comments, the right-click menus, severity of a test, delete one or all markers, save report, all as engine commands over the project file, with the lists following the file after every change (undo and redo too). App tests (release) after the merge: 95 passed, 0 failed; the saved report test equals the `erc.report` query in both formats. Snapshots judged by eye in `D:/kelvin/snaps/checks/` (`s2-*`, `s2b-*`, 1x and 2x).

(a2) ui-checks slice 2b, after the orchestrator's review of the menu scene (`ui-checks.md`, "Slice 2b: triage"): the menu scene opens at the row; the menu takes the width of its longest label (280 to 440 points) and has shorter labels; a run of two or more markers of one rule has a header with the count, and each row shows the reference first, then the part of the message that tells it from the others; marker rows are focusable (Rune gives the Menu key and Shift+F10 the row's menu). Faults found in my own snapshots and corrected: the "Delete exclusions too" button was cut off; the reference column was ragged; the severity word of an excluded marker broke the common prefix; a three-letter reference was truncated.

(b) `FootprintNeedsUpdate` ported (`pcb/drc/footprint_needs_update.rs`, first line names `drc_test_provider_library_parity.cpp`; `PCB_SHAPE::Normalize` is now `EdaShape::normalize`, shared with `normalize_item`). `library_parity.rs` loads the library footprint and reports `lib_footprint_mismatch`; a library file that does not parse gives "not found in library", as KiCad's `catch`. Gates: `drc-compare` 301 boards equal, 0 different, 6 without an oracle, 0 errors, 614 s (the run of 6ae3c562 took 552 s; the machine ran other lanes, so the 11 % is not a measure of the next item); `cli-jobs-compare "pcb drc" sonde`: 8 of 8 equal; `multichannel`: 2 equal and 6 equal apart from the violation order (the 81 `lib_footprint_mismatch` markers now equal). One case stays open: an item whose orientation change the port does not do (a footprint with a text box, target, image, table or barcode in a changed orientation) gives no mismatch marker (`footprint_needs_update` returns `None`).

(c) Layer limits. Surprise: KiCad 10.0.8 does not limit the layer choices in the property registrations; `PCB_PROPERTIES_PANEL::updateLists` (`widgets/pcb_properties_panel.cpp:651`) sets them at run time: the enabled layers for `BOARD_ITEM` and `PCB_SHAPE` "Layer", the enabled copper layers for `BOARD_CONNECTED_ITEM` and `PCB_TUNING_PATTERN` "Layer", `PAD` and `PCB_VIA` backdrill must-cut layers, and via "Layer Top" and "Layer Bottom". `item.properties` now lists these choices and `item.set` refuses others (`properties::layer_limit`, `Cx::enabled_layers`). The app's `shell/props.rs` has its own `copper_only` for the same list; lane `shell` may call `properties::layer_limit` instead. Unit test `layer_properties_take_the_layers_that_the_properties_panel_offers`. Gate `pcb-edit-oracle 1 2000` (release, 3,127 s): sequences 2,000, files equal 1,900, equal after KiCad's reload order 67, equal after a reload 23 (before: 44), tuning patterns on mixed layers 7, different 0 (before: 2); unconnected equal 1,969, different 18 (as before); kicad-cli failures 9 (the same crashes); errors 0. The 21 reload cases of `item.set` Layer are gone.

(d) `cli-jobs-compare "pcb drc"` on the clean reference tree at `77587ceb`: 73 cases, equal 55, equal apart from the violation order 17, different 1 (openair-max `--refill-zones --save-board`: the last digit of zone fill points, zone filler), 196 s. Before: 48, 12, 13. Ledger rows set: `06-drc.md` lines for `lib_footprint_mismatch`, `library_parity`, and the parity row `done`; `01-cli.md` `pcb drc` updated.

(e) `ToolBase: Send`. In `libeval`, `pcb/expr` and `pcb/drc` every `Rc` is now `Arc` (the list of lane `board`), `Comparison` and `FuncCall` are `Send + Sync`, the deferred closures and the error callbacks are `Send`. `Value` kept its lazy state in `Cell` and `RefCell`, which an `Arc<Value>` cannot hold, so the number, the text and the deferred closures are behind `Mutex` (a behaviour change of none: the same values in the same order). A compile-time assertion in `pcb/drc/cache.rs` makes `Value`, `FuncCall<PcbExpr>`, `LayerChoices`, `NetClass`, `ComponentClass`, `ShapePolySet` and `DrcRtree` `Send + Sync`, so a later `Rc` in them fails to compile. The `unsafe impl Send for ToolBase` stays, for the references into the owner (`&BoardRules` has `RefCell` fields); the comment of the impl states that. Tests (release, `-p kelvin-engine -p kelvin-cli -p xtask --no-fail-fast`): 1,519 passed, 0 failed, 2 ignored. Cost: an uncontended mutex lock for each read of a rule `Value`; the DRC gate above took 11 % longer on a loaded machine, not measured alone.

Reference tree: `git -C D:/kelvin/ref/kicad status --short --ignored` printed nothing after each gate (one stray `v_i_sources.kicad_prl` appeared at 17:34 for under a minute while another lane ran; it was gone at the next check).

Next: see "Next steps" below.

### 2026-11-19 16:45, takeover base (model `claude-sonnet-5-5`)

Branch `t3/lane-checks-continuation`, worktree `t3-b3f9efd7-8c516458ebbcce11`. The earlier agent stopped on 2026-11-19 at 07:28. `git merge --no-ff t3/port-checks-lane` (head `92f2341b`, 2 commits that were not on `dev`) merged without conflict at `f70b39fe` (29 files). The old worktree `t3-0facbc18-fb68a859614e992c` had no uncommitted file; nothing there was touched.

Tests at `f70b39fe` (debug, `-p kelvin-engine -p kelvin-cli -p xtask`, log `D:/kelvin/tmp/checks-base-test.txt`): 1,508 passed, 4 failed, 2 ignored (engine library 1,383 passed, 4 failed, 2 ignored; every other binary passed). The 4 failures are `core::drawing_sheet::tests::every_scripted_change_of_every_sheet_writes_a_stable_file_and_undo_gives_back_the_bytes`, `project::manager_tests::every_stock_template_creates_a_project_by_kicads_rules`, `project::manager_tests::the_default_template_and_a_plain_project`, `project::pcm_tests::a_repository_on_disk_caches_and_its_packages_prepare`. Each writes to a fixed folder under `D:/kelvin/tmp` (`kelvin-ds-core-script`, `project-manager`, a pcm cache), and other lanes run the same tests at the same time. Run alone (`cargo test -p kelvin-engine --lib -- <the four names>`), all 4 pass (9 passed with the sibling tests of the two modules). So: 1,512 pass when no other lane runs them; the four tests are not safe to run beside another lane. App tests (`cargo test --release -p kelvin-app`) run with the slice 2 changes below.

Next: (a) ui-checks slice 2, (b) `FootprintNeedsUpdate`, (c) layer limits of track and via properties, (d) `cli-jobs-compare pcb drc` again, (e) `ToolBase` `Send` soundness.

## For the orchestrator

- 22:00: `api_kitchen_sink` B.Cu (finding of 21:32): not zone fill. `zones-compare api_kitchen_sink` is equal (4 zones). The region is a reference image on B.Cu (`(image (at 79 138.5) (layer "B.Cu"))`): KiCad's plotter does not plot `PCB_REFERENCE_IMAGE` ("Not plotted at all", `plot_brditems_plotter.cpp:732`), and `pcb_snap --plot` drew it. `--plot` now hides `LAYER_DRAW_BITMAPS` (`94657604`). `pcb-scene-compare api_kitchen_sink` 7 of 7 (was 6 of 7); the full gate: 196 passed, 14 failed, all on silk, fab or Edge.Cuts (microwave, multichannel_mixer x2, One-Air-Max F.Fab, RoyalBlue54L-Feather x2, StickHub, tinytapeout-demo x2, vme-wren, issue11814 F.SilkS, issue18142 Edge.Cuts, and others); no copper layer fails. Those are text and outline rendering, not zones: lane render's rows. Merged `dev` `386b25f8` (`d39cdb52`).
- Zone 223 (issue11814): the KiCad clip rectangle is 915 um wide where Kelvin's is 1,025 um (both sides 55 um narrower), though `best_width_ratio` 1, `max_width` 2 mm and the pad size 1.025 x 1.4 mm give 1,025 um by the source of 10.0.8. A, B, D equal. Not found by reading; the next step is a reduced board with that footprint run through `C:/kelvin-build/kcli`.
- 21:35: merged `dev` `2c643aab` (`8f951a79`). Reading of the two priority commands: `zone.set_priorities` (lane shell, absolute numbers from the Zone Manager OK) and `zone.move_priority` (mine, relative: top, up, down, bottom, with the `needs_refill` list) do different work; both stay. Zones finding: the teardrop and fill part of `issue11814` is down to 1 real zone (223, a roundrect pad rotated 90 degrees: the clip rectangle side of Kelvin lies 55 um further out than KiCad's; D, A, B equal; cause not found yet); the other 7 differences in the gate are priority shifts that follow from zone 223. The gate wrongly counted closing-duplicate points; fixed. Added to the zones plan from the orchestrator (21:32): `api_kitchen_sink` B.Cu region 47.9 mm2 at (70.64, 131.73) mm; check with `zones-compare` first.
- Plan for the engine side of zones and router (written 2026-11-20 20:35, order of 20:20; done so far: zone commands `zone.merge`, `zone.duplicate`, `zone.move_priority`, `zone.unfill`, `zone.fill_selected`, 9 rows of `02-actions-pcb.md`; tuning pattern position; Length report row). By weight:
  1. Zone filler (XL, `zones-compare` boards 143 equal, 4 different): (a) trace the 1 nm vertex differences on `issue14559`, `issue11814`, `One-Air-Max`, `teardrop_qfn_thermal_pad_zone`; (b) the dimension knockout (`updateGeometry` of dimensions in the engine; today only the renderer builds it); (c) oracle for the 26 largest boards, one `kicad-cli` at a time; (d) the rest of `test_zone_filler.cpp` (1 of 60 cases ported).
  2. Router (XL, from `git show t3/footprint-editor-tools:docs/progress/router-board.md`): the differential pair session step (the placer is ported, the engine has no step), `RouteSelected`, footprint drag with pads as solids, `m_TrackDragAction`; the adapter's grid helpers (`AlignToSegment`, `AlignToArc`).
  3. Teardrops (L): `BOARD_COMMIT::Push` updates stale teardrops (`RemoveTeardrops`, `UpdateTeardrops` with dirty lists); today only the full rebuild exists.
  4. Zone utilities (M): the outline fix and the undo helpers of `zone_utils.cpp`; `Batch autoroute entry` (`Autoroute`, M): check whether KiCad 10.0.8 has a reader.
  5. `pcb-edit` engine rows that lane board has not started, when 1 to 4 are done or blocked.

- 20:15: merged `dev` `3ba682e7` (`41baa549`, no conflicts, not built). Drive C 21.1 GB free: I start no build. `Pad::is_entered` still does not exist in the model (checked after the merge), so the two PCB_SHAPE rows stay blocked. No open row of lane checks can be worked without the app or another lane. `ok/checks` stays at `6806fdf1`; the merge of `dev` needs one `cargo te`, `ti`, `to` and `comments` run when drive C is above 21 GB.

- Remaining in lane checks (2026-11-20, each with its reason): (1) 7 property accessors "incomplete" (footprint, group and tuning pattern position, orientation, layer, lock): they move children, which only the command layer (`core/pcb_property.rs`) reaches; (2) PCB_SHAPE "Number Box" and "Thermal Spoke Template": wait for the pad edit mode of the footprint editor (lane board); (3) DRC "Length report" `REPORT_AUX` log lines: `DrcRun` has no log reporter, and no gate compares them; (4) interactive courtyard clearance: the engine part is ported; the caller (move tool, `m_ShowCourtyardCollisions`, highlight) is app work; (5) ERC `bus_to_net_conflict` of `erc_test_dynamic_power_symbol_subsheet`: KiCad names an item by heap address, no port can follow it; (6) ERC marker navigation: UI; (7) 22 DRC rule editor rows (bitmaps, syntax help, overlay panel polish): the user directs the polish phase. Nothing else open in `06-drc.md`, `07-erc.md`, `10-properties.md`.

- Finding on `nets` (from-to length): cause found and gate fixed. KiCad's from-to path search (`uniquePathBetweenNodes`) takes the first path in `CN_ITEM::m_connected` order, which is sorted by heap address, so a loop of tracks gives a different path (and length) per run. I reproduced 25.3058 and 25.3105 mm in Kelvin by shuffling that order. Fixture header `# path-chosen: <rule>` masks `actual N mm` for the named rules in both reports (`xtask/src/drc_rules.rs`); `nets` equal, 33 of 33 fixtures equal. The gate compares violations as a set, so the changing report order does not matter. Details in `drc-misc.md`. `ok/checks` set after `cargo te`, `ti`, `to` and comments passed on the merge of `dev` `d833bd62`.

- 19:16: scratch and KiCad settings rules in force (merged `dev` at `d833bd62`; `TMP=TEMP=C:/kelvin-build/tmp-checks`; gates use `C:/kelvin-build/kicad-config`). `ok/checks` moved to `2a8d737d` (merged `dev-next` `216ff80c` plus docs; `cargo te` 234 s, `ti` 100 s, `to` 164 s, comments 0 forbidden).

- Heavy gates in the debug profile (2026-11-20, tree `f9a1f383`, 8 cargo jobs, other lanes building at the same time, so the times carry noise): `cargo xtask drc-rules` (33 fixtures) 119 s with the build; `cargo xtask erc-compare` (all 423 schematics) 636 s with the build (exit 1: the known `erc_test_dynamic_power_symbol_subsheet` difference); `cargo xtask drc-compare` (301 boards, 6 without an oracle) 2,423 s, equal 301, different 0. The gate time is the kicad-cli runs and the DRC runs; the build part is under 250 s. The full `drc-compare` is the longest part of my slice; for the loop I give one board (`drc-compare <name>`) and run the full set once per slice. I did not measure `opt-level = 1`; with the full set at 40 minutes it would likely pay back, but I leave the profile change to the orchestrator because it changes the build time of every lane.

- Debug loop times (2026-11-20, after the merge of `ca4b6b51`, `C:/kelvin-build/target-checks`, 8 jobs): first build after the merge plus `cargo te pcb::drc::tests_clearance::interactive`: 177 s. Edit of `sch/erc/tests.rs` to a one-test result: 36 s. Edit of `pcb/drc/matched_length.rs` to a one-test result: 35 s. The two short loops used a file touch, not a content edit.
- Full runs on the merged tree: `cargo te` 267 s (1,649 passed, 2 ignored), `cargo ti` 180 s, `cargo to` 165 s (app 191, cli 17), `cargo xtask comments` 17 s. Drive C 60 GB free, build directory 3.6 GB.

- `ToolBase: Send` (order e): done in `libeval`, `pcb/expr`, `pcb/drc` (see Report 2 of 19:50). The `unsafe impl` stays; its comment now names what it still relies on (the references into the owner) and what the compiler now checks (`pcb/drc/cache.rs`). If the 11 % longer `drc-compare` shows again on a quiet machine, the `Mutex` in `libeval/value.rs` is the place to look (an atomic for the number and a flag for "no deferred closure" would remove most of the locks).
- `shell/props.rs` (lane `shell`) has its own `copper_only`; `properties::layer_limit` is the same table for the engine and can replace it.
- Shared files changed with the smallest edit: `palette/menu.rs` (menu width from its labels), `shell/mod.rs` (scene names), `pcb/footprint.rs` (`cmp_drawings` and `cmp_pads` are `pub(crate)`), `core/pcb_transform.rs` and `pcb/shape.rs` (`EdaShape::normalize`), `router/pns_tool_base.rs` (the SAFETY text only).

- The four tests above write to fixed folders in `D:/kelvin/tmp` and fail when two lanes run them at once. A fix is a per-process folder (`TMP`/process id) in each test; they belong to `project` and `core::drawing_sheet` (lane shell and lane output?). Not changed here.

## Step 0 (2026-11-18): lane base

Merged in this order with `git merge --no-ff`:

| Scope | Branch | Head | Conflicts and what was done |
| --- | --- | --- | --- |
| drc-clearance | `t3/drc-clearance-providers` | `bbb0123` | `text_polygons.rs`: two ports of `PCB_TEXT::TransformTextToPolySet`; kept the zones one (buffer, knockout flag), the solder mask provider calls it. `acc_pcb.rs`: kept dev's zone `Layer` accessor with its setter; the shared getter now follows `ZONE::GetLayer`. `xtask/src/drc.rs`: kept the longer error line. |
| drc-misc | `t3/implement-drc-misc-providers` | `ee0dfbd` | `drc/mod.rs`, `drc/registry.rs`: both provider sets, every provider registered with its `run`. `xtask/src/drc.rs`: kept `drop_capped_threaded` and `private_copy`. After the merge `zone_connections.rs` read `CN_ITEM::net(pcb)`; dev caches the net, so it calls `net()`. |
| properties-2 | `t3/port-properties-2` | `ee11f5f` | dev and the branch renamed one barcode text helper differently; kept dev's `simplified_text_shape`. |
| erc | `t3/erc-export-compare-gate` | `c658d2e` | none |
| drc-rule-editor | `t3/drc-rule-editor` | `d0f6948` | `core/commands.rs`, `core/mod.rs`, `core/design.rs`, `core/commit.rs`: both sides kept (the resolution of the saved branch `drc-rule-editor-merge-523f5ac`). |

WIP commits: only drc-clearance ended with one; see `docs/progress/drc-clearance.md`, section "Step 0". The properties-2 barcode setters (`de09740`, "not yet built") build, and their 4 tests pass.

After the five merges: `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` 1,062 passed, 0 failed (engine library 1,010); `cargo test --release -p kelvin-app` 6 passed. The rule editor draws on the merged app (`D:/kelvin/snaps/checks/base-rule-editor-hole-size.png`, judged: the hole-size rule shows read-only with its file text).

Then `git merge dev-next` (`21a1c0e`, the schematic lane base and the design bar), at `1830c38`. Conflicts: `core/commands.rs`, `core/queries.rs`, `core/mod.rs`, `core/design.rs`, `core/commit.rs` (both sides; the rule file picker writes no document, `Picker::doc` is `None` as for the schematic variants), `core/tests.rs` (both test sets), `drc/geometry.rs` and `drc/misc.rs` (`shown_text` moved to `pcb::text_vars`), `cli/sch_jobs.rs` (the netlist job keeps the ERC annotation warnings and dev-next's variant choice through the new `sch::netlist::with_variant_netlist`).

Lane base head `b085eac`: engine, CLI and xtask 1,217 passed, 0 failed (engine library 1,098); app release 6 passed, 0 failed. Between the merges and this head: 16 KiCad DRC tests ported (see `drc-clearance.md`), and two fixes they found (rule severity `exclusion` reported as excluded; the arc bounding box adds the radius in wrapping `int`).

## Round 1

Scopes in work: drc-clearance and drc-misc, gated together (`drc-compare` covers the types of both).

Done in round 1: the part 2 and part 3 test ports pass; the gate rules for KiCad's thread pool, heap order and random uuids, and the store of other kicad-cli runs (`D:/kelvin/oracle/drc-runs`); fixes for starved thermal names, `fromTo()`, drawing sheet text variables, assertion rule names, text box descriptions, malformed courtyards, the default net code 0, barcode DRC geometry, the parity netlist of multi-top-level projects, the project and its text variables in the DRC job (with legacy `.pro` files), and the triangles of outline glyphs. Details and evidence: `drc-clearance.md` and `drc-misc.md`, section Decisions.

Gates at `2db36af4` (code; later commits are documents): `drc-compare` 301 equal, 0 different, 6 without an oracle, 0 errors; `roundtrip kicad_pcb` 171 identical, 134 legacy, 2 failed (`fakeboard` is not a board; KiCad 10.0.8 ships `teardrop_offcenter_two_segment.kicad_pcb` with trailing text); `pcb-roundtrip` 597 identical, 47 re-save only, 3 rejected by both, 5 different (the five render-cache files), 0 errors, as before; `connectivity-compare` 181 + 120 equal, 0 different, 0 errors; tests 1,232 passed, 0 failed.

## Round 2

Scope done: properties-2 (`properties-2.md`). Barcode setters, `FOOTPRINT.Component Class`, and the merge of the properties-2 target path with pcb-edit's completions in `item.set` and `item.properties`. 7 incomplete accessors remain; each one waits for another lane.

Merge of dev-next `9685d547` and `8ec3e9ef` at `ed34eafa`. Decisions:

- `item.set`: a board item whose property `pcb_property::completes` goes through `pcb_property::set_property` (footprint position, orientation and layer with the children; the group lock). Every other property goes through `item_properties::set_property` and the effects list.
- `item.properties`: `kind` is the file keyword (`item.kind()`, or `pcb_property::child_kind_of` for a board child), and the JSON names the holder.
- The sync lane's `pcb/netlist_reader/` replaces the file `pcb/netlist_reader.rs` of this lane.
- DRC tests fill zones as `KI_TEST::FillZones` does (`fill_zones` in `pcb/drc/tests.rs`, through `zone_fill::with_board_rules`): the board lane's `fill_all_zones` now runs the teardrop update first, as `ZONE_FILLER_TOOL::FillAllZones` does, and KiCad's tests do not.
- `#[cfg(test)]` is back on `mod sch_text_tests` and `mod tests` in `core/mod.rs`.
- The descriptions of `item.set` and `item.properties` keep their line continuations.

Open in drc-clearance and drc-misc (written down with reasons in the scope files): effective shapes of text boxes, tables and dimensions; solder mask rules on track shapes on mask layers; the interactive courtyard provider; the KiCad tests not yet ported.

## Round 3

Scope done: erc pass 4 (`erc.md`, section "Pass 4"). Gate 11 at `a51bba83`: `erc-compare` equal 360, pointer order 58, different 4, no oracle 2 (record before: 357, 56, 9). Fixes: `RunERC` re-resolves drivers before the bus checks (`issue25406`); `ERC_TESTER` builds `m_refMap` in its constructor (4 multi-unit files); the gate masks every `kicad-cli` work directory; the interrupted pass-3 `erc-oracle` run is completed (83 files). New test of `erc::run_dialog`. Ledger `07-erc.md`: 71 done, 8 partial.

Other gates at `d2aaaf0d`: tests engine library 1,234 passed, 0 failed, 2 ignored, all other binaries passed; `sch-roundtrip` 689 identical, 0 different, 0 errors, 2 rejected as newer; `cargo xtask rule-editor` 54 files, KiCad as loaded 50 / 4, every rule edited 43 / 11, Kelvin as loaded 53 / 1.

drc-rule-editor slice 2 (lane brief scope 5): `hole_size` rules show read-only and save unchanged, and the footer names rules that the save merges (both in the stream's slice 2, merged at step 0). Snapshots judged: `D:/kelvin/snaps/checks/round3-rule-editor-hole-size.png` (read-only rule text and notice), `round3-rule-editor-merge.png` (the `mains1` notice), `round3-rule-editor-group.png` (the group header table). Polish items seen: the tree does not scroll a rule that a scene selects into view; the value fields of two condition rows have different widths. Ledger: the action and the group header rows done; the dialog (Show Matches), the rule panel (syntax help) and the base dialog (move up and down) partial.

`drc-compare` at `6ae3c562` (dev-next merged): 301 boards equal, 0 different, 6 without an oracle, 0 errors; every per-type count equals the `2db36af4` record. 9.2 minutes.

Gates at `bff28d24` (release xtask): `roundtrip kicad_pcb` 171 identical, 134 legacy, 2 failed (the same two); `pcb-roundtrip` 597 identical, 47 re-save only, 3 rejected by both, 5 different (the five render-cache files: jetson, RoyalBlue54L-Feather, tinytapeout-demo, issue14549, issue22475), 0 errors; `connectivity-compare` 181 + 120 equal, 0 different, 6 without an oracle, 0 errors. All equal the round 1 record.

`core-fuzz` at `bff28d24`: boards 215 files, 10,750 steps, 0 failures; schematics 45 files, 2,208 steps, 1 failure on `issue24442.kicad_sch`. The failure is in the harness, not in the engine: the preview check applied the batch and then called `undo`, but an apply that changes nothing pushes no undo entry, so the `undo` took back the step before. Here an `item.autoplace_fields` of texts changed nothing, the `undo` removed the text that the step before added, and the next call refused that text's id. Fixed at `6e2af610`: the check undoes only when the apply advanced the revision. Also at `ae442a62`: a refused batch that changes the design now names the error and the first changed line. Debug `core-fuzz eeschema` after the fix: schematics 27 files, 1,350 steps, 0 failures; boards 7 files, 350 steps, 0 failures.

Release `core-fuzz` at `ba4a5804` (the fix included), whole corpus: schematics 45 files, 2,250 steps, 163 rejected batches, 282 previews, 0 failures; boards 216 files, 10,800 steps, 480 rejected batches, 1,203 previews, 0 failures (not fuzzed: 28 without items, 54 not identical in pcb-roundtrip, 9 over 4,000,000 bytes); 1 board whose text depends on list order (`reverse_via`, reported, not a failure). The board of `issue24442` counts again: a schematic failure ends the fuzz of its project.

`properties-sweep` of schematics and symbol libraries at `bff28d24`: 422 + 44 files, 0 failures (`properties-2.md`).

## Round 4

Orchestrator, 03:40: work every row of the lane's scopes that is not `done` (06-drc, 07-erc, 10-properties, the rule functions of 13-core, component classes in 12-programs, `pcb drc` and `sch erc` in 01-cli), then the engine side of ui-checks; report after each slice.

Merged dev-next `72dbd027` (fast-forward); tests: engine library 1,265 passed, 0 failed, 2 ignored, every other binary passed.

Slice 1, gate `drc-rules` (`drc-misc.md`, section "Gate drc-rules"): 18 fixtures, equal 18. It proves every rule function with items that match, the providers and constraints that no corpus board reaches (track angle, segment length, via count, micro via drill), the checks that KiCad ignores by default, and a hand-written board for crossing tracks, disabled layers, PTH pads without holes and holes in courtyards. Ledger: 06-drc 16 rows `done`, 2 `partial` (paste margins); 13-core 23 rule function rows `done`, `enclosedByArea` `partial`; 12-programs component classes `done`.

Merged dev-next `2cbb712b` at `a9b74c54`; tests at `a9b74c54`: engine library 1,300 passed, 0 failed, 2 ignored, every other binary passed; `drc-rules` re-run: equal 18, different 0, errors 0.

Slice 2, `kicad-cli pcb drc` and `sch erc` (`1bd0f0ec`, `c10f5fa3`). `cli_jobs.rs` has 8 option sets for `pcb drc` (default; JSON, all severities, inches; a missing board; errors in mils; JSON warnings and exclusions; JSON with `--schematic-parity --exit-code-violations`; JSON with `--all-track-errors -D KELVIN_TEST=1 -o out/drc-${KELVIN_TEST}.json`; JSON with `--refill-zones --save-board`) and 6 for `sch erc` (default; JSON, all severities, exit code, mils; a missing schematic; errors in inches; all severities in mils to `-o`; JSON warnings and exclusions with `-D` in the output path). Fixed:

- `-D` reaches `JobBase::path_variables` of every job (`PROJECT::ApplyTextVars` before `GetFullOutputPath`) and the text variables of the DRC board and the ERC schematic.
- The ERC report writes wire lengths in its units (`Describer` takes the report's units).
- The DRC job saves the local settings before it loads the board (`LoadBoard`), reports an unreadable board as "Unable to open <path> for reading.", names the board file in the report (`GetFullName`), and prints "Schematic parity tests require a fully annotated schematic." after the fetch failure.
- `V2::squared_distance` wraps as KiCad's `extended_type` arithmetic does; the diff pair provider panicked on StickHub in the debug build.

Gate `cli-jobs-compare` (debug build of `c10f5fa3`, logs `D:/kelvin/tmp/checks-clijobs-*.txt`): `pcb drc` 48 equal, 25 different of 73 (before: 2 equal of 23); `sch erc` 58 equal, 2 different of 60 (before: 28 of 30). Every option set is equal on at least four projects. The differences:

- microwave, 6 cases: KiCad reports `shorting_items` where Kelvin reports `clearance` (CheckNetTies is not ported). Corrected in slice 4: microwave has no net-tie footprint; the two reports hold the same violations in another order.
- sonde_xilinx, 6 cases: KiCad's one violation is `lib_footprint_mismatch` (`FootprintNeedsUpdate` is not ported).
- multichannel, 7 cases: 103 against 22 violations: `lib_footprint_mismatch`, clearance and other checks. Corrected in slice 4: the 81 extra violations are all `lib_footprint_mismatch`.
- openair-max, 6 `pcb drc` cases: the same violations in another order. Two kicad-cli runs on the same copy give two orders (`D:/kelvin/tmp/checks-oa/run1.rpt`, `run2.rpt`), so no Kelvin order can equal KiCad's report bytes. The `--refill-zones --save-board` board also differs in the last digit of zone fill points (zone filler, board lane).
- openair-max, 2 `sch erc` cases with all severities: one `multiple_net_names` marker names PGND power symbol #PWR091 as its driver where KiCad names #PWR066.

ERC files that lane output found different in its corpus run (orchestrator, 04:42; `D:/kelvin/oracle/erc-work/differences.txt` of 04:16), to fix in the ERC slice:

- `qa/data/eeschema/erc_test_dynamic_power_symbol_subsheet` (2 lines) and `issue17870` (6 lines): the same violations, but another item of the same subgraph is named. `bus_to_net_conflict` names Hierarchical Label 'REF_NODE' in KiCad and a horizontal wire at (52.07, 56.515) in Kelvin; in issue17870 it names the wire at (92.71, 59.69) in KiCad and the one at (105.41, 59.69) in Kelvin. `pin_not_connected` names #PWR02 in KiCad and #PWR01 in Kelvin, and `wire_dangling` names another second wire. Cause: the order of the items of a subgraph (KiCad adds them in the order of the screen's R-tree; Kelvin in another order), the open row of `pin_not_connected` and `bus_to_net_conflict` in 07-erc.md.
- `qa/data/eeschema/netlists/video/graphic` (3 lines) and `rams` (2 lines): the markers of `ercCheckHierSheets` for the hierarchical labels of the root sheet ("cannot be connected to non-existent parent sheet"). graphic has 63 such labels: KiCad marks 61, Kelvin 58 (CADCLK, CDACLK and CLAMP at x 374.65 are only in KiCad's report). rams has 15: both mark 12, but KiCad marks WRAM- where Kelvin marks RAS7-. KiCad's check marks every label of the screen and `SHEETLIST_ERC_ITEMS_PROVIDER` drops only markers of equal position and key, so the cause is still to be found (the labels that the load keeps, or the keys of the dropped markers).

Build directory: delete stale artifacts (the orchestrator's `find ... -newermt` command for `C:/kelvin-build/target-checks`) after each merge of dev-next that changes `Cargo.lock` and at the start of each slice. Done at 04:40: 4.5 GB to 3.4 GB; the release `kelvin.exe` of 2026-11-17 and `canvas_spike` deleted.

Slice 3, the engine side of ui-checks (`c10f5fa3`, `1c88de43`, and the dev-next merge after them):

- `rc_tree.rs` ports `RC_TREE_MODEL`: a marker node per item of a provider (at most 1,000), with the "Error: ", "Warning: ", "Excluded error: " and "Excluded warning: " texts, one item node per non-nil item id, and the comment node of an excluded marker; `next_marker` and `prev_marker` as `NextMarker` and `PrevMarker` (none past either end; with no selection, the first and the last); the page titles with `N+` when a test stopped at its error limit.
- `pcb/drc/marker_list.rs` (`DIALOG_DRC`): the violations, unconnected items and schematic parity pages ("not run" without the parity test), the error, warning and exclusion badges over all three pages, the overflow flags of `updateDisplayedCounts`, and the ignored tests (" • " and the title). `sch/erc/marker_list.rs` (`DIALOG_ERC`, `ERC_TREE_MODEL::GetValue`): the violations page with item texts of each item's sheet, the badges, and the ignored tests.
- `core/checks.rs`: queries `drc.markers`, `drc.report`, `erc.markers`, `erc.report` (severity filter, units, all track errors, parity with the saved schematic file), and commands `drc.exclude` (with a comment), `drc.include`, `drc.set_severity`, `erc.exclude`, `erc.include`, `erc.set_severity`. The DRC runs on a copy of the open board with the unsaved text of the rule file (`DrcEngine::with_rules_text`) and the drawing sheet; the ERC runs `run_dialog` (with the annotation check) on the open schematic. The commands change the project file through `Commit::edit_project` (lane shell, on dev-next), so they undo, and the save writes `drc_exclusions`, `erc_exclusions` and `rule_severities` as KiCad's `PARAM_LAMBDA` writers do: a sorted list of `[key, comment]` pairs and an object of severity names. `CheckSettings` writes only the parts that a command changed.
- Tests (`core::checks_tests`, `rc_tree::tests`, 7 passed): `drc.report` in JSON equals the file of the DRC job on pic_programmer; an exclusion with a comment turns a warning into "Excluded warning: ", moves one count from warnings to exclusions, leaves the default filter, undoes to the same lists, saves as `[[key, "checked by hand"]]`, and loads again; `lib_footprint_issues` set to ignore leaves the pages, joins the ignored tests and saves as "ignore"; an unknown test is refused; `erc.report` equals `json_report_file`, and an ERC exclusion and its removal.

Decisions: the commands undo (Kelvin's command core undoes every command; KiCad's dialog does not undo an exclusion). The queries do not refill zones (KiCad's dialog option refills the board itself; `zone.fill` does that here). Deleting markers has no command: the queries run the checks again each time, and no marker is stored. "Exclude all violations of this rule" is not ported. The app's own ERC input (`crates/app/src/shell/checks.rs`, `erc_input`) duplicates `with_erc`; ui-checks moves the app to the queries.

Slice 4 (`2751ea52`, `c7bcc90c`; dev-next `62f3548a` merged at `1a618484`):

- The four ERC files (`erc.md`, section "Pass 5"). The cause is the same for all four: `CONNECTION_SUBGRAPH::m_items` is a `std::set<SCH_ITEM*>`, so the item order of a subgraph is the heap-address order. KiCad's own runs differ: graphic 4 runs, rams 16 runs (4 outcomes), issue17870 16 runs (16 outcomes). Kelvin's report equals a KiCad run on graphic and rams, and each of its three choices on issue17870 occurs in some run. `erc-compare` now matches a proof run type by type. Result: graphic, rams and issue17870 are "pointer order"; `erc_test_dynamic_power_symbol_subsheet` stays different (4 KiCad runs agree on the label; the choice is the heap layout of two object sizes, which no port can follow).
- `CheckNetTies` in the DRC footprint checks (the footprint editor's port, now with a footprint index); `IsNetTie` as KiCad has it (a group that is not empty).
- Correction of slice 2: microwave has no net-tie footprint. Its 6 `pcb drc` cases hold the same violations as KiCad in another order, and KiCad's order changes between its own runs (3 runs on `D:/kelvin/tmp/checks-mw`: runs 1 and 3 agree, run 2 swaps two). The 81 extra multichannel violations are all `lib_footprint_mismatch`.
- `cli-jobs-compare`: a `pcb drc` report with the same violations in another order (text report: the blocks of each section; JSON: the three arrays as sets) counts as "equal apart from the violation order".
- Gates. Tests at `1a618484`: engine library 1,375 passed, 0 failed, 2 ignored; every other engine, CLI and xtask binary passed. `erc-compare` gate 12 at `e4ae89ec`: equal 360, pointer order 61, different 1, no oracle 2 (before: 360, 58, 4). `drc-rules net-ties` (new fixture): equal 1 (1 `shorting_items` with the polygon and pad 1 on both sides). `drc-compare` on the 11 corpus boards with net-tie footprints: equal 11. `cli-jobs-compare pcb drc` as run: equal 5, order 6, different 62 of 73; 49 of the 62 differ only by the stray `.kicad_prl` below; without them 48 equal, 12 order (microwave 6, openair-max 6), 13 different (sonde_xilinx 6 and multichannel 6: `lib_footprint_mismatch`; openair-max refill-save: zone fill points). Log `D:/kelvin/tmp/checks-pcb-drc.txt`.
- The reference tree holds 190 stray `.kicad_prl` files, written 04:42 to 04:44 by `xtask text-vars` (it runs `kelvin sch export svg` on `D:/kelvin/ref` through `cli::execute`; `finish` calls `open_project`, which writes the default local settings). Reported to the orchestrator with the fix; nothing deleted. Until they are gone, every `cli-jobs-compare` board case shows "file only kicad: <name>.kicad_prl", because the cached KiCad runs predate them.
- Orchestrator, 06:10: it deleted the 190 files (rule 16 of `lanes.md`), and lane schematic fixes `xtask text-vars`. `cli-jobs-compare pcb drc` again at `158fc630`: equal 48, equal apart from the violation order 12, different 13 of 73, as predicted. `xtask/src/drc_rules.rs` runs `cli::execute` only on the private copy that `Fixture::prepare` makes under `TMP/drc-rules/kelvin`. `erc_test_dynamic_power_symbol_subsheet` stays "different" with its reason.

Slice 5, ui-checks slice 1 (`docs/progress/ui-checks.md`): the checks panel runs the engine's DRC and ERC path on a thread with a port of `PROGRESS_REPORTER_BASE` (phases and cancel), KiCad's three DRC options, the pages as tabs with their counts, the severity filter with badges, F8 and Shift+F8, and the markers on both canvases. The app's own run code is removed. Tests: engine `reporter_cancels_and_filters_after_the_run`; app `the_panel_lists_what_the_queries_list_and_steps_through_the_shown_page`, `a_cancelled_check_keeps_what_it_found_and_says_so`. Snapshots judged in `D:/kelvin/snaps/checks/`.

Next steps (rewritten after ui-checks slice 3, 2026-11-19 evening):

1. ui-checks is done: slices 1, 2, 2b and 3 are in `docs/progress/ui-checks.md`. Open items there: the Visual tab of the footprint and symbol compare, the bus-syntax-help ERC entry, `Fix violation`, marker path shapes, DRC phases inside a provider. Each is recorded with its reason.
2. `FootprintNeedsUpdate` and the layer limits of track and via properties are done (`footprint_diff.rs`; `properties::layer_limit`, `LayerLimit::EnabledCopper`).
3. Start the next round at scope 1 (drc-clearance) of `docs/briefs/lane-checks.md`, then drc-misc, properties-2, erc, and slice 2 of drc-rule-editor (the dialog under `crates/app/src/setup/rule_editor/`). Work every row of `docs/parity/06-drc.md`, `07-erc.md` and `10-properties.md` that is not done.
4. The other open rows: effective shapes of text boxes, tables and dimensions; mask expansion of tracks; `enclosedByArea` margins; rule file text variables and layer names; ERC rows; the 6 property rows.
5. Procedure that holds: commit before every build; `cargo xtask comments` must print `0 forbidden`; release profile only; one cargo process at a time; keep drive C at 40 GB free or more (45 GB at this writing: prune `C:/kelvin-build/target-checks/release/deps` files older than the last build); a test that writes files uses a folder with its name and the process id.

## Last report

"ui-checks slice 3" (2026-11-19, evening): resolution reports (clearance, constraints, violation), footprint compare (`FootprintNeedsUpdate` with a reporter, shared with the DRC parity test) and symbol compare, as engine queries and panel pages. Gate numbers at the commit "docs: ui-checks slice 3 report": app 124 passed; engine 1,421 passed, 0 failed, 2 ignored; cli and xtask suites pass; `cargo xtask comments` 0 forbidden; DRC oracle 301 equal; reference tree clean. Snapshots, corrected faults, design-slop audit and the differences from KiCad are in `docs/progress/ui-checks.md`, section "Slice 3: done".

Before: "Round 4 slice 4" (2026-11-19, about 06:30): the four ERC files (3 now pointer order with proof runs, 1 open), `CheckNetTies`, the order class of `cli-jobs-compare`, the stray `.kicad_prl` files in the reference tree. Ledger: 06-drc `shorting_items` and the footprint checks provider done; 07-erc `pin_not_connected` done, `bus_to_net_conflict` partial; 01-cli `pcb drc` partial with new numbers.

Before: "Round 4 slices 2 and 3" (2026-11-19 05:20): head `d8523593` + this line; dev-next `1ead06fb` is merged. Tests at `d8523593`: engine library 1,367 passed, 0 failed, 2 ignored; every other engine, CLI and xtask binary passed. `cli-jobs-compare`: `pcb drc` 48 equal, 25 different of 73; `sch erc` 58 equal, 2 different of 60. Ledger: 01-cli `kicad-cli pcb drc` and `kicad-cli sch erc` partial with new notes; 02-actions-pcb Design Rules Checker partial; 04-actions-common Exclude Marker done, Previous and Next Marker partial.

Before: "Round 4 slice 1, gate drc-rules": head `a9b74c54`, `drc-rules` equal 18 of 18.

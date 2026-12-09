# g-rest2 progress

Lane g-rest2, branch t3/g-rest2, packages Prest-04, Prest-05, Prest-08, Prest-06 in that order, one commit each.

## Setup

- Branch t3/g-rest2 from b83877a0d; symlink ~/Honey/kelvin-wt/g-rest2 -> this worktree.
- Read AGENTS.md, gardening-executor.md, gardening-scout.md Hard limits, decisions.md, rest.md Summary/Invariant/Prest-04/05/06/08 in full.
- Builds only via ~/kelvin-build/pc-sh g-rest2 on the Windows PC; pc-sh sets CARGO_TARGET_DIR=C:/kelvin-build/target-v02-g-rest2, TMP=C:/kelvin-build/tmp-v02-g-rest2, KICAD_CLI and KELVIN_OFFLINE=1. Commands also export KICAD_CLI=D:/KiCad/bin/kicad-cli.exe KELVIN_REF=D:/kelvin/ref. No local Mac builds.
- Baseline test counts (PC, cargo test -- --list): xtask 65. kelvin-api baseline taken before Prest-06 edits on the same target dir (api untouched until then).

## Prest-04 (verified on PC, committed separately)

Implemented locally, diff reviewed file by file:

- Deleted 11 repeated oracle-ends-early tests (drawing_sheet, sch_scene, render3d, model3d, model3d_export, board_plot, fp_svg, drc_rules, erc, legacy_lib incl. run_with_limit_stops, import_cadstar_sch) plus erc known-different listing, connectivity boards-refused listing, route_bench net-pick determinism: 14 tests deleted.
- Moved import_eagle_project a_step_that_ends_early (now run_oracle_writing) and sch_edit an_oracle_run_that_ends_early (now run_logged, prefix stays at the sch_edit caller) into oracle_run::tests. Net test count change: -14.
- router test trimmed to only the drc_counts cut-report assert, renamed a_cut_drc_report_gives_no_counts.
- Inlined delegates: kicad_oracle in drawing_sheet/sch_scene (=produce), render3d/model3d/model3d_export (=produce plus "{name}: " map_err, printed strings unchanged); oracle_with in board_plot/fp_svg (=oracle_for inline); run_drc_report/run_erc_report replaced by one oracle_run::run_oracle_json; legacy_lib convert and import_eagle_project run_step inlined as run_oracle_writing with stdout/stderr null set at the call site as the deleted wrappers did; sch_edit finished inlined as run_logged plus "kicad-cli {args} " prefix at run_kicad. Left fab_export::oracle_with and gerber_export::kicad_oracle (different body, not in package).
- New xtask/src/fs_util.rs: ref_dir (KELVIN_REF), kicad_ref (KELVIN_REF/kicad), oracle_root (KELVIN_ORACLE), oracle_dir(name), copy_tree (sync.rs body). Replaced ref_root in import_eagle/import_easyeda/sim (=ref_dir) and netlist/sch/zones/zones_attack (=kicad_ref, sch::ref_root deleted and its importers pcbnew_compare, kipy, pcb_open_save, kipy_wx, symbol_edit, sch_open_save, sch_edit, design_blocks switched to fs_util::kicad_ref); work_root one-liners in drawing_sheet, import_altium_sch, import_cadstar_sch, import_eagle, import_easyeda, import_pads_sch, sch_edit (=oracle_dir with same suffix); oracle_root in netlist/zones (=oracle_dir) and sim (=fs_util::oracle_root, the base KELVIN_ORACLE); copy_tree in bench_app, bench_ax (mod, plugin_check, oracle), sync, weird (callers map io error to String / expect "copy a case file" as their context requires; sync keeps "copy: {error}").
- One copy each: without_new_uuids/quoted_uuids kept in zones.rs (now pub(crate)), deleted from zones_attack; leaves kept in settings.rs (pub(crate)), deleted from settings_migrate; route_bench copy_project deleted, callers use router::copy_project (now pub(crate)).
- Silencers deleted: properties let _ = add (now before.is_some()), zones let layers/let _ = layers, geometry_script let _ = KicadT::PcbPad (import trimmed), session_script appearance unused document/other/elsewhere (signature now (send, token)).
- Kept per package: cli_jobs::copy_tree, package.rs copies, other copy_project fns, netlist::work_root, kipy::work_root, settings_migrate::work_root, fab_export::oracle_root. All folder paths byte-identical joins of the same env values.
- Unused imports removed where the compiler would call them (import_easyeda env, zones_attack HashMap, board_plot/fp_svg Command).

Decisions recorded: fs_util also carries oracle_root() (base) because sim's oracle_root is the base and oracle_dir(name) is oracle_root().join(name); sch::ref_root deleted outright rather than kept as a delegating wrapper, importers updated mechanically.

Verified on PC (~/kelvin-build/pc-sh g-rest2):
- cargo test -p xtask: 51 passed, 0 failed (before 65, after 51 = 65-14; the 2 moved tests reappear under oracle_run::tests).
- Mutations (each restored after, one line each): run_oracle_writing body non_empty_output(output) -> Ok(()) made a_step_that_ends_early fail (unwrap_err on Ok). run_logged arm 0 => Ok(text) -> Err made an_oracle_run_that_ends_early (oracle_run) fail, plus 4 tests sharing run_logged. router drc_counts parse line -> unwrap_or_else empty report made a_cut_drc_report_gives_no_counts fail ("a cut report gives no counts" assertion).
- cargo xtask roundtrip: byte-identical 767, legacy 351, failed 1 (known fakeboard NoRootList). Matches base invariant.
- cargo xtask comments: 0 forbidden in 0 files.
- cargo xtask kicad-cli-check: FAILURE with exactly 1 place, tools/release/macos.sh:32 (a KICAD_CLI= assignment in a shell script). Pre-existing on base b83877a0d: git show HEAD:tools/release/macos.sh has the same line, and neither that file nor xtask/src/kicad_cli.rs is touched here; our diff adds no naming place (count would otherwise rise). Reported, not hidden; not in Prest-04 scope to fix (would touch the release script / allow-list in kicad_cli.rs, which the task forbids touching).
- cargo xtask network-check: 0 attempts, guard active (after cargo test -p kelvin-engine --lib offline: 2 passed, which writes the guard self-test line network-check requires).

## Prest-05 (verified on PC)

- store() now returns io::Result<()> with ? on every create_dir_all/write; done is written last, only after all succeed. publish() renames staged->cache only through store().and_then(...), always removes the staged folder afterwards, and returns the error; the caller pushes "{case}: cannot store the kicad run: {error}" into the gate failures and does not tally the case. The two diff-dump store() calls likewise report into failures instead of discarding.
- Split: JOBS, PCB_PROJECTS, SCH_PROJECTS, project_inputs, library_inputs, cases (now pub(super)), the jobset block, plus FAILING_SET_BOARDS/KICAD_NONDETERMINISTIC (used only there) moved verbatim to xtask/src/cli_jobs/cases.rs (verified line-identical to the original apart from blank separators and pub(super) on cases/JOBSET_FILE). cli_jobs.rs keeps Source/Input/Case/Run and all run/compare/store logic (1072 -> 653 lines). JOBSET_FILE is pub(super) in cases.rs; the one parent use reads cases::JOBSET_FILE.
- oracle_root() in cli_jobs deleted; both uses now crate::fs_util::oracle_dir("cli-jobs") (Prest-04 merged first, as the package directs). Cache layout, key (case.id) and every compared string unchanged.
- Verify: cargo test -p xtask 51 tests: 50 passed, import_eagle a_kicad_resave... failed once under PC contention (its 600 ms limit; spawning cmd exceeded it) and passed on immediate rerun alone (1 passed). Prest-05 touches none of that code. Count unchanged from Prest-04 (51).
- CLI gate cache proof (cargo build -p kelvin-cli -p xtask, then cargo xtask cli-jobs-compare "pcb upgrade" pic_programmer, 3 cases; pre-existing cache entries for plain/force moved aside first):
  - Cold run: exit 0, cases: 3, equal: 3, different: 0, not run: 0; child processes 6 (3 kicad + 3 kelvin).
  - Cached run: exit 0, same totals; child processes 3 (kelvin only; kicad runs loaded from cache). Same verdict with and without cache.
  - Invalidation: removed cache/pcb-upgrade__pic_programmer__plain/done; rerun: same totals, child processes 4 (exactly the plain kicad run respawned), done rewritten. The loader refuses entries without done, so a half-written entry is never served. (Cache key remains case.id per the package's Keep; a different input name is a different key.)
  - Publish failure proof in an isolated KELVIN_ORACLE under TMP with cli-jobs/cache as a plain file: exit 1, three DIFF lines "...: cannot store the kicad run: Cannot create a file when that file already exists. (os error 183)", cases: 3, equal: 0, not run: 3, staged store folder removed, nothing renamed into cache.
  - Moved-aside pre-existing cache entries deleted after the regenerated ones verified (done present); shared cache left with fresh entries for the 3 cases.
- Gates after Prest-05: roundtrip 767 identical / 351 legacy / 1 failed; comments 0; kicad-cli-check same single pre-existing tools/release/macos.sh:32 (count unchanged, so the split adds no naming place); network-check 0 attempts, guard active.

## Prest-08 (verified on PC)

- pcb_oracle loop in xtask/src/text_vars.rs: a failed create_dir_all, source copy, or .status write now prints "{rel}: cannot create/copy/write {path}: {error}" and stops that board with no .done written. The parse-failure branch (.status "parse") follows the same rule, and a failed .done write also prints its error. Success paths write the same files in the same order (.status then .done) with the same stdout.
- Verify: cargo test -p xtask 51 passed. Text-vars gate on demos/cm5_minima/CM5_MINIMA_3 (work dir backed up to TMP first):
  - Baseline and after every step: "text-vars pcb: 1 files, 0 failed (0 not known); 237 KiCad texts, 237 Kelvin texts, 237 matched, 0 KiCad only, 0 Kelvin only", exit 0. Totals unchanged.
  - Cached: pcb-oracle with .done present prints no board line (skip), exit 0.
  - Invalidation: removed .done -> pcb-oracle reran KiCad ("{rel}: 0"), rewrote .status (0) and .done; pcb totals identical.
  - Failure: .status replaced by a directory -> pcb-oracle printed "{rel}: 0" then "{rel}: cannot write D:/kelvin/oracle/text-vars\\pcb\\demos/cm5_minima/CM5_MINIMA_3\\.status: Access is denied. (os error 5)" and wrote no .done (verified absent). Board then restored from the backup copy and totals re-verified identical; shared oracle left as found.

## Prest-06 (verified on PC)

- One pub(super) copy in crates/api/src/pcb/query.rs of hex_bytes, net_names, polygons, chain_points, error_loc, layer, point (arguments form), rect and area; deleted copies in query_geometry.rs and query_zone.rs, query_library::from_hex deleted (format() now uses hex_bytes), query_barcode imports hex_bytes/polygons from query instead of query_zone (parsed_set stays in query_zone), query_item's point(V2) copy deleted.
- Name collision the scout list did not resolve: query.rs already had point(V2) -> Value and the merged arguments form is also named point. Decision: the V2->Value helper is point_json in query.rs (pub(super); query.rs dangling and query_item's 10 call sites use it, matching query_item's existing *_json naming: chain_json/poly_json/shape_json), and the arguments form keeps the name point. Bodies otherwise verbatim.
- hex_bytes uses the safe text.get(at..at+2) body after the odd-length check. For ASCII inputs results are identical for all three former copies (odd length: None in all). The one behaviour difference, per the package: non-ASCII input whose byte offsets land inside a multi-byte char now returns None (callers answer their existing "not hexadecimal" bad_request) where the slicing copies panicked. New test query::tests::non_ascii_hex_input_is_none_instead_of_a_panic pins it (hex_bytes("\u{20ac}a") == None, plus FF00 decodes and odd "abc" is None).
- Kept untouched per package: query_board::chain_points (not in the package file list; its body reads identical but merging it would exceed the named files), query_shape::point/error_loc methods (different receiver and signature). Every error message unchanged.
- Verify: baseline kelvin-api --list count 26; after: 27 (+1 new test, exactly the package's addition), cargo test -p kelvin-api all passed (lib 21 passed, integration 5 passed + 1 ignored). cargo check -p xtask finished clean (6 pre-existing warnings in xtask, none new in api).
- Mutation: hex_bytes text.get(...) -> Some(&text[...]) slicing made the new test panic ("end byte index 2 is not a char boundary; it is inside '€'"); restored, test passes again (1 passed).

## Final state

All four packages committed on t3/g-rest2 in order Prest-04, Prest-05, Prest-08, Prest-06. See final report to the orchestrator for hashes and lines.

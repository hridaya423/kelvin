# Lane interchange

Brief: `docs/briefs/lane-interchange.md`. Branch `t3/interchange-lane-port`. Build directory `C:/kelvin-build/target-interchange`.

Scopes, in round order: import-eagle, import-misc, import-altium, import-easyeda, import-cadstar-pads, ipc-api, vcs. Each scope keeps its own progress file `docs/progress/<scope>.md`.

## Step 0: lane base

Merged with `git merge --no-ff`, in the order of the brief: `t3/import-eagle` (`ffd692b`), `t3/import-misc-formats` (`f3bac97`), `t3/import-altium-pcb` (`b4eba65`), `t3/import-easyeda` (`bab1734`), `t3/import-cadstar-pads` (`2cc3a19`), `t3/implement-ipc-api` (`ef839a8`), `t3/vcs-git-worktree-tests` (`8fd2fdb`).

Shared parts that two or more branches had built, and the one kept:

- The wxLog sink of an import plugin: Eagle's `import::common::wx_log::WxLog` (local time, as wxLog prints it). It gains `warning` (legacy board) and `report`, the port of `WXLOG_REPORTER::Report` (Altium). The `Vec<String>` sinks of import-misc, EasyEDA and CADSTAR, the `Reporter` sink of Altium, and their UTC time stamps are gone.
- The plugin table `PLUGINS` holds Legacy, Altium Designer, CADSTAR, Eagle, EasyEDA Std, P-Cad, in the order of `pcb_io_mgr.cpp`. CADSTAR's `token` field is gone.
- The harness `import-compare`: one clock mask (`mask_clock`, on compare); a plugin is named by its slug or its `--format` value; Eagle's footprint and symbol library kinds; Eagle's v4-uuid mask on atoms; CADSTAR's render-cache check (points within 0.025 mm); `footprint`, `group` and `members` children compared as sets.
- `FoundFont::name` (EasyEDA and CADSTAR both added it): one field.

WIP commits:

- import-altium `b4eba65`: kept whole. The `ÿ` replacement is U+00A0, as in KiCad's source (bytes C2 A0); `set_poly_shape` moves to `pcb.rs` for the regions; a tests module.
- import-easyeda `bab1734`: the two visibility changes (`set_footprint_orientation`, `move_board`) are kept. The EasyEDA Pro draft `import/easyedapro/` (2,195 lines) stays undeclared in `import/mod.rs`; slice 2 of import-easyeda builds it.
- vcs `8fd2fdb`: kept (the remote URL in the `vcs.repository` query); its helpers exist on the branch.

Merge breaks fixed after the seven merges: the CADSTAR QA gate passes a `WxLog`; the vcs size-limit test reads the first line of `%B` (KiCad's snapshot message has no blank line after the title, so `%s` joins the file lines); the two Credential Manager tests are `#[ignore]` (they write to the user's Windows Credential Manager, which the lane rules forbid). Details: `docs/progress/vcs.md`, section "Lane base".

`git merge dev-next` at `ad61fa49` (`8d6162e9`): conflicts in `Cargo.lock`, `crates/cli/src/main.rs`, `xtask/src/main.rs` (both sides kept), `docs/parity/08-formats.md` (dev-next's table with the new Size and Surface columns, plus the CADSTAR row of this lane), `sch/erc/mod.rs`, `sch/plot/resolve.rs` (dev-next), `sch/plot/symbol.rs` (dev-next's local power icon and DNP cross, with import-misc's symbol without a library symbol), `sch/tree.rs` (dev-next's font fix-up, which the legacy reader skips as it skips the first link). `ce25850d`: the importers take `shown_text` from `pcb::text_vars`, where dev-next moved it.

Tests on `ce25850d` (lane base) (`cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`): 1,233 passed, 0 failed, 2 ignored, in 19 binaries. `kelvin-engine` lib 1,114 passed and 2 ignored; `kelvin-cli` lib 14; `kelvin` main 1; `tests/mcp` 1; engine integration tests 101 (barcode 12, font_expand_text_vars 12, font_kicad_tests 6, font_oracle 3, pcb_text_vars 8, plot_unit 13, text_eval_core 4, text_eval_datetime 8, text_eval_integration 6, text_eval_numeric_compat 14, text_eval_parser 13, text_eval_vcs 1); `xtask` 3.

## Now

Round 3, CADSTAR part C3: the schematic load (`CADSTAR_SCH_ARCHIVE_LOADER::Load` and `SCH_IO_CADSTAR_ARCHIVE::LoadSchematicFile`).

Decision of 2026-11-19 06:20, by the orchestrator's note 2 (order by ledger weight): round 3 runs CADSTAR C3 first (it completes the XL row `08-formats` 55), then Altium slice 3 (`.PcbLib` and `.IntLib`, the rest of XL row 37), then PADS (XL), then import-eagle. The open Eagle items weigh less: the project import is M (row 49), and module instances have no corpus file. `create_new_project` of lane shell (`crates/engine/src/project/create.rs`) now exists, so the Eagle project import is no longer blocked.

## Next three steps

1. Round 3, import-cadstar-pads: part C3, then a schematic gate on `qa/data/eeschema/io/cadstar` (private copies, rule 16), then row 55.
2. Round 3, import-altium slice 3 (`.PcbLib`, `.IntLib`), which also gives the two dead-code warnings of `pcb_board.rs` their caller; then PADS.
3. Round 3, import-eagle (project import through `create_new_project`); ipc-api waits for the typed item add and replace of lane `board`. vcs: lane shell calls `tree_entry` and `run_menu` now (`dev` `734b928a`); the four items of the orchestrator's message of 06:58 are in `docs/progress/vcs.md` ("Remaining") for the next vcs round.

## Orchestrator, 2026-11-19 01:12: what the next report must hold (answered in the report of 02:00, below)

- `git merge dev-next` first (dev-next `9685d547` holds this lane's `c0f5f90f` and lanes board and schematic; the orchestrator's message of 00:57 gives `dev` and `dev-next` at `8ec3e9ef`, with this lane on `dev`: 1,313 passed, 0 failed, 2 ignored).
- Rule 14 of `lanes.md` (00:57): each slice report sets the Status and Note of its rows in `docs/parity/` (`done` needs a gate number or a test in the note); do not change the columns Size and Surface; do not edit `docs/parity.md`. The note on `item.set` and `item.properties` went to lane checks.
- `api-compare` on the merged head: say whether a response changed. The orchestrator changed `crates/api/src/board/zone.rs` (`zone_connection_to_proto` and `zone_connection_from_proto` follow `api_pcb_enums.cpp`: `ZCS_UNKNOWN` and `ZCS_INHERITED` give `ZoneConnection::Inherited`) and added `unsafe impl Send for ToolBase {}` in `router/pns_tool_base.rs`, so that `Engine` stays `Send` for the API server and `xtask/src/api.rs`. Keep the server's need for `Engine: Send`.
- On dev-next, `Design::footprint_libraries` and `Design::symbol_libraries` are gone (use `design.library_manager`), and `DocId::Footprint(_)` is a new variant.
- One line per slice reported between 21:00 and 01:12, with its head and gate numbers (the orchestrator's session was down and did not get them): import-eagle slice 2, import-misc slice 1, import-altium slice 1, import-easyeda slice 2 part 1, import-cadstar-pads slice 2 parts A to C1, ipc-api board queries, vcs slice 1, import-eagle project-import plan.

## Note for the orchestrator

The 65 `api-compare` failures on `32f66a0b`, by item type (orchestrator's message of 06:14, note 1). Log: `D:/kelvin/tmp/api-compare-32f66a0b.log`. Each one is in the commit script: an UpdateItems or a delete-and-create, followed by a read back. The API's commit path stages `item.replace` and `item.add` with the item written as board text. The engine then parses that text, and the parse loses what a board file does not hold. In every case the writer and the parser do what KiCad's do: these are not writer or parser faults, and none is in this lane's code. The single fix is an engine add and replace from the typed item, the need of lane `board` (owner of `item.add` and `item.replace` in `core/commands.rs`). The API then calls it in place of the text, as KiCad adds or replaces the deserialized item.

| Item type | Loss | Failures | Boards | Why the text loses it | Where the fix goes |
| --- | --- | --- | --- | --- | --- |
| FootprintInstance (its pads) | the uuid of each custom-shape primitive of a pad | 42 (21 update, 21 delete and create) | 21 | board files hold no uuid for a pad's custom-shape primitive; the parse makes a new one, as KiCad's does | lane `board`: typed add and replace |
| FootprintInstance (its drawings) | the order of the footprint's drawings | 14 (7, 7) | 7 hand-edited boards | the writer sorts drawings with `FOOTPRINT::cmp_drawings`, as KiCad's does; these boards hold another order | lane `board` |
| FootprintInstance | the data of its embedded files | 4 (2, 2) | 2 | the writer writes a footprint's embedded files without data, as KiCad's does; only a whole-board load fills them in (`BOARD::FixupEmbeddedData`) | lane `board` |
| Board text after the update of every item | the same embedded file data, seen in the saved board | 2 | the same 2 | as above | lane `board` |
| Zone | the hatch smoothing ratio | 2 (1, 1) | 1 | the writer leaves it out at smoothing level 0, as KiCad's does; the parse reads the default 0.1 | lane `board` |
| FootprintInstance (its zones) | a rule area's layers outside the board's enabled layers | 1 (update) | 1 | the writer masks a zone's layers with the enabled layers (`format( const ZONE* )`), as KiCad's does | lane `board` |

Rule 16 check (orchestrator's message of 06:11), on `a998254a`: both direct calls of `kelvin_cli::cli::execute` in this lane run on private copies only, so neither needs `execute_in_reference`.

- `xtask/src/import_compare.rs:275` (`run_kelvin`): the argv names the file that `stage_input` copied into `$KELVIN_ORACLE/import-<format>/work-kelvin/`, with the `.csa` files of a CADSTAR symbol library folder beside it. The work directory is deleted after the run. `run_kicad` does the same in `work/`.
- `xtask/src/import_misc.rs:126` (`compare_legacy_schematics`): the argv names the root that `copy_project` copied, with its directory, into `$KELVIN_ORACLE/import-misc/kicad_legacy_sch/work/`. `kicad_cli` runs on the same copy.
- `git -C D:/kelvin/ref/kicad status --short --ignored` printed nothing at 06:11. That was after this lane's last gate runs (`api-compare` and `cargo xtask vcs` on `32f66a0b`, 05:13 to 05:35). `api-compare` loads its boards through the engine from copies under `$KELVIN_ORACLE/ipc-api`. `cargo xtask vcs` builds its repositories under `D:/kelvin/tmp`.

Two tool descriptions outside this lane lost their line continuations, as two vcs ones did (fixed here in `core/vcs.rs`): `item.set` in `crates/engine/src/core/commands.rs:118` and `item.properties` in `crates/engine/src/core/queries.rs:143` hold runs of 23 spaces inside the text. The MCP server sends them to agents as they are.

## Last report

Report of 2026-11-19, merged dev-next (`dev-next` `505e56e2` merged into the lane at `32f66a0b`; conflicts in `crates/app/src/shell/mod.rs`, `shell/icons.rs` and `docs/parity/05-actions-apps.md`, resolved by keeping both sides: lane shell's project-manager hooks beside the vcs save and poll hooks, `pub mod keymap` from dev-next, and dev-next's rows with this lane's three vcs rows):

- vcs round 2 (the version control panel, rule 13: build first), code `e815ae15`, records `a514c74e`. The panel takes the left slot below the identity pill (branch pill with the count of changed files; palette rows "Version control", "Local History", "Restore Project from Local History..."). Git runs on a worker thread through `vcs_call` and `VcsProject`. It holds commit with KiCad's default checks, refusals and author split; amend with the last message and the published-commit warning; switch and add over every local and remote branch (new `all` of `vcs.branches`, ported from `DIALOG_GIT_SWITCH::GetBranches`); push with KiCad's force-push question inline; pull; the default remote, filled as `DIALOG_GIT_REPOSITORY` is; local history with Restore; and the no-repository state. Engine fix: commit candidates leave out the local history directory, as `onGitCommit` does. Snapshots judged (`D:/kelvin/snaps/vcs/`): `vcs-changes`, `vcs-ready`, `vcs-clean`, `vcs-amend`, `vcs-branches`, `vcs-remote`, `vcs-none`, `vcs-error`, `vcs-dirty` at 1440x900 1x; `vcs-changes`, `vcs-error` at 2x; `vcs-changes`, `vcs-amend` at 960x640. The first build showed eight faults; all are fixed and judged again (list in `docs/progress/vcs.md`).
- Gates on `32f66a0b`: `cargo xtask vcs` 21 of 21. `api-compare`, whole corpus: 295 boards, every round-trip message and object equal, responses 41,608 with 41,543 equal, 65 failures, the same numbers as `d62602ff`. No response changed with the merge; the zone pad connection Inherited (`fb6d220c`) was already in the `d62602ff` run.
- Parity: done: `05-actions-apps.md` 52 (engine), 75, 76; `12-programs.md` 139; `14-unassigned.md` 356, 357, 359. Partial: `11-dialogs.md` 217, 218; `12-programs.md` 140; `14-unassigned.md` 380, 411, 412, 414. In progress, with a note: 219, 413 (the Git preferences panel).
- Needs: lane `shell` calls `vcs::tree_entry` and `vcs::run_menu` from the project tree (status marks and KiCad's Version Control menu); the rune-kit `Kit` of `setup::rule_editor::kit` belongs in `theme`.
- `cargo check -j 4 -p kelvin-engine -p kelvin-api -p kelvin-cli -p xtask --all-targets`: clean but for the two dead-code warnings of `import/altium/pcb_board.rs`, ported code whose KiCad caller `ParseFootprint` comes with import-altium slice 3. Tests on `32f66a0b` (`cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask -p kelvin-api`): 1,497 passed, 0 failed, 2 ignored. App (`cargo test --release -j 4 -p kelvin-app`, build directory on drive D): 80 passed, 0 failed. The merged app binary renders the panel as judged: `vcs-changes`, `vcs-branches` and `vcs-error` snapped again on `32f66a0b` beside the new Gerber and 3D tabs.
- Builds of the app go to `D:/kelvin/target-interchange-app` (drive C had less than 40 GB free at the start of the slice). After the merge, the lane build directory was pruned as the orchestrator's message of 04:37 says; drive C has 49 GB free.

Report of 2026-11-19 (ipc-api round 2; `dev-next` `b95d2c48` merged, clean, head `4c7d9936`):

- ipc-api round 2 (the round-trip and commit-script failures of `api-compare`), code `d62602ff`, records `bd701f14`. Whole corpus on `d62602ff`: 295 boards; every round-trip message and object equal (zone 2,368 of 2,368, footprint 3,935, text 1,108, textbox 14, shape 7,325, table 3, and the rest), against 1,506, 3,527, 1,030, 0, 7,323 and 0 equal objects on `92647ddc`; responses 41,608, equal 41,543; failures 65, against 2,049. The gate now compares with the board as KiCad's unpack gives it back (`xtask/src/api/expected.rs`: chain rebuild, zone unpack rules, padstack and footprint fields that KiCad does not pack), leaves items with shared uuids out of the commit script, and checks every item after the update. Port fixes: a zone's net and a footprint zone's rule-area start as in `ZONE::ZONE`, render caches on the commit path, the teardrop zone uuid, a fill only for a layer with polygons.
- All 65 remaining failures are losses of the engine's text step: `item.replace` and `item.add` write the item and parse it again, while KiCad keeps the deserialized item. They lose a footprint's embedded file data (2 boards), pad custom-shape uuids (21 boards), the order of footprint drawings on 7 hand-edited boards, a footprint zone's layers outside the enabled ones (1 board) and the hatch smoothing ratio (1 board). Need for lane `board` (rule 11): an engine add and replace from the typed item; details in `docs/progress/ipc-api.md`, "Remaining".
- Parity (`12-programs.md`): BeginCommit done; EndCommit, CreateItems, UpdateItems and DeleteItems stay in progress with the gate numbers and the need in the note.
- Tests on `4c7d9936` (`cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask -p kelvin-api`): 1,404 passed, 0 failed, 2 ignored, in 21 binaries (`kelvin-api` is in the run now).

Report of 2026-11-19, 02:43 (one slice; `dev-next` is still `8ec3e9ef`, already merged):

- import-cadstar-pads part C2 (`loadSymdef` and the rest of `loadLibPart` of `cadstar_sch_archive_loader.cpp`), code `b5e470f8`. `import-compare cadstarschematicarchive` equal 14 of 14: the 12 corpus libraries, and two hand-written archives with symbol definitions (`xtask/fixtures/import/cadstar/`, format versions 9 and 8) beside a parts library of four parts, byte-identical to kicad-cli (2 parts loaded with a fractured cutout, arcs, rotated, mirrored and multi-line texts, attribute fields and ten hidden pins; 2 parts refused with KiCad's two messages). The harness reads `xtask/fixtures/import` beside the corpus. Surprise, explained: in format version 8 the angles are tenths of a degree, so `ORIENT 90000` is 9000 degrees and every text of that fixture lies flat. Parity: the CADSTAR schematic rows stay partial (the schematic load, part C3, is open), with the new numbers.
- Tests on `b5e470f8`: 1,317 passed, 0 failed, 2 ignored, in 19 binaries.

Report of 2026-11-19, 02:13 (two slices; `dev-next` is still `8ec3e9ef`, already merged):

- import-easyeda slice 3 (the Std and Pro footprint libraries through `fp upgrade`), code `ddae4e24`, head `aef5804e`. `import-compare easyedajlcedastd` equal 3 of 6: the 3 boards; on the 3 libraries kicad-cli 10.0.8 crashes (0xC0000005) in `PAD::Flip`, which calls `GetBoard()->FlipLayer` on a library footprint that has no board, at the first bottom-side footprint; Kelvin's library holds every footprint file kicad-cli wrote before the crash, equal (40 footprints), and saves the flipped rest. `import-compare easyedajlcedapro` equal 10 of 11: 4 boards, 6 libraries (the 4 Pro projects, 230 footprints; 2 foreign `.zip` files that both tools refuse); the eleventh is the Std crash case. Gate exit 0 for both. Harness: a library case is kept under `<path>.fp`; a kicad-cli crash counts apart and must hold what kicad-cli wrote. Found the cause of the earlier `sym upgrade` stdout surprise: `REPORTER::Report( const char*, SEVERITY )` drops the severity; `fp upgrade` prints "Unable to convert library" on stdout for the same reason. Parity: EasyEDA Std board and library, Pro project: done.
- import-cadstar-pads (the CADSTAR PCB archive as a footprint library), head `8644c69b`. `import-compare cadstar` equal 6 of 6 (3 boards, 3 libraries: 1 footprint, and 2 board archives that both tools refuse). `import-qa-cadstar` 0 failures. `eagle` 8 of 8. Parity: the CADSTAR PCB note now names the libraries.
- Tests on `8644c69b`: 1,317 passed, 0 failed, 2 ignored, in 19 binaries.

Report of 2026-11-19, 02:00 (two slices, and the answers to the orchestrator's message of 01:12):

- Merge: `dev-next` `8ec3e9ef` is in the lane head; the merge was clean. The zone connection mapping of `crates/api/src/board/zone.rs` and `unsafe impl Send for ToolBase {}` are kept, and the API server still needs `Engine: Send`.
- `api-compare` on the merged head (built at `5f65707e`): no response changed against the baseline of `92647ddc`. 295 boards (9 over 4 MB, 3 that kicad-cli fails on); 41,316 responses, 41,088 equal, 2,049 failures: round trip zone 1,215, footprint 507, text 78, textbox 14, shape 4, table 3; commit script 61, 57, 57, 32, 14, 7. Every response of the request script is equal.
- import-misc slice 2 (the Fabmaster board importer), head `5f65707e`. `import-compare fabmaster` equal 4 of 4 (board, report, stdout, stderr, exit code); the 6 tests of `test_fabmaster_import.cpp` pass. Shared edits: `import/common/board.rs` (`set_layer_name`, `line_thickness`; the copies in Eagle and EasyEDA are gone) and `import/common/wx_log.rs` (no second line feed). After them: `altium` 7 of 7, `cadstar` 3 of 3, `eagle` 8 of 8, `easyedajlcedastd` 3 of 3, `easyedajlcedapro` 4 of 4, `legacy` 10 of 10, `pcad` 1 of 1. Parity: Fabmaster done (08-formats, 14-unassigned). Details in `docs/progress/import-misc.md`.
- import-altium slice 2 (the Circuit Studio, Circuit Maker and SolidWorks board plugins), code `8520b420`, head `24bb7f84`. `import-compare altiumcircuitstudio` equal 1 of 1; `altiumcircuitmaker` and `solidworkspcb` 0 of 0 (the corpus has no such board); `altium` 7 of 7. Six forced or detected formats on private copies of the four `fakeboard` files give the same stdout, stderr and exit code 2 in both tools. Parity: CircuitStudio, CircuitMaker and SolidWorks done; the notes of the last two say that the corpus has no board. Details in `docs/progress/import-altium.md`.
- Tests on `24bb7f84` (`cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`): 1,317 passed, 0 failed, 2 ignored, in 19 binaries. The same numbers on `5f65707e`.
- Heads of the slices reported between 21:00 and 01:12, one line each:
  - import-eagle slice 2 (Eagle schematic import), `7143a95d`: `import-eagle sch` 3 of 3, `import-compare eagle` 8 of 8.
  - import-misc slice 1 (legacy and P-CAD gates), `e4e14f71`: `import-compare legacy` 10 of 10, `pcad` 1 of 1; `import-misc kicad_legacy_sch` 15 roots, SVG equal 26 and order 3, ERC equal 13 and different 1, both reject 1.
  - import-altium slice 1 (Altium Designer board), `2570a18f`: `import-compare altium` 7 of 7.
  - import-easyeda slice 2 part 1 (EasyEDA Pro board), `cc80c348`: `import-compare easyedajlcedapro` 4 of 4.
  - import-cadstar-pads slice 2 parts A to C1, `ecdc6c83`: `import-compare cadstarschematicarchive` 12 of 12, `cadstar` 3 of 3, `import-qa-cadstar` 0 failures.
  - ipc-api board queries, `0fef0670`: `api-compare` request script all equal (13 new requests); 41,316 responses, 41,088 equal.
  - vcs slice 1, `9daf16f4`: `cargo xtask vcs` 21 of 21.
  - import-eagle project-import plan, `89af53a3`: the flow is read and planned; it waits for a new-project writer of lane shell. No gate.

vcs slice 1 of the lane, head `9daf16f4`, 2026-11-19. `cargo xtask vcs` 21 of 21 against real `git` on the lane head (the savers, the size limit and the board merge compiled first at the lane base). Parity: local history core and board merge are done; the Git core stays partial (the secret store is ported, and its two tests write to the Windows Credential Manager, so they are ignored here). The descriptions of `vcs.pcb_merge` and `vcs.remove` had lost their line continuations; fixed. Tests 1,242 passed, 0 failed, 2 ignored; 75 of them are vcs tests. Open: the UI under `crates/app/src/vcs/` (rule 13); details in `docs/progress/vcs.md`.

ipc-api slice (the board queries), head `0fef0670`, 2026-11-19. GetNets lists the nets in name order (it listed them in code order) and filters by net class; GetItemsByNetClass is new. `api-compare` on 295 boards: every response of the request script equal, the 13 new board query requests included; 41,316 responses, 41,088 equal; 2,049 failures, all in the round trip and the commit script from before the lane, now written down with their causes. Tests 1,242 passed, 0 failed, 2 ignored. Open: GetNetClassForNets (the engine net class has no colors), GetConnectedItems, the other unported handlers, the baseline failures; details in `docs/progress/ipc-api.md`.

import-cadstar-pads slice 2, parts A, B and C1 (the CADSTAR parts-library parser, the schematic archive parser, the parts-library route of `sym upgrade`), head `ecdc6c83`, 2026-11-18. `import-compare cadstarschematicarchive` 12 of 12 (2 parts libraries; 10 SPICE `.lib` files that both tools refuse). `import-compare cadstar` 3 of 3, `import-qa-cadstar` 0 failures, `import-compare eagle` 8 of 8 after the shared changes (`check_no_next_nodes`, `wx_log_lines`, the stdout report of a failed conversion). Tests 1,242 passed, 0 failed, 2 ignored (the lane suite plus `ParseConnectionWithArc` and the three parts-library tests). Open: parts C2 (`loadSymdef`) and C3 (the schematic load), then PADS; details in `docs/progress/import-cadstar-pads.md`.

import-easyeda slice 2, part 1 (the EasyEDA Pro board), head `cc80c348`, 2026-11-18. `import-compare easyedajlcedapro` 4 of 4 (1 board; 3 projects with several boards fail in both tools with `std::bad_function_call` and exit -1). The job's `LoadError` change keeps `altium` 7 of 7, `cadstar` 3 of 3, `eagle` 8 of 8, `easyedajlcedastd` 3 of 3, `legacy` 10 of 10, `pcad` 1 of 1. Tests 1,238 passed, 0 failed, 2 ignored (the lane suite plus `PolygonPadImport`). Open: the Std and Pro footprint libraries (one `LIBRARY_PLUGINS` change for both), the Std and Pro schematics; details in `docs/progress/import-easyeda.md`.

import-altium slice 1 (the Altium Designer board), head `2570a18f`, 2026-11-18. `import-compare altium` 7 of 7 (was 5 of 7). The shared render cache fill also gives `import-compare easyedajlcedastd` 3 of 3 (was 0 of 3 under the shared harness), `cadstar` 3 of 3, `eagle` 8 of 8, `legacy` 10 of 10, `pcad` 1 of 1. Tests 1,237 passed, 0 failed, 2 ignored; Altium unit tests 14. Shared edits: `pcb/text.rs` (`draw_rotation`), `pcb/text_vars.rs` (`corners_in_sequence`), `font/outline.rs` (contours of fewer than 3 points), `pcb/text_polygons.rs` (`append_outline`). Open: slices 2 and 3, and the two dead-code warnings that slice 3's `ParseFootprint` calls; details in `docs/progress/import-altium.md`.

import-misc slice 1 (legacy board, legacy schematic and P-CAD gates on the lane head), head `e4e14f71`, 2026-11-18. `import-compare legacy` 10 of 10, `import-compare pcad` 1 of 1, `import-misc kicad_legacy_sch` 15 roots: SVG Equal 26, Order 3; ERC equal 13, different 1; both reject 1. Tests 1,237 passed, 0 failed, 2 ignored. Open in the code of other lanes: `complex_hierarchy` plot order (plot model) and the `electric` ERC item names (lane `checks`); details in `docs/progress/import-misc.md`.

import-eagle slice 2 (the Eagle schematic import), head `7143a95d`, 2026-11-18. `import-eagle sch` 3 of 3, `import-compare eagle` 8 of 8, tests 1,237 passed, 0 failed, 2 ignored (lane base plus the four QA tests of `test_eagle_plugin.cpp`).

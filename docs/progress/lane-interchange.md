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

Round 2, scope: import-misc (the Fabmaster board importer, `pcbnew/pcb_io/fabmaster/`).

## Next three steps

1. import-misc: port `import_fabmaster.cpp` and `pcb_io_fabmaster.cpp` into `crates/engine/src/import/fabmaster/`, with `AutoAssignZonePriorities` of `pcbnew/zone_utils.cpp` (issue7732 needs it); register the plugin after EasyEDA Pro; gate `cargo xtask import-compare fabmaster` (4 boards); the six QA tests of `test_fabmaster_import.cpp`.
2. Before the slice report: `git merge dev-next` (rule 5), the tests, and `cargo xtask api-compare` on the merged head (the orchestrator's request of 01:12, below).
3. import-altium slice 2 (plan in `docs/progress/import-altium.md`).

## Orchestrator, 2026-11-19 01:12: what the next report must hold

- `git merge dev-next` first (dev-next `9685d547` holds this lane's `c0f5f90f` and lanes board and schematic; the orchestrator's message of 00:57 gives `dev` and `dev-next` at `8ec3e9ef`, with this lane on `dev`: 1,313 passed, 0 failed, 2 ignored).
- Rule 14 of `lanes.md` (00:57): each slice report sets the Status and Note of its rows in `docs/parity/` (`done` needs a gate number or a test in the note); do not change the columns Size and Surface; do not edit `docs/parity.md`. The note on `item.set` and `item.properties` went to lane checks.
- `api-compare` on the merged head: say whether a response changed. The orchestrator changed `crates/api/src/board/zone.rs` (`zone_connection_to_proto` and `zone_connection_from_proto` follow `api_pcb_enums.cpp`: `ZCS_UNKNOWN` and `ZCS_INHERITED` give `ZoneConnection::Inherited`) and added `unsafe impl Send for ToolBase {}` in `router/pns_tool_base.rs`, so that `Engine` stays `Send` for the API server and `xtask/src/api.rs`. Keep the server's need for `Engine: Send`.
- On dev-next, `Design::footprint_libraries` and `Design::symbol_libraries` are gone (use `design.library_manager`), and `DocId::Footprint(_)` is a new variant.
- One line per slice reported between 21:00 and 01:12, with its head and gate numbers (the orchestrator's session was down and did not get them): import-eagle slice 2, import-misc slice 1, import-altium slice 1, import-easyeda slice 2 part 1, import-cadstar-pads slice 2 parts A to C1, ipc-api board queries, vcs slice 1, import-eagle project-import plan.

## Note for the orchestrator

Two tool descriptions outside this lane lost their line continuations, as two vcs ones did (fixed here in `core/vcs.rs`): `item.set` in `crates/engine/src/core/commands.rs:118` and `item.properties` in `crates/engine/src/core/queries.rs:143` hold runs of 23 spaces inside the text. The MCP server sends them to agents as they are.

## Last report

vcs slice 1 of the lane, head `9daf16f4`, 2026-11-19. `cargo xtask vcs` 21 of 21 against real `git` on the lane head (the savers, the size limit and the board merge compiled first at the lane base). Parity: local history core and board merge are done; the Git core stays partial (the secret store is ported, and its two tests write to the Windows Credential Manager, so they are ignored here). The descriptions of `vcs.pcb_merge` and `vcs.remove` had lost their line continuations; fixed. Tests 1,242 passed, 0 failed, 2 ignored; 75 of them are vcs tests. Open: the UI under `crates/app/src/vcs/` (rule 13); details in `docs/progress/vcs.md`.

ipc-api slice (the board queries), head `0fef0670`, 2026-11-19. GetNets lists the nets in name order (it listed them in code order) and filters by net class; GetItemsByNetClass is new. `api-compare` on 295 boards: every response of the request script equal, the 13 new board query requests included; 41,316 responses, 41,088 equal; 2,049 failures, all in the round trip and the commit script from before the lane, now written down with their causes. Tests 1,242 passed, 0 failed, 2 ignored. Open: GetNetClassForNets (the engine net class has no colors), GetConnectedItems, the other unported handlers, the baseline failures; details in `docs/progress/ipc-api.md`.

import-cadstar-pads slice 2, parts A, B and C1 (the CADSTAR parts-library parser, the schematic archive parser, the parts-library route of `sym upgrade`), head `ecdc6c83`, 2026-11-18. `import-compare cadstarschematicarchive` 12 of 12 (2 parts libraries; 10 SPICE `.lib` files that both tools refuse). `import-compare cadstar` 3 of 3, `import-qa-cadstar` 0 failures, `import-compare eagle` 8 of 8 after the shared changes (`check_no_next_nodes`, `wx_log_lines`, the stdout report of a failed conversion). Tests 1,242 passed, 0 failed, 2 ignored (the lane suite plus `ParseConnectionWithArc` and the three parts-library tests). Open: parts C2 (`loadSymdef`) and C3 (the schematic load), then PADS; details in `docs/progress/import-cadstar-pads.md`.

import-easyeda slice 2, part 1 (the EasyEDA Pro board), head `cc80c348`, 2026-11-18. `import-compare easyedajlcedapro` 4 of 4 (1 board; 3 projects with several boards fail in both tools with `std::bad_function_call` and exit -1). The job's `LoadError` change keeps `altium` 7 of 7, `cadstar` 3 of 3, `eagle` 8 of 8, `easyedajlcedastd` 3 of 3, `legacy` 10 of 10, `pcad` 1 of 1. Tests 1,238 passed, 0 failed, 2 ignored (the lane suite plus `PolygonPadImport`). Open: the Std and Pro footprint libraries (one `LIBRARY_PLUGINS` change for both), the Std and Pro schematics; details in `docs/progress/import-easyeda.md`.

import-altium slice 1 (the Altium Designer board), head `2570a18f`, 2026-11-18. `import-compare altium` 7 of 7 (was 5 of 7). The shared render cache fill also gives `import-compare easyedajlcedastd` 3 of 3 (was 0 of 3 under the shared harness), `cadstar` 3 of 3, `eagle` 8 of 8, `legacy` 10 of 10, `pcad` 1 of 1. Tests 1,237 passed, 0 failed, 2 ignored; Altium unit tests 14. Shared edits: `pcb/text.rs` (`draw_rotation`), `pcb/text_vars.rs` (`corners_in_sequence`), `font/outline.rs` (contours of fewer than 3 points), `pcb/text_polygons.rs` (`append_outline`). Open: slices 2 and 3, and the two dead-code warnings that slice 3's `ParseFootprint` calls; details in `docs/progress/import-altium.md`.

import-misc slice 1 (legacy board, legacy schematic and P-CAD gates on the lane head), head `e4e14f71`, 2026-11-18. `import-compare legacy` 10 of 10, `import-compare pcad` 1 of 1, `import-misc kicad_legacy_sch` 15 roots: SVG Equal 26, Order 3; ERC equal 13, different 1; both reject 1. Tests 1,237 passed, 0 failed, 2 ignored. Open in the code of other lanes: `complex_hierarchy` plot order (plot model) and the `electric` ERC item names (lane `checks`); details in `docs/progress/import-misc.md`.

import-eagle slice 2 (the Eagle schematic import), head `7143a95d`, 2026-11-18. `import-eagle sch` 3 of 3, `import-compare eagle` 8 of 8, tests 1,237 passed, 0 failed, 2 ignored (lane base plus the four QA tests of `test_eagle_plugin.cpp`).

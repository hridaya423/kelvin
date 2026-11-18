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

TEST_NUMBERS

## Now

Round 1, scope: import-eagle.

## Next three steps

1. Lane base: build, tests, report.
2. import-eagle: Eagle schematic import against `sch upgrade`, the `bus_entry_needed` ERC row, the project import.
3. import-misc: the first slice report with the legacy board gate numbers on the lane base.

## Last report

None yet.

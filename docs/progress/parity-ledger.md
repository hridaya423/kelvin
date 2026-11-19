# Progress: parity-ledger

Stream: `parity-ledger` (documentation only). Branch: `t3/parity-ledger-documentation`. Date of the run: 2026-11-17. No Rust code, no cargo command, no `kicad-cli` command.

## Done

- Every one of the 2299 rows in `docs/parity/01-cli.md` to `13-core.md` has a status and a note. The tables have the columns `Feature | KiCad source | Kelvin stream | Oracle | Status | Note`.
- No row is `unassigned` and no row names a `w5:` topic. The 639 former unassigned rows and the 298 former `w5:` rows have a stream.
- `docs/parity/14-unassigned.md` keeps the 639 rows with the old "Nearest stream" column and adds the columns `Assigned stream`, `Status` and `Note`.
- `docs/parity.md` has a new summary table, a new rows-per-stream table, the section "Rows that had no stream", the section "Decisions of the ledger run" and the section "Streams to create".

## Counts

| Area | Rows | done | partial | in progress | not started |
| --- | ---: | ---: | ---: | ---: | ---: |
| 01-cli | 42 | 2 | 18 | 9 | 13 |
| 02-actions-pcb | 353 | 0 | 26 | 255 | 72 |
| 03-actions-sch | 226 | 0 | 5 | 127 | 94 |
| 04-actions-common | 189 | 0 | 7 | 162 | 20 |
| 05-actions-apps | 124 | 0 | 0 | 8 | 116 |
| 06-drc | 186 | 51 | 15 | 89 | 31 |
| 07-erc | 79 | 60 | 14 | 0 | 5 |
| 08-formats | 96 | 12 | 33 | 10 | 41 |
| 09-items | 59 | 47 | 11 | 1 | 0 |
| 10-properties | 360 | 0 | 360 | 0 | 0 |
| 11-dialogs | 258 | 0 | 0 | 132 | 126 |
| 12-programs | 190 | 0 | 24 | 5 | 161 |
| 13-core | 137 | 56 | 48 | 23 | 10 |
| **Total** | **2299** | **228** | **561** | **821** | **689** |

9.9 % of the rows are `done`. The 639 former unassigned rows are: 2 done, 22 partial, 351 in progress, 264 not started.

The per-stream counts are in `docs/parity.md`, section "Rows per stream". A row that names two streams counts once for each stream.

## Method

1. Read `docs/parity.md`, `progress.md`, `docs/handoff.md`, every file in `docs/progress/` and every brief in `docs/briefs/`. The state of the streams comes from `dev` (`docs/handoff.md` and `progress.md`, 17:55 on 2026-11-17), because this branch is older than `dev`. A newer state of `dev` changes the statuses.
2. A Python script (kept in the scratchpad, not in the repository, about 500 lines) loads every table row, applies the evidence rules of each area file, and writes the tables. The script is too long for `xtask`, so it is not committed. This file describes it.
3. Status values:
   - `done`: a progress file on this branch shows a gate result that covers the row. The note names the file and the numbers.
   - `partial`: some part of the row works and a progress file lists another part as open, different or not ported. The note says which. This run uses `partial` only in that case. A feature that is wholly open is `in progress` or `not started`.
   - `in progress`: no evidence of done, and `docs/handoff.md` or `progress.md` names the stream of the row as running. The roadmap names `drc`, `fab`, `router` and `pcb-io` count as running because their sub-streams run.
   - `not started`: no evidence, and the stream is not running.
4. The evidence rules are one list of regular expressions for each area file. A rule matches the feature text and gives a status, a note and sometimes a stream. The first matching rule wins. A row that matches no rule gets the default status from step 3.
5. A stream that is merged and idle cannot own open work. The script moves such a row to the stream that continues the work and adds "was `X` (merged)" to the note:

   | Merged stream | Continued by |
   | --- | --- |
   | canvas, shell, pcb-scene, engine-core, connectivity | app-wire |
   | sch-scene | sch-scene-2 |
   | project-io | project-manager |
   | font | font-hinting |
   | gerber | gerbview-ui |
   | cli-mcp | cli-jobs |
   | sch-connectivity | plot-2 |

6. Assignment of the former unassigned rows: a function maps the old "Nearest stream" and the theme to a stream. The result for each group is in `docs/parity.md`, section "Rows that had no stream". The former `w5:` rows go to the wave 5 streams (`3d-model`, `sim`, `ipc-api`, `import-*`) or to the new UI streams in the table below.
7. The counts come from the same script that writes the tables, so the tables and the counts cannot differ.

## Evidence used for `done`

- `shapes`: 259 geometry tests in `kimath`. `clipper`: 59,560 cases, 0 mismatches. Stroke font: 0 nm difference.
- `sch-roundtrip`: 689 identical, 0 different. `pcb-roundtrip`: demos 309 identical and 4 different; corpus 591 identical, 46 different, 10 other.
- `drc-compare`: 300 boards equal, 0 different, for the 24 marker types that have counts. Six marker types have a zero count in the corpus (`track_angle`, `track_segment_length`, `microvia_drill_out_of_range`, `footprint`, `through_hole_pad_without_hole`, `track_on_post_machined_layer`). Their rows are `partial` because the gate does not exercise them.
- `erc-compare`: 422 schematics, 357 equal, 55 equal apart from the order of pointers, 10 different.
- `fab-export`: drill 308 of 308, ipcd356 44 of 44, pos 176 of 264, stats 86 of 88, gencad 84 of 88. `plot-compare`: content equal, but 103 of 152 pages have another item order.
- Netlists: kicadsexpr 235 of 239, cadstar/pads/allegro/orcadpcb2 239 of 239, kicadxml and pythonbom 210 of 239 (last measured value), spice 212 of 234.
- `properties-check`: 375 of 375. `connectivity-compare`: 300 boards equal. `core-fuzz`: 216 boards and 47 schematics, 0 failures.

## Sample check

I drew 30 rows with a fixed seed (20261117) from the 2299 rows and checked each by hand against the progress files and, for the registry rows, against `crates/engine/src/pcb/drc/registry.rs`.

Result: 26 of the 30 rows were right. The other 4 were property rows. Their status `partial` follows the rule, but I cannot confirm it for the single row, because no progress file maps the 216 unfinished accessors to the property names. I count those 4 as not verified, not as wrong.

## Decisions and caveats

- First pass: the property rows (360) were all `partial`, because `properties::incomplete()` held 216 unfinished accessors and nothing mapped them to rows. Pass 2 maps the 26 that remain (see "Pass 2").
- The streams `drc-clearance`, `drc-misc`, `zones` and others count as running only because `dev`'s handoff at 17:55 names them as running.
- BOM rows go to `cli-jobs`. Netlist generator and pin layout cache rows go to `sch-edit`. Library adapter and manager rows go to `library`.
- The 21 CvPcb rows of `sch-edit` go to the new stream `footprint-assignment`. Two rows of back-annotation and netlist import go to `sync`. `pcb-edit` gives two multichannel rows to `sync`.
- ERC annotation rows move from `erc` to `sch-edit`. Shell rows all go to `app-wire`, as its brief says.
- The brief counts of `sch-edit` and `pcb-edit` no longer match the table. `docs/parity.md`, section "Decisions of the ledger run", gives the new numbers.

## Streams to create (first pass; replaced in pass 2)

Row counts of 17:55, from `docs/parity.md`: `editors` 127, `3d-viewer` 59, `project-manager` 52, `gerbview-ui` 46, `drc-rule-editor` 35, `calculator-ui` 34, `design-blocks` 29, `setup-panels` 27, `drawing-sheet-editor` 22, `footprint-assignment` 21, `sch-scene-2` 11, `app-tools` 4, `text-vars` 2. None had a brief then. All have one now (`docs/briefs/ui.md`, `docs/briefs/wave6.md`), and the list is empty. `docs/parity.md` shows where each group went.

## Pass 2 (20:16 on 2026-11-17)

Order of the orchestrator: merge `dev`, update the rows that three slices changed, move the rows to the streams of `docs/briefs/ui.md` and `docs/briefs/wave6.md`, recompute every count. The order said to touch only `docs/parity.md`. The row statuses live in `docs/parity/01-cli.md` to `13-core.md` and `14-unassigned.md`, and `docs/parity.md` holds only the counts. So this pass edits those files too, and this file. No other file changed.

### Merge

`git merge dev` brought `dev` at `0570520` (the head `d4fd246` and the record commit after it): sch-edit slice 1, app-wire slice 1, pcb-io-2, and the properties-2 slice. The merge had no conflict.

### Rules of the pass

1. A row changes status only after a check in the code: the command name in `crates/engine/src/core/*.rs` (all 35 schematic commands are there), the handler of each app action in `crates/app/src/shell/mod.rs` and `keymap.rs` (all 34 are there), and the accessor arms in `crates/engine/src/properties/acc_*.rs`.
2. `done` needs code on `dev` and a gate number or a test. An app row has snapshots only (gate 4), so it is `partial`: "built on `dev`, shown in a snapshot, no test or number". The statement is in `docs/parity.md`, section "Reading the tables".
3. A schematic action that one `sch-edit` command performs completely is `done`. A placement or drawing action is `partial`: the command is done, and the tool loop is `app-tools`.
4. A row that is not done follows its stream: `in progress` when the stream runs, `not started` when it does not. This pass applies the rule to every such row. At the first pass a row with a note from a progress file could stay `not started` while its stream ran.
5. Running streams are the 39 of 19:50 in `docs/handoff.md`, plus `sch-scene-2`. Waiting: `sync`, `ui-checks`, `footprint-assignment`, `symbol-editor`, `footprint-editor`, `dialogs-pcb`, `dialogs-sch`, `3d-viewer`, `design-blocks`, `generators`, `cleanup`.

### Evidence and changes

| Source | Evidence on `dev` | Rows changed |
| --- | --- | --- |
| properties-2 | `properties::incomplete()` lists 26 (216 before); the 26 are `acc_*.rs` arms that call `partial` or `partial_read_only` (all 26 found by `grep`); `properties-check` 375, 0 missing; `properties-sweep` 422 schematics, 299 boards, 44 libraries, 0 errors | 333 `done`, 27 `partial` (26 accessors and `Net Class`, which reads empty in the command core) |
| sch-edit | 35 commands in `COMMANDS`; 817 tests pass; `core-fuzz` 0 failures; `sch-edit-oracle` 723 of 749 sequences equal; `sch-build` passes | 22 action rows `done`, 32 action rows and 5 ERC rows `partial`, 6 core rows updated |
| app-wire | handlers of 34 actions in the shell; snapshots in `docs/progress/app-wire.md` | 34 rows `partial` |
| pcb-io-2 | `pcb-roundtrip` 597 identical of 652 files, 5 different; 344 of 344 footprints identical; fixture `footprint_text_box.kicad_pcb` equals `kicad-cli pcb upgrade` | 4 item rows `done`, 5 dimension rows and 4 format rows `partial` with new notes |
| streams | briefs of `ui.md` and `wave6.md` | 250 rows changed stream only; `editors` (127 rows) split into `symbol-editor` 70 and `footprint-editor` 62, with the library-tree rows in both |

Evidence that I did not use: the `drc-compare` count of `pcb-io-2` (301 boards equal against 300). The DRC rows keep the 300-board numbers in their notes, because the marker counts for the extra board are not in any progress file.

### Counts

| Area | Rows | done / partial / in progress / not started before | after |
| --- | ---: | --- | --- |
| 01-cli | 42 | 2 / 18 / 9 / 13 | 2 / 18 / 21 / 1 |
| 02-actions-pcb | 353 | 0 / 26 / 255 / 72 | 0 / 37 / 264 / 52 |
| 03-actions-sch | 226 | 0 / 5 / 127 / 94 | 22 / 45 / 105 / 54 |
| 04-actions-common | 189 | 0 / 7 / 162 / 20 | 0 / 18 / 155 / 16 |
| 05-actions-apps | 124 | 0 / 0 / 8 / 116 | 0 / 0 / 67 / 57 |
| 06-drc | 186 | 51 / 15 / 89 / 31 | 51 / 15 / 120 / 0 |
| 07-erc | 79 | 60 / 14 / 0 / 5 | 60 / 19 / 0 / 0 |
| 08-formats | 96 | 12 / 33 / 10 / 41 | 12 / 33 / 48 / 3 |
| 09-items | 59 | 47 / 11 / 1 / 0 | 51 / 7 / 1 / 0 |
| 10-properties | 360 | 0 / 360 / 0 / 0 | 333 / 27 / 0 / 0 |
| 11-dialogs | 258 | 0 / 0 / 132 / 126 | 0 / 0 / 117 / 141 |
| 12-programs | 190 | 0 / 24 / 5 / 161 | 0 / 24 / 142 / 24 |
| 13-core | 137 | 56 / 48 / 23 / 10 | 57 / 54 / 23 / 3 |
| **Total** | **2299** | **228 / 561 / 821 / 689** | **588 / 297 / 1063 / 351** |

Totals: done 228 to 588 (9.9 % to 25.6 %), partial 561 to 297, not done (in progress and not started) 1510 to 1414. Most of the move in `in progress` comes from rule 4 and from the 11 streams that run now. Of the 360 new `done` rows, 333 are property rows.

### Sample check of pass 2

30 rows with the seed 20261117: 18 with a changed status, 6 with a changed stream only, 6 unchanged. Each was checked against the progress file and, for a status change to `done` or `partial`, against the code (for example `"Via Type"` and `"Keep Out Pads"` in `acc_board.rs` and `acc_pcb.rs`, `shape.add` in `core/sch_draw.rs`, the `Action::Find` handler in `shell/mod.rs`). 30 of the 30 were right. A sample of 30 cannot show an error rate under 10 %.

### Open points

- The 333 `done` property rows rest on the sweep. The sweep skips the four boards over 8 MB, and its "known non-identity sets" (655 on schematics, 555 on boards) are KiCad's own behaviour as the progress file reports it; I did not check them.
- The oracle sequences of `sch-edit` (2,000 planned, 749 run) are not complete. The `done` action rows rest on the 749 and on the fuzz.
- `check_annotation` is not called by `sch erc`. The five ERC annotation rows are `partial` until a stream wires it.
- The notes of 02 rows that say "app-wire owns the ratsnest drawing" now name rows of `ui-layers`. The note quotes `pcb-scene.md`, so I left it.

## What a later run must repeat

1. Merge `dev` into the branch first. Read the new `docs/handoff.md`, `progress.md` and every changed file in `docs/progress/`.
2. Update the lists of running, finished and waiting streams. The scripts live in the scratchpad (`update2.py` for the rows, `mkparity2.py` for `docs/parity.md`) and are not in the repository. A new script must read the six-column tables that this pass wrote: `update2.py` reads a saved copy of the first pass instead, so it cannot run again on the written files.
3. Re-check the 26 property rows after each merge of `properties-2`: a stream that finishes an accessor makes its row `done`. Compare the count with `properties::incomplete()`.
4. Re-measure the `kicadxml` and `pythonbom` netlists. The 210 of 239 value is old.
5. Re-check a new sample of 30 rows by hand and record the result here.
6. Update the counts in `docs/parity.md` and in this file. Check that no row is `unassigned` and that every stream in the table has a brief.
7. When `ui-checks`, `generators`, or another waiting stream starts, change its state in the stream table and move its rows from `not started` to `in progress`.
8. Repeat the DRC counts for 301 boards when a stream reports the marker counts.

## Weighted ledger (2026-11-18)

The orchestrator added the columns Size and Surface to every row of `docs/parity/01` to `13` and the command `cargo xtask parity <date>` (`xtask/src/parity.rs`). The command reads the row files, computes the weighted and unweighted numbers per surface and per area, and replaces the text between the markers `weighted:begin` and `weighted:end` in `docs/parity.md`. The rules for sizes and surfaces are in `docs/parity.md`, section "Weighted progress". The first assignment came from a script that applied those rules; it is not in the repository, because the row files are now the source: change a size or a surface in its row.

First result: engine 32.5 % done (43.6 % with half of partial), app 0.0 % (7.4 %), both 20.2 % (29.9 %). Seven rows changed status in the same run (listed in `docs/parity.md` below the summary table).

A later run must do this after each group of merges: set the status and note of the rows that the merged progress files prove, then run `cargo xtask parity <date>`, then copy the three surface numbers to `progress.md`. A tool-loop action row (size M or L, surface `app`) is `done` only when the interactive tool works in the app, not when the engine command exists.

Since 2026-11-19 the lanes set the Status and Note of their rows themselves, in the row files, with each slice report (rule 14 of `docs/briefs/lanes.md`). The orchestrator reads the row changes of a merge (`git diff <before> <after> -- docs/parity`), checks that each `done` has a gate number, and runs `cargo xtask parity <date>`.

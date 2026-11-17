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

- The property rows (360) are all `partial`. The list `properties::incomplete()` holds 216 unfinished getters and setters of 375 properties. I tried a static parse of the `match` arms in `crates/engine/src/properties/acc_*.rs`. The nested arms made the parse unreliable, so I dropped it. A later run should map the list to the rows (see "What a later run must repeat").
- The streams `drc-clearance`, `drc-misc`, `zones` and others count as running only because `dev`'s handoff at 17:55 names them as running.
- BOM rows go to `cli-jobs`. Netlist generator and pin layout cache rows go to `sch-edit`. Library adapter and manager rows go to `library`.
- The 21 CvPcb rows of `sch-edit` go to the new stream `footprint-assignment`. Two rows of back-annotation and netlist import go to `sync`. `pcb-edit` gives two multichannel rows to `sync`.
- ERC annotation rows move from `erc` to `sch-edit`. Shell rows all go to `app-wire`, as its brief says.
- The brief counts of `sch-edit` and `pcb-edit` no longer match the table. `docs/parity.md`, section "Decisions of the ledger run", gives the new numbers.

## Streams to create

Row counts, from `docs/parity.md`: `editors` 127, `3d-viewer` 59, `project-manager` 52, `gerbview-ui` 46, `drc-rule-editor` 35, `calculator-ui` 34, `design-blocks` 29, `setup-panels` 27, `drawing-sheet-editor` 22, `footprint-assignment` 21, `sch-scene-2` 11, `app-tools` 4, `text-vars` 2. None has a brief. The orchestrator must write the briefs before it starts them.

## What a later run must repeat

1. Merge `dev` into the branch first. Read the new `docs/handoff.md`, `progress.md` and every changed file in `docs/progress/`.
2. Update the lists of running, finished and waiting streams. Re-run the rules. The script must read the rows from a clean checkout of `docs/parity` and `docs/parity.md`: it rewrites the tables to six columns, so a second run on written files fails. Run `git checkout docs/parity docs/parity.md` first, or edit the script to read six columns.
3. Map `properties::incomplete()` to the 360 property rows and mark the complete properties `done`. Check that the mapped count equals the count of the function.
4. Re-measure the `kicadxml` and `pythonbom` netlists. The 210 of 239 value is old.
5. Re-check a new sample of 30 rows by hand and record the result here.
6. Update the counts in `docs/parity.md` and in this file. Check that no row is `unassigned` and that every stream in the table has a brief or is in the list "Streams to create".
7. When a stream from the list "Streams to create" gets a brief, remove it from that list and write the brief name in the stream table.

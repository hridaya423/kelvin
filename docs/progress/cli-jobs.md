# Stream: cli-jobs

Branch `t3/cli-jobs`. Owns `crates/cli/src/cli/`, `crates/engine/src/jobs/`, `xtask/src/cli_jobs.rs`. Build with `CARGO_TARGET_DIR=C:/kelvin-build/target-cli-jobs cargo ... -p kelvin-engine -p kelvin-cli -p xtask -j 4`, with `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`. The orchestrator moved the build directory and the integration branch (`dev-next`) on 2026-11-17.

## State

| Slice | Content | State |
| --- | --- | --- |
| 1 | `pcb`, `sch`, `sym`, `fp upgrade`; `version` with the commit hash; `LayerRef` resolution; the project's `.kicad_prl` side effect; spice netlists | done, gate below |
| 2 | `sch export bom` | done, gate below |
| 3 | `jobset run`: `jobs/destinations.rs` (folder and archive handlers, copy and zip), `jobs/descriptions.rs`, `jobs/output_path.rs` (output path variables), `cli/jobset_run.rs` (the runner) | code done, gate below |

## Gate: `cargo xtask cli-jobs-compare [job] [project]`

The harness copies a demo project to `D:/kelvin/oracle/cli-jobs/scratch/<tool>`, runs `kicad-cli` (cached per case) and `kelvin` there, and compares the set of changed files, their bytes, stdout, stderr and the exit code. Each job runs on up to 10 demo projects with option sets that include at least one that must fail.

Masked in the byte compare:

- The Kelvin version text `10.0.8-kelvin` equals `10.0.8`.
- The directory name of the run (`scratch/kelvin` and `scratch/kicad`) in files, stdout and stderr.
- Lines of the netlist that hold the date: `(date "` in the s-expression netlist and `<date>` in the XML netlist.
- The line `- Date: ` of the board statistics report (KiCad writes `dd-mm-yyyy`, Kelvin writes `yyyy-mm-dd`).
- Random identifiers (`<UUID>`): the temporary directory of a destination is named by one. The temporary directory itself is `<TEMP>`: `kicad-cli` ignores `TMP` and uses `%LOCALAPPDATA%\Temp`.
- A zip archive compares by entry name and entry bytes, not by its own bytes (dates and compression differ).
- Line ends (lane `output`, round 1): every case except the four `upgrade` jobs reads CRLF as LF, as the fab-export and
  board-plot gates do. `kicad-cli` on Windows writes its exports in text mode (CRLF); Kelvin writes LF (decision in
  `fab-export.md`). The upgrade writer converts (`jobs::upgrade::text_mode`), so those cases keep the byte compare.
- Plot outputs (added by lane `output`, round 1): the Gerber lines `TF.CreationDate,` (X2 and X1 forms) and
  `G04 Created by KiCad (`, the `"CreationDate": ` line of the `.gbrjob`, the SVG line `<title>SVG Image created as `
  (it holds the date), the PostScript line `%%CreationDate: `. A PDF compares as the dump of its objects with inflated
  streams and the `/CreationDate` masked (`plot::pdf_text`, the comparison of `plot-compare`): the compressors differ.

Results are in the section "Numbers" of this file.

## Decisions

- `jobset run` deviation: KiCad leaves the temporary directory `<TEMP>/<uuid>` of a destination behind. Kelvin removes it after the destination is handled. The job messages still print the path.
- A job of a jobset that names no file loads the board or the schematic of the project (`project_files::fill_input_file`), as `getBoard` and `getSchematic` do with an open project.
- `jobset run` with a project file that does not exist writes the default `.kicad_prl` and answers 3, as `LoadProject` does.

- A board job loads the project: when `<name>.kicad_pro` exists and `<name>.kicad_prl` does not, KiCad writes a default `.kicad_prl`. `jobs::project_files::open_project` does the same.
- `kicad-cli` on Windows writes text files with CRLF; `jobs::upgrade::text_mode` converts. XML netlists and the BOM write bytes as they are.
- The failing option set of a board job runs on the first 3 boards only: `kicad-cli` needs about 35 s to load the board plugin, even to refuse a missing input.
- `sch export bom` ports `FIELDS_EDITOR_GRID_DATA_MODEL` (`jobs/bom_model.rs`), the string compare of values (`jobs/bom_strings.rs`) and the handler (`jobs/sch_bom.rs`).

## Kept KiCad behaviour

- `pcb upgrade --force` on a board with zones that have no uuid writes the zones in random order, because the save sorts zones by uuid and KiCad gives each such zone a random uuid on load. Two runs of `kicad-cli` differ from each other. The gate skips the case `pcb-upgrade__complex_hierarchy__force` (list `KICAD_NONDETERMINISTIC`).

## Not done, with the reason

- `sch export svg` of interf_u: solved on 2026-11-19, see `plot.md`, "Bitmaps" (30 of 30 equal). Was: the bytes of the embedded PNG differ; the decoded pixels are equal. Equal
  bytes need zlib's deflate and libpng's filter heuristic; `plot.md`, "Bitmaps", records the decision.
- The BOM from the board (`pcbnew/build_BOM_from_board.cpp`): the text is ported
  (`pcb::export::build_bom_from_board`, test `bom_of_issue2528`; see `fab-export.md`). No `kicad-cli` command writes it,
  and the action `pcbnew.EditorControl.generateBOM` with its file dialog is not connected in the app.
- Library formats other than KiCad's for `fp upgrade` and `sym upgrade` (legacy `.mod`, Altium, Eagle and others): the job answers "Unable to convert library".
- `pcb upgrade` on a file that fails to load: KiCad dereferences a null board there and crashes. Kelvin answers with the load error and exit code 3.
- Rule areas that mark symbols DNP or excluded from the BOM: the engine keeps no flags of a rule area, so the BOM ignores them.
- `xtask/src/sch.rs` still holds its own copy of the schematic upgrade logic (`upgrade_written`); `jobs::upgrade::upgraded_schematic` is the same logic.
- Rows of `docs/parity/14-unassigned.md`: none names `cli-jobs` as the nearest stream. The `kicad-cli jobset run` row names `cli-mcp`; slice 3 covers it.

## Output lane, step 0 (2026-11-18)

The lane `output` merged this branch (`699283c`). `cli/mod.rs`: `run_job` runs the plot jobs of board-plot
(`pcb::plot::jobs::run`) after the export jobs.

Decision: `Args::boolean` takes `true` and `false` again, as `docs/progress/cli-surface.md` ("Deviations from
kicad-cli") records. This branch had made every value of a boolean option print KiCad's `std::bad_any_cast` crash.
That broke the JSON route (`sch export bom` with `sort_asc: false`) and the test
`a_boolean_option_takes_true_and_false_from_json`. No case of `cli-jobs-compare` passes a value to `--sort-asc`, so the
gate does not depend on the crash text.

## Output lane, round 1: the `.kicad_prl` in the reference tree (2026-11-18)

`open_project` writes the default `.kicad_prl` beside a loaded project, as `kicad-cli` does. The gates that run Kelvin in
process on files of `D:/kelvin/ref` therefore wrote into the reference tree: the first `plot-compare` runs on the lane
head created 147 `.kicad_prl` files under `D:/kelvin/ref/kicad` (2026-11-18 21:14:19 to 21:30:26, all the default text;
KiCad's repository ignores `*.kicad_prl` and holds none). They are removed. `xtask/src/main.rs::execute_in_reference`
runs the CLI and removes the `.kicad_prl` files that the run created beside a `.kicad_sch` or `.kicad_pcb` argument.
`plot-compare`, `sym-compare` and `drc-compare` call it. `board-plot-compare`, `fab-export-compare` and the VRML gate run on
private copies and need it not. `cli-jobs-compare` runs on private copies and compares the `.kicad_prl` that a job
leaves, so it keeps `execute`.

## Numbers

The section that the gate description above names was never written; the numbers start with lane `output`, round 1.

### Board plot jobs (lane `output`, round 1, build of `43f77806`)

`cli-jobs-compare` per job (`D:/kelvin/cli-jobs/plot2-*.txt`, PDF in `plot-3.txt`); 10 demo boards, two option sets
each, and the missing-input set on the first three boards:

| Job | Equal | Different |
| --- | --- | --- |
| `pcb export gerbers` | 23 | 0 |
| `pcb export svg` | 23 | 0 |
| `pcb export pdf` | 23 | 0 |
| `pcb export dxf` | 23 | 0 |
| `pcb export ps` | 23 | 0 |

Masked lines in these runs: Gerber `TF.CreationDate` (1,072 lines over the Gerber extensions), `.gbrjob` creation date
(40), PostScript `%%CreationDate` (80), SVG title with the date (20); the PDF `/CreationDate` through `plot::pdf_text`
(its 60 lines count under "netlist date", because the masked text holds `<date>`).

Before the line-end mask: gerbers, dxf and ps differed in 20 of 23 cases and svg in 10, each only by CRLF. `kicad-cli`
writes CRLF in the deprecated single-file SVG mode and LF in `--mode-multi`.

### All jobs (lane `output`, round 1)

Logs in `D:/kelvin/cli-jobs`: the full run on the build of `43f77806` (`full-*.txt`), then the failing filters again on
`525fa57d` (`r2-*.txt`), `66a86194` (`r3-*.txt`) and `7779a628` (`r4-1.txt`). Script: `run-filters.sh <tag> <filters>`.

| Job | Equal | Different | Differences |
| --- | --- | --- | --- |
| `fp upgrade`, `pcb upgrade`, `sch upgrade`, `sym upgrade` | 30, 22, 30, 30 | 0 | |
| `sch export bom` | 50 | 0 | |
| `sch export netlist` | 40 | 0 | |
| `sch export python-bom` | 30 | 0 | |
| `sch export pdf`, `ps`, `dxf` | 30 each | 0 | |
| `sch export svg` | 30 | 0 | (28 and 2 before the PNG writer of 2026-11-19) |
| `sch erc` | 58 | 2 | lane `checks`, round 4 (6 option sets): openair-max `--severity-all`, one `multiple_net_names` driver (`lane-checks.md`) |
| `pcb drc` | 48 | 25 | lane `checks`, round 4 (8 option sets): net tie `shorting_items` (microwave), `lib_footprint_mismatch` (sonde_xilinx, multichannel), violation order (openair-max; KiCad's own order changes between runs) (`lane-checks.md`) |
| `pcb export drill`, `pos`, `ipcd356`, `stats`, `gencad` | 23 each | 0 | |
| board plot jobs | see the table above | | |
| `jobset run` | 66 | 4 | the DRC job of microwave, multichannel_mixer and One-Air-Max lists other violations (lane `checks`); openair-max `all-destinations` only in the ERC report order (lane `checks`). The schematic parity difference is closed: a jobset DRC job looks up the schematic from its empty file name, as KiCad does (`PcbDrc.input_was_empty`) |

Fixed in this round, from the first full run:

- `sch export pdf|svg|ps|dxf` prints `Plotted to '<path>'.` per file and `Done.`, as `SCH_PLOTTER` reports them: the
  PDF as the resolved output path, the other formats as the absolute file path, both with native separators.
- The schematic plot resolves its output with `JOB::GetFullOutputPath` (the PDF default is `<root name>.pdf`), so a
  jobset destination receives the files and `${PROJECTNAME}` expands.
- The drill writers print native separators.
- `getBoard` saves the project's local settings as `LoadBoard` does (`SETTINGS_MANAGER::LoadProject`), also for a board
  that does not exist; eeschema's `LoadSchematic` loads the project only when the `.kicad_pro` exists
  (`eeschema_helpers.cpp` line 113), so `open_project` keeps that rule.
- GenCAD writes `BOARD::GetFileName`, the path as given to `getBoard`.
- Schematic plots in a jobset: KiCad keeps one loaded schematic for the run (`m_cliSchematic`), and each plot re-inserts
  the symbols of its sheets and of the root, so a later plot meets another item order. Before this, the PDF, PS and DXF
  plots of a run with an SVG plot first differed in item order; `ExportSchPlot::earlier_plots` replays the earlier
  plots (`plot.md`, "Plot order in a jobset").

Masks added: the DRC report `** Created on `, the `"date": "` of the JSON reports, the drill report `Created on `,
the IPC-2581 `<HistoryRecord ` and `<AvlHeader ` dates, the ODB++ EDA data date (`# 20…`). IPC-2581, ODB++ and GenCAD
files compare in the canonical form of `fab-export-compare` (`fab_export::canonical_fab_output`): KiCad meets the
footprints in heap-address order there. For GenCAD this is the `PART` and `PACKAGE` of a shape that several
footprints share; two `kicad-cli` runs on the same board differ in them (complex_hierarchy, kit-dev-coldfire-xilinx_5213,
pic_programmer: the cached `pcb export gencad` run against the cached jobset run).

Not modelled: KiCad also keeps one board for the board jobs of a run (`m_cliBoard`). No gate case shows a board job
that changes what a later job writes; Kelvin loads the board for each job.

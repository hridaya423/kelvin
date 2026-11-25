# finish-gates-sch: whole-corpus gates on `dev` (schematic, symbol and tool side)

Head: `dev` `266d44991` merged into `t3/schematic-lane-implementation`. Gate program: debug build of `xtask` (`C:/kelvin-build/target-gates-sch`), run from a copy (`C:/kelvin-build/gates-gates-sch/xtask.exe`), one gate at a time, logs next to it. Corpus: `D:/kelvin/ref/kicad/demos` and `qa/data`.

| Gate | Numbers now | Recorded before | Verdict |
| --- | --- | --- | --- |
| `comments` | 0 forbidden in 0 files | 0 | pass |
| `kicad-cli-check` | 0 places | 0 | pass |
| `roundtrip` (all kinds) | 768 byte-identical, 349 legacy, 3 failed | 3 corpus files fail the raw parser (`progress.md`) | known difference: `fakeboard.kicad_pcb`, `teardrop_offcenter_two_segment.kicad_pcb`, one `.kicad_mod` of `royalblue54L_feather` |
| `sch-roundtrip` | 690 identical, 0 different, 0 error, 2 newer than KiCad 10 | 689 / 0 / 0 / 2 (`sim-models.md`) | pass |
| `project-roundtrip` | 324 identical, 126 older-format, 1 different, 0 error (451 files) | 312 identical `.kicad_pro`, 21 older, 1 different (`project-manager.md`) | known difference: `keepout_disallow.kicad_pro` (one key out of order) |
| `erc-compare` | 361 equal, 61 equal apart from pointer order, 0 different, 1 known different, 2 refused by KiCad | 360 / 61 / 1 different (`progress.md`) | pass |
| `oracle erc` | stored 423, refused 2, failed 0 | 422 stored | pass |
| `netlist-compare` (9 formats) | kicadsexpr, kicadxml, orcadpcb2, cadstar, pads, allegro, pythonbom: 240 equal, 0 different, 2 KiCad failed; spice, spicemodel: 236 equal, 0 different, 6 KiCad failed | 239 equal, 2 KiCad failed (earlier); spice 227 equal, 8 different | pass |
| `netlist-read` | 24 of 24 kicad netlists equal, 6 of 6 legacy equal | | pass |
| `plot-compare svg` | 433 equal, 0 different, 0 Kelvin failed, 2 KiCad failed (192 roots) | 433 (`743a1851`) | pass |
| `plot-compare ps` | 380 equal, 0 different (147 roots) | 380 | pass |
| `plot-compare dxf` | 380 equal, 0 different (147 roots) | 380 | pass |
| `plot-compare pdf` | 147 equal, 0 different (147 roots) | 147 | pass |
| `sym-compare` | 1,734 equal, 0 different, 0 failed (44 libraries) | | pass |
| `drawing-sheet-compare` | 33 pages of every sheet, max difference 0; board plot 50 nm (exact at SVG 100 nm steps); 231 outline texts, 157 bitmaps | | pass |
| `sim-compare` | 31 projects equal (546 vectors identical, 0 different), 18 of 18 IBIS cache files equal; 3 workbooks "disabled in KiCad" fail as in KiCad | | pass |
| `legacy-lib-compare` | 19 equal, 0 different | | pass |
| `import-misc kicad_legacy_sch` | 15 roots: erc equal 14, svg 29 equal, 1 rejected by both | | pass |
| `variants` | 250 equal, 0 different; 3 BOM and 3 board-SVG cases print WAITING | 250 equal, 0 different | pass (the WAITING cases are in the cli-jobs and board-plot gates) |
| `settings` | 27 settings files | | pass |
| `settings-migrate` | 29 cases, 0 differ | | pass |
| `properties-check` | missing 0, extra 0, 0 mask/override differences, 5 incomplete getters or setters | 216 not ported (`progress.md`, old) | pass |
| `cli-parity` | 0 differences (53 child processes) | | pass |
| `action-audit` | done rows: 718 provable now, 176 present without a test, 14 absent | 0 absent (2026-11-21 23:04) | known difference, audit limit: the audit lost the menu table as evidence on 2026-11-22 (`c41420527`); each of the 14 rows (`SyncSelection`, `restartMove`, `generateBOMExternal`, `changeSheet`, `ddAppendFile`, `ddAddImage`, `loadProject`, `editOtherSch`, `editOtherPCB`, five `cvpcb.Control` events) names its handler and test under Kelvin's own names in its ledger note; no KELVIN_NAMES entry maps them |
| `library-load` | 155 of 155 footprint tables rows loaded, 15,468 items, 0 failures | | pass |
| `library-search-cases` | ran, slowest search 391 ms | | pass |
| `text-vars sch` | 433 files, 104,496 texts matched, 0 KiCad only, 0 Kelvin only, 2 failed (both refused by KiCad) | | pass |
| `design-blocks` | 59 equal, 0 different, 0 failed, 8 empty selections | | pass |
| `symbol-edit` | 9 cases, 12 files equal, 0 different | | pass |
| `fp-assign-gate` | 10 projects, 546 components compared, 0 projects with a difference | | pass |
| `rule-editor` | 54 of 54 rule files loaded, 0 parse errors; Kelvin as loaded: 54 same | 54 of 54 | pass |
| `vcs` | 21 of 21 cases passed | 21 of 21 | pass |
| `sch-build` | passed (4 child processes, upgrade of `power.kicad_sch` equal) | passed | pass |
| `import-project-sch` | 75 pass, 3 refused as KiCad refuses, 0 failed | | pass |
| `import-qa-cadstar` | 0 failures | | pass |
| `network-check` | 0 attempts, guard active (log of the engine test run) | 0 | pass |
| `cargo te` (engine tests, debug) | first run 2,786 passed, 1 failed, 16 ignored; after the fix below 2,787 passed, 0 failed | 2,720 (handoff) | regression fixed (see below) |
| `kelvin-app` tests (the app's bin, 1,539 listed; includes simulator, calculator, gerbview and drawing sheet editor tests) | 1,518 passed, 0 failed, 21 ignored (331 s) | 1,489 + 80 app (2026-11-19, older) | pass |
| `cargo test -p kelvin-cli -p kelvin-api -p xtask` | 20 + 4 + 19 + 1 + 1 + 48 passed, 0 failed (1 ignored) | | pass |
| `sch-edit-oracle` (seed 1, 100 sequences) | first run aborted at 1-79 (generator fault, below); after the fix 100 equal, 0 different, 30 rejected batches | 95 of 100 equal (2026-11-17, early); later runs not recorded with these arguments | pass after the fix |
| `sch-scene-compare` | 51 passed, 0 failed (agreement >= 0.95 within 2 px at 10 px/mm) | | pass |
| `cli-jobs-compare` jobs `sch upgrade`, `sch erc`, `sym upgrade`, `sch export` (netlist, bom, python-bom, svg, ps, dxf, pdf) | sch upgrade 39 of 39 equal; sch erc 78 cases, 76 equal, 2 equal apart from violation order, 0 different; sym upgrade 30 of 30 equal; sch export 351 of 351 equal | bom 104 equal (`01-cli.md`) | pass (the board jobs of this gate, `pcb *` and `fp upgrade`, belong to the other agent: not run here) |
| `import-cadstar sch` / `sch-pdf` | 2 pass, 3 refused as KiCad refuses, 0 failed | | pass |
| `import-pads sch` / `sch-pdf` | first run 10 pass, 1 failed (stale wording in the gate); after the fix 11 pass, 0 failed | 11 pass, 0 failed | regression fixed |
| `import-altium sch` / `sch-pdf` | 10 pass, 0 failed | | pass |
| `import-eagle sch`, `import-eagle project` | 3 pass; 5 pass; 0 failed | | pass |
| `core-fuzz` | schematics 45 files, 2,250 steps, 0 failures; boards 218 files, 10,900 steps, 0 failures; 1 board order note (`reverse_via`) | 0 failures (earlier, smaller runs) | pass |
| `barcode-compare` | 785 cases, 0 different, 0 harness failures | | pass |
| `kipy` | 147 calls, 147 passed, 0 failed | | pass |
| `kipy-wx` | 5 plugins listed and run headless, 0 failed | | pass |
| `api-compare` (whole corpus) | 168,458 responses, 168,415 equal, 43 failures: FlipItems pad 16 + 16, FlipItems group 6, HitTest on a tuning pattern member 5 | 165,328 of 165,328 equal (2026-11-19) | regression fixed for 38 (gate cases, below): second whole-corpus run after the fix 168,430 responses, 168,425 equal, 5 failures; the 5 HitTest tuning pattern cases are open (tuning pattern code: another agent) |
| `properties-sweep` (schematics and libraries; the 299 boards belong to the board agent) | the plain run was killed at 2,400 s and again at 7,200 s without output (it sweeps the boards first); run in 8 shards with `KELVIN_SWEEP_KINDS=sch`/`lib`, `KELVIN_SWEEP_SKIP` and `KELVIN_SWEEP_TAKE`: 423 schematics (2 not loaded: `issue24543`, `issue24544`, newer than KiCad 10), 287,793 items, 3,702,576 properties read, 3,041,186 set; 44 libraries, 27,616 items, 370,280 read, 324,661 set; 0 getters not ported, 0 get or set errors, 0 read-back differences, 0 saved byte differences | 0 errors over 422 schematics, 299 boards, 44 libraries | pass for sch and lib; the pcb part was not run to the end (the sweep of the boards takes more than 2 hours here) |

## Regressions found and fixed

1. `sch-edit-oracle` aborted at sequence 1-79 of the default run (`Schrittmotor.kicad_sch: Invalid hyperlink url 'x'`). Cause: the generator (`xtask/src/core.rs`, `changed_value`) appends `x` to every string property. The property `Hyperlink` is writable now (properties-2 ported it), so the generator wrote `(href "x")`, which KiCad's own parser (and the port's `validate_hyperlink`) refuses to read back. Fix: the generator writes a valid URL for `Hyperlink`. Commit `c46efe548`.
2. Engine test `sim::simulator::tests::a_run_shows_the_vectors_that_exist_while_it_goes_and_a_stop_ends_it` failed here, every time, in 0.1 s. Cause: the netlist used `.tran 1n 1` (1e9 points); ngspice asks for 32 GB and gives up when less is free (here 26 GB free), so the run ends without the stop. Fix: `.tran 1n 5m` (same commit). The app simulator tests (`cargo test -p kelvin-app --bin kelvin-app simulator`) pass here: 51 passed, 0 failed.

3. `api-compare` on the whole corpus: 38 of 43 failures were two wrong expectations of the FlipItems cases that were added on 2026-11-23 (`e035fafe0`) and run on a sample only. (a) "FlipItems (pad back) / (restored pad)": the case picked the first symmetric pad and expected two flips to restore it. A pad on all copper layers of a board with fewer than 32 copper layers loses its inner layers on the first flip (KiCad's `LSET::Flip` is not an involution there), so the restore cannot hold; the case now takes a pad whose layer set survives two flips. (b) "FlipItems (group restored)": on the six `teardrop_*` boards the derived teardrop zones are rebuilt with new ids after each edit, so the member text differs; the comparison skips teardrop zones. Commit `3dcbba689`; `api-compare issue4257`, `teardrop_spike`, `issue8407` now 484, 448, 976 of the same number of responses equal. The whole corpus ran again after the fix (20 minutes): 168,430 responses, 168,425 equal, the 5 failures are the HitTest cases of item 4.
3b. `import-pads sch` failed on `issue23420_codepage_schematic.txt`: the gate lists it as a file whose page KiCad cannot read back (decal `CAP\POL-V-OP`, a backslash is not legal in a `LIB_ID`), and accepted only the message `KiCad did not re-save ...`. Since the oracle helper of 2026-11-22 (`d23dc4771`) the message reads `kicad-cli upgrade of ...: ended with exit code 3, the gate expects [0]`. The gate accepts both now. Commit `2f99e9a5f`. No change to the importer.
3c. Known, not a regression (pending since 2026-11-18 in `variants.md`): the `variants` gate prints 6 `WAITING` cases. 3 BOM cases (`complex_hierarchy`, `pic_programmer`, `ecc83-pp`, variant `Full`): the BOM export writes `FULL ` where KiCad writes `FULL Full`, so `${VARIANT}` is not expanded in a variant field of the BOM. 3 board SVG cases with variant `Lite` (board plot: the other agent). The `cli-jobs-compare` gate does not run a BOM with a scripted variant field, so it stays equal.
4. Open, not worked on: 5 `HitTest (the middle of a member of a tuning pattern)` failures (`cm5_minima/CM5_MINIMA_3`, `drc_skew` and others): tuning pattern code.

## pcbnew-compare (Python gates; four demo boards `interf_u`, `pic_programmer`, `StickHub`, `One-Air-Max`; report only)

| Flag | Numbers | Verdict |
| --- | --- | --- |
| default | 320,962 calls, 320,942 equal, 20 different, 0 missing (4,096 s) | open: (a) KiCad's own `pcbnew` process crashes with 0xC0000005 on `interf_u` (after 79,441 calls) and `One-Air-Max` (after 82,099 calls) at the call `pr.bezier.loose.footprint.box`; the 4 calls after it print "only kelvin" per board (10 of the 20); (b) `item.GetEffectiveShape(F_Cu)` on a pad (`StickHub`: 6 pads + `ei2.shape.effshape` + `.layer`; `One-Air-Max`: `ei2.shape.effshape` + `.layer`): KiCad returns a `SHAPE` object, Kelvin raises `TypeError` (10 of the 20). Both are in `crates/api/python/pcbnew` (another agent). |
| `--pyapi-read` | 14,927 calls, 14,927 equal, 0 different (12 s) | pass |
| `--read` | 32,418 calls, 32,418 equal, 0 different (13 s) | pass |
| `--pyapi2` | 23,176 calls, 23,170 equal, 6 different (the `GetEffectiveShape` TypeError of the default run, `StickHub` 6 pads) | open (pcbnew package, another agent) |
| `--step` | 1,332 calls, 1,332 equal, 0 different | pass |
| `--notes-b` | 42,508 calls, 42,508 equal, 0 different | pass |
| `--plugins` | 82 calls, 82 equal, 0 different (938 s) | pass |
| `--extra` | 72,329 calls, 72,295 equal, 34 different (2,350 s): 24 `PCB_VIA.IsPointOnEnds` (`start`, `end`, `middle` give oracle 512, 1024, 0 and Kelvin 1536 on `interf_u`, `pic_programmer`, `StickHub`, `One-Air-Max`, 6 each), 10 `GetEffectiveShape` TypeError (as above) | open (pcbnew package, another agent) |

## Gates not run

- Board and footprint side (the other agent): `pcb-roundtrip`, `pcb-scene-compare`, `board-plot-compare`, `fp-svg-compare`, `fab-*`, `gerber-export-roundtrip`, `drc-compare`, `drc-rules`, `zones-*`, `connectivity-compare`, `ipc356-compare`, `pcb-edit-*`, `fp-edit-oracle`, `sync-compare`, `generators-*`, `model3d-compare`, `render3d-*`, `step-check`, `idf-check`, `hyperlynx-check`, `specctra-*`, `route-oracle`, `pns-regressions`, `import-compare` for board formats, `text-vars pcb`, the pcb and footprint jobs of `cli-jobs-compare`, the board part of `properties-sweep`.
- Not run, with reason: `gen-actions` (rewrites generated source), `parity <date>` (ran for the numbers, its write to `docs/parity.md` reverted), `frame-times`, `pcb-edit-bench`, `render3d-bench` (speed work, out of scope), `pcm-live` (network), `package`, `package-check` (packaging), `plot-order` (needs one hand-picked KiCad SVG), `erc-proof`, `erc-oracle`, `netlist-oracle` (fill or probe the oracle store; `erc-compare` and `netlist-compare` already read it), `sch-write`, `netlist-write`, `settings-migrate` ran, `properties-dump` (prints one table).
- Tests that need the user's desktop session: 16 ignored engine tests and 21 ignored app tests (`C:/kelvin-build/run-interactive-tests.cmd`, the user starts it).
- Gerbview, calculator and database: no `cargo xtask` gate exists; their evidence is the tests of `cargo te` (2,787 passed) and the app tests (1,518 passed).

## Ledger tools

- `cargo xtask parity-without-oracle` and `cargo xtask parity <date>` failed on 2026-11-25 with `a row does not have 8 cells`: 39 rows of `docs/parity/02`, `06`, `08`, `11`, `12` and `13` had a plain `|` inside a cell (the tool splits on every `|`; a `\|` is escaped) or no closing `|`. Repaired (pipes inside a note became `\|`, closing pipes added; no word of any note changed). After the repair: `parity-without-oracle` 1,199 `done` rows without a KiCad oracle, weight 2,726; `parity 2026-11-25` (not written to `docs/parity.md`, to keep the merge quiet): 2,536 rows, weight 5,735, weighted done: engine 100.0 %, app 98.7 %, both 99.5 % (99.7 % with half of partial); unweighted both 99.8 %. Open rows by area: "Actions: shared framework" 97.2 % weighted done.

## Not machine-checked by a gate (read-only checks)

- Parity ledger against KiCad's lists (point 5), checked 2026-11-25 with scripts against `D:/kelvin/ref/kicad` (`kicad-cli` crawl through `C:/kelvin-build/kcli.cmd`):
  - Actions: 907 unique `TOOL_ACTION` names in the sources (all `.cpp` outside `qa/`, `thirdparty/`, `scripting/`); 906 appear in `docs/parity/*.md`. The one without a row is `common.Control.Fake` (`common/hotkey_store.cpp:219`), a stand-in that `HOTKEY_STORE::Init` builds on the stack to read the name of the "Common" section; it is not a user action. No row is missing.
  - `kicad-cli`: 43 leaf commands from `--help` run recursively; each has a row in `01-cli.md`. No row is missing.
  - Not redone here: the dialog list (`11-dialogs.md`, from the `*_base.fbp` files; the list check of 2026-11-23 in `docs/handoff.md` section 3 added 27 dialog rows) and the file format list.

## For the orchestrator

- `sh C:/kelvin-build/user-files-check` fails (checked 2026-11-25 17:27 and 20:15): the write time of the user's `kicad_common.json` is 2026-11-24 22:24:35; the baseline in `C:/kelvin-build/user-files-baseline.txt` says 2026-11-21 14:45:02. The time is earlier than this session (it began 2026-11-25 17:00), and it did not change between my two checks. My only direct `kicad-cli` calls were `C:/kelvin-build/kcli --help` and `kcli.cmd <command> --help` (a crawl of the help text, 60 calls, through the wrapper, which sets `KICAD_CONFIG_HOME` and `KICAD_CACHE_HOME`); every other call went through `cargo xtask`. I did not repair the file. Another agent or the user wrote it on 2026-11-24 at 22:24.

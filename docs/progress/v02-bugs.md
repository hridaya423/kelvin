# v0.2 lane `bugs`

Branch `lane/bugs`, cut from `v02` at `31bcf4c48`; `v02` merged at `8c5ca8a66`. Seven faults and three more from the
orchestrator. Test binaries run through `~/kelvin-build/tmp-bugs/run-bin.sh` (the `lane-cargo` environment, with an
alarm). `run-ng.sh` also sets `KELVIN_NGSPICE=/opt/homebrew/lib/libngspice.dylib`.

## Done

### 1. Refilled zones refused: `id … is already in use` (`954b6fa35`)

Cause: KiCad lets items share a uuid (legacy modules with one `tstamp`; a teardrop id is track id XOR pad id and can
equal a footprint id). `zone.merge_filled` addressed zones, vias and footprints by id, and `Commit::add` refused a new
teardrop whose id existed. Neither is a load fault.

Fix: the merge addresses items by slot (`commit.replace_slot`, `remove_slot`, `append`); `touched()`,
`mark_dirty` and `recalculate` use `Design::locate_near`.

Test: `core::pcb_zone_merge_tests` on both boards. Before: `ZoneFill-4.0.7: zone.merge_filled: id f765d7fb-… is already
in use`. After: pass (keep, one undo, redo, second fill).

Oracle (KiCad 10.0.8 on the PC, `pcb drc --refill-zones --save-board` through `C:/kelvin-build/kcli`, compared on the
Mac with a temporary patch of `xtask oracle zones` that ran the kept path, then restored): ZoneFill-4.0.7 "zone.fill
kept … equal, 1 zones"; issue19405 "equal, 1 zones", the teardrop zone block is byte-identical (1710 bytes) and the whole
file differs only in two random uuids. The full `oracle zones` gate did not run.

### 2. DRC "Save report" ran the whole DRC again on the UI thread (`9ce84f5ad`)

Cause: `save_report` called the report command, which runs the checker.

Fix: the DRC report is written from the markers of the dialog (`DrcInput::marker_report`, the same text builder as the
command), on a thread named `kelvin-report`.

Test: `a_saved_drc_report_lists_the_markers_of_the_dialog_without_running_the_check_again`. Before: after "Delete All"
the saved report listed 41 violations. After: pass. The ERC dialog's Save report still runs ERC again, now off the UI
thread.

### 3. An empty board opened at 5,291,666 % (`17028a716`)

Cause: zoom to fit used the bounding box of the items, which is empty.

Fix: KiCad's document extents: a board without items fits its page (`board_bbox.rs` `document_extents`).

Test: `fitting_a_board_with_no_outline_frames_its_page_as_kicad_does`. Before: zoom 20 at (-6.3, -0.5). After: the A4
page. Headless snapshots `tmp-bugs/snaps/empty-before.png` and `empty-after.png` (88 %, the page and its sheet), and
`empty-drc-after.png`: the "malformed outline" marker is small at the page origin.

### 4. Eagle import wrote an `UNDEFINED` layer (`390368193`, `bc1b31884`)

Cause: Kelvin's project import ran KiCad's command-line path, whose `DefaultLayerMappingCallback` keeps
`UNSELECTED_LAYER`. KiCad 10.0.8's own `kicad-cli pcb import` writes 11 and 16 `"UNDEFINED"` items for the two boards and
then refuses to load them (checked on the PC). KiCad's GUI import runs `DIALOG_MAP_LAYERS` "Auto-Match Layers", which
leaves such layers unmatched, and the importer skips their items.

Fix: the project import matches as the dialog does (`auto_match_layers`). `kelvin` jobs that mirror `kicad-cli` are
unchanged. `xtask import-eagle project` compares without the `UNDEFINED` items of the CLI's file.

Test: `an_eagle_import_without_a_layer_mapping_writes_a_board_that_opens_again`. Before: 11 `UNDEFINED`. After: 0, the
board opens. The `import-eagle project` comparison for `test_eagle` and the AHT20 board, run on the Mac against KiCad
files fetched from the PC: no board difference and no load error.

Not ported: the layer dialog lists nothing for Eagle (the user cannot remap by hand).

### 5. CJK boxes: KiCad has no such fallback, no code change

The task's premise does not hold. KiCad 10.0.8:

- `STROKE_FONT` draws from `newstroke`, which holds the CJK range. It has no fontconfig fallback. Kelvin draws the same
  glyphs (16 code points of U+4E00–9FFF are missing in both; Hangul are placeholder boxes in both).
- `OUTLINE_FONT` shapes with one face and has no per-glyph fallback. A face that is not installed is substituted
  (`NotoSerifCJKsc-Medium` became `Noto Sans Regular` on the PC) and its `.notdef` boxes are drawn.
- KiCad's EasyEDA importer sets the face `NotoSerifCJKsc-Medium`.

Evidence: KiCad 10.0.8 on the PC, `pcb export svg` of a board with stroke, `NotoSerifCJKsc-Medium` and Arial text, and of
KiCad's own import of the EasyEDA `USBMETER` board: stroke `中文` renders, both outline faces draw boxes. Kelvin's
headless snapshots show the same glyphs and boxes in the same places (`tmp-bugs/snaps/cjk-kelvin.png`, `usb-kelvin.png`
beside `tmp-bugs/cjk/cjk.png`, `usb-silk.png`).

Possible gap, not verified: Kelvin's stand-in for fontconfig ignores the locale preference (`FC_LANG`) that
`FcDefaultSubstitute` adds, so on a Chinese locale KiCad may pick a CJK face where Kelvin does not.

### 6. Unbounded recursion on user input (`4e8a1a329`, `442b86709`)

Numeric and text expression parsers (`libeval/numeric.rs`, `text_eval/parser.rs`) have KiCad's bound: Lemon's default
stack of 99 symbols; an overflow drops the stack and the token and parsing goes on, with no error flag.
`libeval/codegen.rs` `prepare_tree` is iterative.

KiCad has no bound in four other readers. Kelvin's refusals are in a separate commit and listed below: text markup
(also made linear: it was exponential on unclosed `~{`), S-expression lists, VRML 2 nodes, SPICE `.include` of itself.

Tests: `libeval::tests_nesting` (9). Before: stack overflow aborts, `did not end in 30 s` (markup), wrong values at the
depth limit. After: 28/28 in `libeval`.

### 7. Tests that passed without running (`6589f5323`, `917b92396`, `fc176c12c`)

Cause: tests returned early when a `D:/kelvin/...` or `C:/kelvin-build/bench` path did not exist. `v02` added
`test_skip::skipped()`, which prints a line and still passes.

Fix: every corpus path goes through `test_ref` (`reference`, `demo`, `corpus`; each corpus design is a private copy).
A missing reference panics with its path. Tests that need a tool or data this Mac cannot have are `#[ignore]` with the
reason. `test_skip.rs` is removed. One test in `plot_board_tests` had no `#[test]` and never ran.

| References | `v02` at `8c5ca8a66` | `lane/bugs` |
| --- | --- | --- |
| `D:/kelvin` strings in `crates/app/src` | 250 in 155 files | 0 |
| `D:/kelvin` strings in `crates/engine` | 17 | 2, both paths that must not exist |
| `C:/kelvin-build/bench` strings in `crates` | 4 | 0 |
| `D:/kelvin` strings in `crates/cli`, `crates/render` | 4 | 4 |
| `test_skip::skipped()` calls in `crates` | 1075 | 0 |

Counts of the `kelvin-app` unit tests on this Mac (`--test-threads=8`, `libngspice` named):

| | `v02` at `8c5ca8a66` | `lane/bugs` |
| --- | --- | --- |
| tests in the binary | 1741 | 1743 |
| reported as passed | 1722 | 1717 |
| of those, printed `skipped: … did not run` | 979 | 0 |
| ran (passed or failed) | 744 | 1720 |
| failed | 1 (`state_stays_small…`) | 3 (stock data, below) |
| ignored | 18 | 23 |

The `v02` figure is a run with `--nocapture`; 744 counts only the skips that announced themselves. The `lane/bugs`
figures are one full run at `fc176c12c` plus reruns of its seven failures after `84be76634`, not a second full run.
`plugin_watch` (1) and the library tests (20) pass.

`cfg(windows)` test files (`interactive_bench.rs`, `package_window_tests.rs`) were edited and not compiled: no PC build.

### Orchestrator's three (`4cd8260aa`)

- `state_stays_small…`: `State` was already over the limit at `31bcf4c48` (33,312 bytes) and 34,160 on `v02`. The agent
  cache (4912), the project manager (2112) and the net colour cache (1056) are boxed. The limit is unchanged; the test
  passes.
- `move_carries_the_selected_symbol_alone…`: broke at `4e564eb4a` (Move keeps wires attached by default, as
  `v02-craft.md` intends). The test now turns the setting off to pin KiCad's plain Move; `rubber_tests` cover the
  default.
- `an_edit_reaches_the_app_within_fifty_milliseconds`: moved to its own test binary, `tests/plugin_watch.rs`. Same limit.

## Full app run on this Mac

One full run before the last test fixes (`fc176c12c`, load average up to 135): 1715 passed, 7 failed, 21 ignored of
1743; `plugin_watch` 1 passed. `~/kelvin-ref` unchanged. All 7 had passed on `v02` only by returning early.

| Test | Cause | Now |
| --- | --- | --- |
| third level of a menu | the board's context menu has no three-level path, so the test always returned early | builds a three-level menu; passes |
| a long run stops on request | `libngspice` 47 refuses `.tran 1n 1000` at once (it needs 29 TB), so nothing ran to be stopped | runs `.tran 1 1001 1000 1n`; passes |
| every typed letter on the largest bench board | a 4 ms wall-clock bound in a debug build: 8.2 ms for `a`, 10.4 ms for `g` at load above 150 | ignored with that reason; not known whether it holds on an idle machine |
| the 3D view lists each missing model | no stock 3D models on this Mac | ignored with that reason |
| BOM generator, dialog default action, API plugin | stock data of this Mac, below | fail with the missing path; pass with complete stock data |

## For the orchestrator

- **A window may have appeared on the MacBook on 2026-12-04 at about 15:52.** A loop of this lane ran
  `target-bugs/debug/deps/kelvin_app-bcfe50bb73b389f8 --list`. That file was the real app, not a test binary. It ran for
  about 3 minutes as a foreground process, and the window list showed one 136×132 window of it. The process was stopped by
  its pid. No settings file under the KiCad or Kelvin preference folders changed.
- Stock data of the Mac (`~/kelvin-build/stock/share/kicad`) lacks `plugins/` (KiCad's `eeschema/python_scripts`),
  `schemas/api.v1.schema.json` (`api/schemas`) and `3dmodels/`. Three tests fail with that message until the first two
  are copied in: the BOM generator test, the dialog default-action test and the API plugin test. All three pass with a
  scratch stock folder that has them (`tmp-bugs/rerun-stock.log`).
- `lane-cargo` sets `KELVIN_NGSPICE=none` when `ngspice_con` is not on `PATH`. Tests that need ngspice now fail under
  it instead of passing. The numbers above name `/opt/homebrew/lib/libngspice.dylib`; `lane-cargo` should do the same.
- A test run keeps its private copies of reference projects in `TMPDIR/kelvin-reference-<pid>`; empty it between runs
  (the full run left 387 MB of temporary files).
- PC: 2026-12-04, drive D had 22.9 GB free, under the 25 GB floor of rule 27, so no build started there. Only
  `kicad-cli` ran. The `xtask` gates of faults 1 and 4 ran on the Mac against files fetched from the PC.
- Decide four deviations of `docs/deviations.md` "Lane bugs (v0.2)" (`442b86709`; the commit reverts alone).
- Decide fault 5: exact parity (present state), or an opt-in canvas-only CJK fallback.
- One test still names `D:/` and nothing else: `crates/cli/src/cli/pcb_render.rs:392`
  (`the_ray_tracer_draws_a_demo_board…`). It fails loudly on this Mac. The two-line change to `KELVIN_REF` was not
  compiled, because the free disk fell under `lane-cargo`'s 12 GB floor (11.2 GB), so it was not committed. The other
  three strings are fallbacks of `KELVIN_REF` in `tests/mcp.rs` and an example's default output folder. The test suites
  of `kelvin-cli` and `kelvin-render` did not run in this lane.
- Disk: the free space of the Mac was 11.2 GB at the end, under the floor.
- Not verified: the full `oracle zones` gate; the whole engine test suite; the Windows-only tests.
- Seen, not examined: a run that ngspice itself refuses (out of memory) ends with no error in the simulator, only
  text in its log. Not compared with KiCad.
- Seen, not examined: the context menu's conditions walk all board items several times per open (`only_types` →
  `parts` → `all_items`), which is slow on the jetson board.

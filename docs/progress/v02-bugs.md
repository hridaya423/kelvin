# v0.2 lane `bugs`

Branch `lane/bugs`, cut from `v02` at `31bcf4c48`. Seven faults. Test binaries run through
`~/kelvin-build/tmp-bugs/run-bin.sh` (the `lane-cargo` environment, 900 s alarm). "Before" runs use the test binaries
built from the unfixed sources (`tmp-bugs/engine-before`, `tmp-bugs/app-before`) with the same test names.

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

### 4. Eagle import writes an `UNDEFINED` layer (`390368193`, `bc1b31884`)

Cause: Kelvin's project import ran KiCad's command-line path, whose `DefaultLayerMappingCallback` keeps
`UNSELECTED_LAYER`. KiCad 10.0.8's own `kicad-cli pcb import` writes 11 and 16 `"UNDEFINED"` items for the two boards and
then refuses to load them (checked on the PC). KiCad's GUI import runs `DIALOG_MAP_LAYERS` "Auto-Match Layers", which
leaves such layers unmatched, and the importer skips their items.

Fix: the project import matches as the dialog does (`auto_match_layers`). `kelvin` jobs that mirror `kicad-cli` are
unchanged. `xtask import-eagle project` compares without the `UNDEFINED` items of the CLI's file.

Test: `an_eagle_import_without_a_layer_mapping_writes_a_board_that_opens_again`. Before: 11 `UNDEFINED`. After: 0, the
board opens, footprints and `Edge.Cuts` are there. The `import-eagle project` comparison for `test_eagle` and the AHT20
board, run on the Mac against KiCad files fetched from the PC: no board difference and no load error.

Not ported: the layer dialog lists nothing for Eagle (the user cannot remap by hand).

### 6. Unbounded recursion on user input (`4e8a1a329`, `442b86709`)

Numeric and text expression parsers (`libeval/numeric.rs`, `text_eval/parser.rs`) now have KiCad's bound: Lemon's
default stack of 99 symbols; an overflow drops the stack and the token and parsing goes on, with no error flag.
`libeval/codegen.rs` `prepare_tree` is iterative.

KiCad itself has no bound in four other readers; these are refusals of Kelvin's own, in a separate commit, listed under
"For the orchestrator": text markup (also made linear: it was exponential on unclosed `~{`), S-expression lists, VRML 2
nodes, SPICE `.include` of itself.

Tests: `libeval::tests_nesting` (9). Before: stack overflow aborts (numeric, text, long chain, lists, VRML, include),
`did not end in 30 s` (markup), wrong values at the depth limit. After: 28/28 in `libeval`.

## Fault 5: CJK boxes — no fallback exists in KiCad

The task's premise does not hold. KiCad 10.0.8:

- `STROKE_FONT` draws from `newstroke`, which holds the CJK range; it has no fontconfig fallback. Kelvin draws the same
  glyphs (16 code points of U+4E00–9FFF are missing in both; Hangul are placeholder boxes in both).
- `OUTLINE_FONT` shapes with one face and has no per-glyph fallback. A face that is not installed is substituted
  (`NotoSerifCJKsc-Medium` became `Noto Sans Regular` on the PC) and its `.notdef` boxes are drawn.
- KiCad's EasyEDA importer sets the face `NotoSerifCJKsc-Medium` from the file.

Evidence: KiCad 10.0.8 on the PC, `pcb export svg` of a board with stroke, `NotoSerifCJKsc-Medium` and Arial text, and of
KiCad's own import of the EasyEDA `USBMETER` board: stroke `中文` renders, both outline faces draw boxes, every Chinese
text of the imported board is boxes. Kelvin's headless snapshots of the same two boards show the same glyphs and boxes in
the same places (`tmp-bugs/snaps/cjk-kelvin.png`, `usb-kelvin.png` beside `tmp-bugs/cjk/cjk.png`, `usb-silk.png`).

Decision: no code change. A fallback would draw on the canvas what no plot, Gerber or KiCad shows. It is a deviation the
orchestrator has to decide.

Possible real gap, not verified: Kelvin's stand-in for fontconfig ignores the locale preference (`FC_LANG`) that
`FcDefaultSubstitute` adds, so on a Chinese locale KiCad may pick a CJK face where Kelvin does not.

## In work

- 2 (Save report) and 3 (empty board zoom): fixed in the worktree, tests failed before, rebuild running.
- 7 (test honesty).

## For the orchestrator

- PC: 2026-12-04, drive D has 22.9 GB free, under the 25 GB floor of rule 27, so no build starts on the PC. Only
  `kicad-cli` ran there. The `xtask` gates of faults 1 and 4 ran on the Mac against files fetched from the PC.
- Decide four deviations of `docs/deviations.md` "Lane bugs (v0.2)" (`442b86709`; the commit reverts alone).
- Decide fault 5: keep exact parity (done), or add an opt-in canvas-only CJK fallback.

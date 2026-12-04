# v0.2 lane drccrash

Report from an outside tester on the public release `v0.1.0-preview.1` (platform and board unknown): "when I tried DRC it crashed".

Goal: find every way that DRC from the app, the `kelvin` CLI and MCP can crash or abort on the release, fix each cause, prove it.

## Causes found

### 1. Zone fill nests zone jobs on one stack until it overflows (the likely report)

- Path: Run DRC with "Refill all zones before performing DRC" (on by default) → `kelvin-drc` thread → `DrcInput::refill_zones` → `zone_fill::first_pass` → `run_dag`. Same path in `kelvin pcb drc --refill-zones` and in every fill (Fill All Zones, MCP).
- Root cause: `run_dag` spawned one rayon job per zone on the global pool (`scope_fifo`); each zone calls `inner_pool().install(...)`. A rayon worker that blocks in `install` on another pool (`in_worker_cross` → `wait_until_cold`) runs other queued jobs of its own pool on its own stack, so zone fills nest, one per queued zone, until the 2 MB worker stack overflows. Rust then aborts the whole process (no panic, no message). Fewer worker threads mean more zones queued per worker, so a 2 to 8 thread laptop hits it on boards that a 14-core Mac fills fine. Introduced by the speed change `c16a36ea4` (2026-11-29); KiCad's filler has fixed worker threads that pull zones from a queue.
- Reproduction on the published macOS release, unmodified: `RAYON_NUM_THREADS=4` (or 2) `kelvin-app --scene drc --snap out.png qa/data/pcbnew/issue21482/issue21482.kicad_pcb` → exit 134 after 2 to 3 s, `thread '<unknown>' (…) has overflowed its stack` / `fatal runtime error: stack overflow, aborting`. macOS crash reports (`~/Library/Logs/DiagnosticReports/kelvin-app-2026-12-04-081456.ips`, `-081749`, `-081754`, `-081756`) show the stack: `zone_fill::first_pass` closure → `Filler::fill_single_zone` → `ThreadPool::install` → `Registry::in_worker_cross` → `WorkerThread::wait_until_cold` → the next `first_pass` job, six levels deep at a 512 KB stack. Whole corpus with 4 threads (release, stock library tables): 306 exit 0, 1 exit 134 (`issue21482`). With the default 14 threads on this Mac the board passes, but only with 2 MB: it aborts at 512 KB, 768 KB, 1 MB and 1.5 MB (`RUST_MIN_STACK`).
- Fix: `crates/engine/src/pcb/zone_fill/dag.rs`. Zones run on `rayon::current_num_threads()` scoped OS threads (`kelvin-zone-fill`) that pull ready zones from a FIFO queue in the same dependency order (seeds by area as before, a zone becomes ready when the zones it reads are filled). A thread that blocks in `inner_pool().install` only waits. A panic in a zone stops the other threads and reaches the caller as before. Each fill goes to its own slot, so the result does not depend on the schedule.
- Pin: `pcb::zone_fill::dag::tests::a_zone_waiting_on_the_inner_pool_never_runs_another_zone_on_its_stack` (256 zones that each block in the inner pool; the old `run_dag` ran 85 of them nested on one stack: `left: 85, right: 1`; the new one runs 1). `every_zone_runs_once_and_after_the_zones_it_reads` pins the order.

### 2. Rule expression nesting overflows the parser's stack

- Path: a custom rules file (`<board>.kicad_dru`) whose condition or value nests a few thousand levels (`((((…))))`, `!!!!…`, `----1mm`). The board-lookup thread compiles the rules at open (`kelvin-board-lookups` → `pcb_courtyard_conflicts::prepare` → `DrcEngine::new`), and the DRC thread compiles them again.
- Root cause: KiCad parses rule expressions with a Lemon parser (a stack of 100 entries; an overflow empties it without an error). Kelvin's `Compiler` is a recursive-descent parser, one recursion per level and no limit.
- Reproduction on the release app: 5,000 nested parentheses, 5,000 `!` or 5,000 `-`: exit 134 at open, `thread 'kelvin-board-lookups' has overflowed its stack` (crash reports `kelvin-app-2026-12-04-081557.ips`, `-081558`). 2,000 levels still pass, so no real rule hits it; it is a crash that KiCad does not have.
- Fix: `Compiler::parse_expr` stops at 100 levels with KiCad's grammar error "Syntax error". Deviation entry "Rule expressions nested deeper than KiCad's parser stack" in `docs/deviations.md`.
- Pin: `libeval::tests::nesting_deeper_than_the_kicad_parser_stack_is_a_syntax_error_not_a_stack_overflow` (before the fix the test process aborted: `has overflowed its stack`, SIGABRT).

## Searched and found clean (release, before any fix)

All runs use the published files: `Kelvin-macos-arm64.dmg`, `Kelvin-windows-x64.exe` (7-Zip archive, extracted on the PC), `Kelvin-linux-x86_64.tar.xz` (WSL Ubuntu 22.04 on the PC, Mesa Vulkan). Corpus: 307 `.kicad_pcb` of `demos` and `qa/data`, copied to scratch.

| Run | Path | Boards | Result |
| --- | --- | --- | --- |
| macOS app, no library table | `--scene drc` (Run DRC, refill, `take_check`, markers, panel) | 307 | exit 0, no panic; jetson 23 s, 2.3 GB |
| macOS app, stock library tables | same | 303 + 4 big | exit 0 (library-parity compare runs) |
| macOS CLI | `pcb drc --severity-all --schematic-parity --refill-zones` | 307 | 302 exit 0, 5 KiCad load refusals (exit 3 or 255) |
| macOS edge cases | app | new-project stub board, board without project, malformed `.kicad_dru`, `.kicad_dru` that is a folder, read-only folder, no outline | exit 0 |
| macOS single-defect boards | CLI with all options, then app | 59 (zero-length/width tracks, degenerate arcs, 1- and 2-point zones, bow-tie zone, ±2000 mm items, zero vias and pads, empty custom pads, degenerate courtyards, zero dimension, empty text…) | exit 0 |
| macOS foreign imports | MCP `project_import_board` → `open` → `drc_markers`, then app | 106 files: 73 imported and checked, 24 refused as KiCad refuses; app on 98 projects | no crash |
| macOS custom rules | CLI, then app for the deep ones | 21 rules files (regex, unknown functions, 1e300, 0/0, 3,000 rules, every constraint, bad assertions, binary bytes, emoji) | exit 0, except the deep nesting (cause 2) |
| macOS scripted session | palette "DRC", pages, severity toggles, right-click menu, Run DRC twice, Delete all markers, Save report (file dialog), marker steps | pic_programmer, EasyEDA import with 1,535 violations, jetson, coldfire | exit 0, reports 22 KB to 1.1 MB |
| Mac mini live window | `open -n Kelvin.app --args --scene drc` (result through `try_recv`) | pic_programmer, jetson, video, coldfire | app alive, fills merged |
| Windows app, stock library tables | `--scene drc` | 307 | 307 exit 0 |
| Windows CLI (1 MB main stack) | all options | 307 | 302 exit 0, 5 KiCad load refusals |
| Linux CLI | all options | 307 | 302 exit 0, 5 KiCad load refusals |
| Linux app (software Vulkan, ~100 s per launch) | `--scene drc` | 14 largest/zone-heavy | exit 0 |

The app already has a boundary for a panic on the DRC thread: the thread works on a copy of the board, and a dropped result channel becomes the toast "DRC not run: The check stopped before it finished." A stack overflow cannot be caught; both causes above were overflows.

## Not crashes (recorded, outside this lane)

- An empty board (new project stub) opens at zoom 5,291,666 %; its "Board has malformed outline" marker fills the view after DRC.
- After DRC with refill, `zone.merge_filled refused: id … is already in use` on `qa/data/cli/artwork_generation_regressions/ZoneFill-4.0.7.kicad_pcb` and `qa/data/pcbnew/issue19405/roundrect_teardrop.kicad_pcb`: the refilled zones are not kept.
- Save report re-runs the whole DRC on the UI thread (`checks/edit.rs` `save_report`).
- Two Eagle imports without a layer mapping write items on an undefined layer, and the board then refuses to load (`test_eagle_23016/test_eagle.brd`, `Adafruit-AHT20-PCB/…brd`).
- `kelvin pcb drc` refuses non-KiCad boards ("Expecting '('"), where KiCad's CLI loads them through its plugins.
- CJK glyphs render as boxes on the board canvas (EasyEDA import).
- `libeval/numeric.rs` (the numeric field evaluator) was not checked for the same recursion.

## For the orchestrator

- New deviation (cause 2): "Rule expressions nested deeper than KiCad's parser stack" in `docs/deviations.md`.

## Evidence after the fix

The fixed binaries are `cargo build --release -p kelvin-app -p kelvin-cli` at `f67f1371d`, copied into a copy of the published bundle (macOS `fix/Kelvin.app`, Windows `D:/kelvin/build/tmp-v02-drccrash/fix/Kelvin`), so the stock data and settings are the release's.

| Run (same command before and after) | Release | Fixed |
| --- | --- | --- |
| macOS app `--scene drc` issue21482, `RAYON_NUM_THREADS=4` | exit 134, stack overflow, 2 s | exit 0, 41 s, 973 violations (759 errors, 214 warnings, creepage included) |
| same, `RAYON_NUM_THREADS=2` | exit 134 | exit 0, 36 s |
| same, default threads, `RUST_MIN_STACK` 512 KB / 1 MB | exit 134 / 134 | exit 0 / 0 |
| macOS CLI `pcb drc --refill-zones` issue21482, 2 threads | exit 134, stack overflow | exit 0, "Found 973 violations" |
| Windows app issue21482, 4 and 2 threads | `thread '<unknown>' has overflowed its stack` | exit 0 (56 s, 48 s), no overflow |
| Windows CLI `pcb drc --refill-zones` issue21482, 2 threads | stack overflow | exit 0, "Found 973 violations" |
| macOS app, whole corpus (307), 4 threads, stock libraries | 306 exit 0, 1 exit 134 | 307 exit 0 (summed time 5,006 s vs 6,253 s) |
| macOS app, whole corpus, `RUST_MIN_STACK=512 KB` | issue21482 aborts | 307 exit 0 |
| macOS app, rules nested 5,000 deep (`(`, `!`, `-`) | exit 134 at open (`kelvin-board-lookups`) | exit 0, board checked |

Gates on the Windows PC (`pc-sh drccrash`, `perf` profile, fixed code):

- `zones-compare` (Kelvin's fills against KiCad's stored fills): boards 159 equal, 0 different, 0 without oracle; zones 6,769 equal, 0 different, 0 open. issue21482 alone has 3,954 zone fills.
- `drc-compare` (whole corpus against the stored `kicad-cli pcb drc` output): differences listing empty (`differences-56684.txt`, 0 bytes), every per-type count equal; 10 min 14 s.

Tests: `cargo test -p kelvin-engine --lib -- zone_fill libeval::tests` 86 passed on macOS (both pins and the zone-filler suite); the three pin tests 3 passed on Windows. `xtask comments`: 0 forbidden.

## Round 2: the critic's review (`~/kelvin-build/critic/drccrash.md`)

The critic found the zone-fill fix correct, the depth limit of cause 2 a change of KiCad's DRC numbers, a crash left in the text-expression parser, and four minor points. The orchestrator split the work in two.

### A. Patch release branch `lane/drccrash-release`

Cut from `main` (`f4229c6c1`, the `v0.1.0-preview.1` code). Only the zone-fill fix and the zone minor points; no rule-parser change. Not tagged, not pushed.

- `96b6926ce`: the zone-fill fix of `f67f1371d`, its files only (`zone_fill/dag.rs`, `dag_tests.rs`, `mod.rs`).
- `f192d927b`: the minor points.
  - M1: the inner pool gets 16 MB stacks (`INNER_POOL_STACK`, `zone_fill/mod.rs`), so `RUST_MIN_STACK` no longer sets its room. Pin `an_inner_pool_thread_has_room_for_the_fills_of_every_zone_thread_nested_on_it`: 128 zone threads, 1,024 zones, each inner job holds a 384 KB frame across a `join`; nesting reaches 6 to 8 on one inner thread. With the default stacks the test process aborts (`has overflowed its stack`, SIGABRT, 2 of 2 runs); with the fix it passes (3 of 3).
  - M3: a zone thread that cannot start no longer panics (`dag.rs`): the threads that started drain the queue; when none started, the caller drains it. No test: thread creation cannot be made to fail without a hook.
  - M4: `a_panic_in_one_zone_reaches_the_caller_and_no_zone_that_reads_it_runs` (engine) and `a_panic_on_a_zone_fill_thread_of_the_check_ends_in_the_drc_not_run_toast` (app: a panic on a scoped thread of the `kelvin-drc` check ends in the toast "DRC not run" / "The check stopped before it finished."). The app test cannot inject a panic into the real filler without a hook; the two tests cover the two halves of the path.

Evidence on this branch (release builds copied into the published bundles; issue21482):

| Run | Release v0.1.0-preview.1 | `lane/drccrash-release` |
| --- | --- | --- |
| macOS app `--scene drc`, 4 threads | 134 | 0, 41 s |
| macOS app, 2 threads | 134 | 0, 32 s |
| macOS CLI `--refill-zones`, 2 threads | 134, overflow | 0, "Found 973 violations" |
| macOS CLI `--refill-zones`, 128 threads, `RUST_MIN_STACK=65536` (the critic's M1 case) | 134, overflow | 0, "Found 973 violations" |
| Windows app, 4 / 2 threads | 127, overflow | 0 (42 s), 0 (38 s) |
| Windows CLI `--refill-zones`, 2 threads | 127, overflow | 0, "Found 973 violations" |

- `zones-compare` on the PC: boards 159 equal, 0 different, 0 without oracle; zones 6,769 equal, 0 different, 0 open.
- Tests on the PC: app test 1 passed; `zone_fill::dag` 4 passed. On macOS the four dag tests pass. `xtask comments`: 0 forbidden.
- Windows at 128 threads and tiny stacks: 64 KB fails on Windows on both builds within 0 to 2 s, also without `--refill-zones`, where no zone fill runs. 1 thread at 64 KB and 128 threads at 256 KB pass. At 128 KB without refill: `main` built the same way 0 of 15 failed, this branch 2 of 15 (unnamed rayon worker of the global pool). That path runs no zone-fill code, so the difference is the build, not the fix; the global pool's margin under the default 2 MB stack is at least 8 times. Not investigated further.
- A mistake on the way: the first macOS release build ran from the main checkout (no `cd` into the worktree), so its "fixed" binary was the old code and aborted. The rebuild from the worktree is the one in the table; the main checkout was left unchanged (`git status` clean apart from the user's untracked folder).

### B. Exact Lemon parsers on `lane/drccrash`

KiCad parses all three expression languages with parsers that `thirdparty/lemon/lemon.c` generates: rule expressions (`common/libeval_compiler/grammar.lemon`), numeric fields (`common/libeval/grammar.lemon`) and text expressions (`common/text_eval/text_eval.lemon`). Each has a 100-entry stack; on overflow `yyStackOverflow` empties it without an error, the token is lost, and parsing goes on. Kelvin parsed all three by recursive descent.

- `crates/engine/src/lemon.rs`: port of `thirdparty/lemon/lempar.c` (`Parse`, shift, reduce, overflow, error recovery without an error symbol, accept).
- Tables: built `lemon.c` from KiCad 10.0.8 in scratch (`~/kelvin-build/tmp-drccrash/lemon`), ran it as `LemonParserGenerator.cmake` does (`-T lempar.c -q`), and copied the generated `yy_action`, `yy_lookahead`, `yy_shift_ofst`, `yy_reduce_ofst`, `yy_default` and rule tables with a script (`tables_rs.py`) into `libeval/grammar.rs`, `libeval/numeric_grammar.rs` and `text_eval/grammar.rs`, with each grammar's actions under the generated rule numbers.
- The compile loops follow `COMPILER::Compile`, `NUMERIC_EVALUATOR::Process` and `EXPRESSION_EVALUATOR::evaluateWithFullParser` (tokens fed one at a time, the final end token). The rule and numeric parsers live in their struct and keep their state between calls, as KiCad's `m_parser` does.
- The depth-limit deviation is gone from `docs/deviations.md`.
- New finding while proving it: a long left-associative chain (`1+1+…`, `c || c || …`) parses with a small stack but builds a tree as deep as the chain, and the tree walks recursed. KiCad 10.0.8 crashes on those inputs. Kelvin now walks the left spine in loops in KiCad's order. New deviation entry "Expression chains longer than KiCad's stack" for the orchestrator to decide (rule 37).

Proof against KiCad 10.0.8 on the PC (`b-cases.sh`, then `b-kelvin.sh`; `pic_programmer` copies; `kicad-cli` through `C:/kelvin-build/kcli`; Kelvin from a copy of the release bundle with the `part B` CLI, with KiCad's own lib-table setup; `user-files-check` 0). X1 is the critic's `A.Type != 'xyz'`, X0 is `1 > 2`:

| Cases | KiCad finished | Equal | KiCad crashed |
| --- | --- | --- | --- |
| Rule conditions, X1: ctrl, `-`×99 `!(X)`, `!`×100/101/5000, `(`×96/97/98/99/100/150/5000, `1 + (`×5000, `X ||`×3000 | 14 | 14 (per-type counts and totals) | 0 |
| Rule conditions, X0: the same 14 and `1 > 2 ||`×100,000 | 14 | 14 | 1 (Kelvin: 199 track_width + 41 library, no crash) |
| Rule values `(min "(…2mm…)")`, 0/96/97/98/150 levels | 5 | 5 | 0 |
| Board text `@{…} critic-deep`: `1+2`, `(`×10/95/96/97/98/99/100/500/2000/100,000, `-`×100/5000, `1^`×100, a mixed text | 15 DRC + 15 SVG | 15 + 15 (SVG byte-equal after CR and the title line) | 0 |
| Board text `@{1+…}` with 5,000 and 50,000 terms | 0 | n/a | 2 (DRC and SVG; Kelvin evaluates to 5001 and 50001) |

KiCad's column of the critic's table is matched row by row (the critic's KiCad numbers for ctrl, `-`×99, `!`×101, `(`×96, 97, 98, 99: 499/199, 499/199, 0/199, 499/199, 0/0, 0/0, 0/0). Text expressions: KiCad and Kelvin both evaluate 95 nested parentheses and leave 96 or more unchanged.

Tests (all pass on macOS, `libeval` and `text_eval`: 24 passed):

- `libeval::tests::conditions_past_the_parser_stack_truncate_or_fail_as_kicads_lemon_parser_does`: the X0 outcomes that KiCad gave above.
- `libeval::tests::a_condition_chain_that_overflows_kicads_stack_evaluates`.
- `libeval::tests::numeric_input_past_the_parser_stack_follows_the_lemon_parser`: no KiCad oracle exists for the numeric evaluator (`kicad-cli` does not reach it); the values follow from the same driver with KiCad's generated tables, and KiCad's own numeric test vectors (`numeric_evaluator_results`, `numeric_evaluator_invalid`) still pass.
- `text_eval::tests::text_expressions_past_the_parser_stack_stay_as_kicad_leaves_them`: the outcomes whose plots equal KiCad's.
- `text_eval::tests::a_text_expression_chain_that_overflows_kicads_stack_evaluates`.

No abort any more (macOS, part-B builds):

- `kelvin pcb drc` and `pcb export svg` on the critic's `texteval-500/2000/3000/100000`, on `@{1+…}` with 50,000 terms, `1^`×100 and the mixed text: exit 0. Before: 134 from 2,000 levels on, and 134 on the 50,000-term chain before the loop change.
- `kelvin-app --scene drc`: texteval-2000 and 3000, the 50,000-term chain and the mixed text: exit 0.
- The critic's rules2 cases with the CLI: 499/199, 499/199, 0/199, 499/199, 0/0, 0/0, 0/0, which is KiCad's column.

Open:

- The app on `texteval-100000` grew past the 6 GB watchdog in 110 s and was killed. The text stays unevaluated, as in KiCad, so the board holds 200,002 bracket glyphs. The CLI needs 186 s and 1.9 GB for the same board's DRC. Memory, not a stack overflow; not looked into.

Gates on the PC at `c0ad00c97`:

- `cargo check --workspace --all-targets`: passes.
- `cargo test -p kelvin-engine --lib`: 2,825 passed, 1 failed, 20 ignored. The failure is `core::pcb_courtyard_conflicts_tests::a_drag_of_three_footprints_gives_the_conflicts_and_snaps_of_a_fresh_board_on_each_frame` ("the drags cross other courtyards", line 202). It fails the same way on `main` (`f4229c6c1`, built and run on the PC the same day), so it is older than this lane. The first task of that test's owner.
- `xtask drc-rules`: fixtures equal 33, different 0, errors 0.
- `xtask drc-compare` (whole corpus against `kicad-cli pcb drc`): the differences file `differences-65924.txt` is empty, and every per-type count shown is equal.
- `xtask comments`: 0 forbidden.

## For the orchestrator (round 2)

- `lane/drccrash-release`: `96b6926ce`, `f192d927b`. Zone fill only, ready for the patch release; not tagged, not pushed.
- `lane/drccrash`: `c0ad00c97` (the Lemon port) on top of the round 1 commits. Its `f67f1371d` still carries the zone fix without the minor points of the release branch; merging `lane/drccrash-release` into `lane/drccrash` or into `v02` brings them in (no conflict expected: the files differ).
- New deviation for a decision: "Expression chains longer than KiCad's stack" (KiCad 10.0.8 crashes on those inputs).
- Older failing test on `main`: the courtyard drag test above.
- Open: the app's memory on a board text of 200,000 characters (above).

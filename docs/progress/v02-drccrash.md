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

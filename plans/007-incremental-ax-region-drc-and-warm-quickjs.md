# Plan 007: Incremental AX region DRC (cache zone R-tree, scope/defer global passes) and warm QuickJS worker pool

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/engine/src/ax/scene.rs crates/engine/src/ax/region.rs crates/engine/src/ax/check.rs crates/engine/src/core/checks.rs crates/engine/src/pcb/drc/copper_clearance.rs crates/plugins/src/sandbox.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P1
- **Effort**: L
- **Risk**: HIGH
- **Depends on**: Plan 005 (recommended first so `ax::Scene` no longer clones triple `Board`s, though both touch `ax/scene.rs` and should run in separate waves)
- **Category**: performance
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

Every agent edit + `check` cycle (`region` / `check` AX tools) currently takes **~4.2 s CPU** post-edit (~500 ms even when warm), versus the `< 50 ms` target for interactive agent loops:

1. In `crates/engine/src/ax/scene.rs:216-236`, `Scene::updated` executes a **whole-board** `scoped.run(prepared.clone(), true, &local_codes, ...)` on **every single edit** to re-run the 10 `GLOBAL_CODES` (`InvalidOutline`, `DanglingTrack`, `DanglingVia`, `TrackNotCenteredOnVia`, `TrackOnPostMachinedLayer`, `StarvedThermal`, `ConnectionWidth`, `SilkClearance`, plus two more in `ax/check.rs:165-176`) and `drc.find_isolated_islands()`.
2. In `crates/engine/src/ax/region.rs:245-246`, `Region::sub_board` copies **all** `board.zones` and `board.zone_triangulations` into the local sub-board, causing `copper_clearance.rs:634,906` (`test_zones_to_zones`) and the zone `DrcRtree` build to re-index and re-check every copper pour on the entire board even when only one track or component moved.
3. In `crates/plugins/src/sandbox.rs:36-107`, every `execute` / plugin / preview script spawns a fresh OS thread (`4 MiB + 4*stack` stack size), constructs a brand-new `rquickjs::Runtime` + `Context::full`, and re-parses and re-evaluates `PRELUDE` (`prelude.js`) from source before running 5 lines of agent JS.

## Current state

Current code excerpts:

```rust
// crates/engine/src/ax/scene.rs:216-236
    #[allow(clippy::too_many_arguments)]
    fn updated(base: &Scene, changes: &[Change], reach: &RuleReach, scoped: ScopedDrc, prepared: Board, board: &Board, names: &Names, items: &BoardItems) -> Scene {
        let frame = frame(&prepared);
        let local_codes: Vec<DrcCode> = DrcCode::ALL.into_iter().filter(|code| !GLOBAL_CODES.contains(code)).collect();
        let carried = base.take_connectivity().and_then(|data| carry_connectivity(data, &base.source, &prepared));
        let changed: Arc<HashSet<Kiid>> = Arc::new(changes.iter().flat_map(|change| change.items.iter().copied()).collect());
        let silk = base.silk.clone().map(|hits| SilkCarry { hits, changed: changed.clone() });
        let ((global, needed, whole), propagated, connectivity, silk) = scoped.run(prepared.clone(), true, &local_codes, carried, silk, None, |context, checker, violations| {
            let whole = max_clearances(checker, context.board);
            (collect(context, checker, violations, board, names, items), reach_needed(checker, context.board, whole.clearance), whole)
        });
        let margin = needed.max(board_reach(&propagated));
        let named = reach.named(&propagated);
        let renetted: Vec<(Kiid, Box2I)> = renetted(&base.source, &base.board).into_iter().chain(renetted(&prepared, &propagated)).collect();
        let dirty: Vec<Box2I> = changes.iter().flat_map(|change| &change.boxes).chain(renetted.iter().map(|(_, bbox)| bbox)).map(|bbox| bbox.inflated_by(margin.saturating_add(EXACT_REACH))).collect();
        let affected = |found: &Found| dirty.iter().any(|bbox| bbox.contains(found.position)) || found.uuids.iter().any(|uuid| changed.contains(uuid) || renetted.iter().any(|(id, _)| id == uuid));
        let ignored: Vec<DrcCode> = REGION_SKIPS.iter().chain(&GLOBAL_CODES).copied().collect();
        let sub = Region::of_boxes(dirty.clone()).sub_board(&propagated, &frame, &named, names, margin.saturating_add(EXACT_REACH));
        let (fresh, _, _, _) = scoped.run(sub, false, &ignored, None, None, Some(whole), |context, checker, violations| collect(context, checker, violations, board, names, items));
        let local = base.local.iter().filter(|found| !affected(found)).cloned().chain(fresh.into_iter().filter(|found| affected(found))).collect();
        Scene { global, local, named, scoped, source: prepared, board: propagated, frame, margin, dirty: Some(dirty.len()), connectivity: Mutex::new(Some(connectivity)), silk }
    }
```

```rust
// crates/engine/src/ax/region.rs:245-247
        sub.zones = board.zones.clone();
        sub.zone_triangulations = board.zone_triangulations.clone();
        sub
```

```rust
// crates/plugins/src/sandbox.rs:36-49, 98-109
pub(crate) fn spawn(request: JsRequest, clock: Arc<Clock>, logs: LogSink) -> Result<JsGuest, Failure> {
    let (send, messages) = channel();
    let (replies, answers) = channel();
    let guest_clock = clock.clone();
    let stack = clock.limits.stack * 4 + (4 << 20);
    std::thread::Builder::new()
        .name("kelvin-script".into())
        .stack_size(stack)
        .spawn(move || {
            let done = evaluate(&request, &guest_clock, &logs, send.clone(), answers);
            let _ = send.send(Message::Done(done));
        })
        .map_err(|error| Failure::new("cannot start the script", "", error.to_string(), ""))?;
    Ok(JsGuest { messages, replies: Some(replies), clock })
}

fn evaluate(request: &JsRequest, clock: &Arc<Clock>, logs: &LogSink, send: Sender<Message>, answers: Receiver<String>) -> Result<String, Failure> {
    let broken = |error: rquickjs::Error| Failure::new("cannot start the script", &request.file, error.to_string(), "");
    let runtime = Runtime::new_with_alloc(Counted(request.heap.clone())).map_err(broken)?;
    runtime.set_max_stack_size(clock.limits.stack);
    let interrupt = clock.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || interrupt.must_stop())));
    let context = Context::full(&runtime).map_err(broken)?;
    context.with(|ctx| {
        install(&ctx, request, logs.clone(), send, answers).catch(&ctx).map_err(|error| describe(&ctx, error, request, clock))?;
```

Repo conventions to follow:
- **Oracle parity**: `ax::Scene` already has `audit_against_full` (`ax/scene.rs:258`) and incremental DRC tests! **Zero** violation drift is allowed between incremental `Scene::updated` and `Scene::full` (`KELVIN_AX_AUDIT` / unit tests must match exact violation counts, codes, positions, UUIDs, and details).
- **Porting rule**: Do NOT change KiCad's DRC semantics in `crates/engine/src/pcb/drc/`! Any caching or scoping hook added to `copper_clearance.rs` / `RunCaches` must be opt-in (defaulting to full KiCad behavior for `xtask oracle drc`) so `cargo xtask oracle drc` remains 100% byte-identical.
- **Security isolation for QuickJS**: Warm pooling MUST NOT leak globals, prototypes, frozen objects, host closures, pending promises, or `Heap` accounting across script runs.
- **No comments** in Rust code (`xtask comments`).

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check engine + plugins | `~/kelvin-build/lane-cargo <lane> check -p kelvin-engine -p kelvin-plugins` | exit 0, 0 errors |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0, 0 violations |
| AX scene incremental tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine ax::scene` | all pass, 0 diff vs full |
| DRC oracle (sample / full on PC) | `~/kelvin-build/pc-sh <lane> 'cargo xtask oracle drc'` | 100% match vs KiCad |
| Plugins tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins` | all pass |

## Scope

**In scope** (the only files you should modify):
- `crates/engine/src/ax/scene.rs`
- `crates/engine/src/ax/region.rs`
- `crates/engine/src/ax/check.rs`
- `crates/engine/src/core/checks.rs`
- `crates/engine/src/pcb/drc/copper_clearance.rs` (opt-in cached zone-to-zone / R-tree hook via `RunCaches` only)
- `crates/engine/src/pcb/drc/cache.rs` (extend `RunCaches` with cached zone R-tree / zone-to-zone hits)
- `crates/plugins/src/sandbox.rs`
- `crates/plugins/src/heap.rs` (only if `Counted` needs atomic swap of current `Arc<Heap>` per pooled run)

**Out of scope** (do NOT touch):
- `crates/engine/src/pcb/board.rs` `Shared<ZoneTriangulations>` (Plan 005)
- `crates/plugins/src/host.rs` / `crates/plugins/src/run.rs` park gate (Plan 001)
- `crates/plugins/src/policy.rs` (Plan 010)
- `crates/engine/src/pcb/drc/` violation wording, tolerances, or rule evaluation order

## Git workflow

- Branch: `lane/p007-inc-drc-qjs` from `v02`
- Commit after each verified step; no comments in Rust code; do not push/merge into `v02`

## Steps

### Step 1: Profile `Scene::updated` with `KELVIN_DRC_TRACE=1` on a realistic multi-layer board

1. Run an existing `ax::scene` test or write a timing test harness (in `#[cfg(test)]`) on a large corpus board (e.g. `video` or `kit-dev-coldfire-xilinx_5213` or StickHub) with `KELVIN_DRC_TRACE=1` to record baseline milliseconds for:
   - `Scene::full`
   - `Scene::updated` after moving 1 track/footprint: (a) whole-board `GLOBAL_CODES` pass, (b) `Region::sub_board`, (c) local sub-board `scoped.run`, specifically `test_zones_to_zones` and zone R-tree construction.
2. Record these exact baseline numbers in your lane progress file before changing code.

### Step 2: Cache zone R-tree and unchanged zone-to-zone pairs across `RunCaches`

1. Read `crates/engine/src/pcb/drc/cache.rs` and `crates/engine/src/pcb/drc/copper_clearance.rs:600-912`.
2. In `Region::sub_board` (`ax/region.rs:234-248`):
   - Filter `sub.zones` to zones whose `zone_bbox` intersects `reach` (or are rule areas / keepouts intersecting `reach`). Keep index mapping or UUIDs intact so `zone_triangulations` lookup still matches (if `zone_triangulations` is keyed by `Zone` UUID/index, slice or keep `Shared` reference while only copying intersecting zones).
   - Verify whether any DRC provider requires non-intersecting zones on `sub`: check `copper_clearance.rs`, `zone_outline`, `starved_thermal`, and `unconnected` (note `UnconnectedItems` and `StarvedThermal` are already in `REGION_SKIPS` / `GLOBAL_CODES`).
3. For zones that DO intersect `reach` (large GND/PWR pours span the whole board):
   - In `RunCaches` (`crates/engine/src/pcb/drc/cache.rs`), cache the zone spatial index / `zone_triangulations` R-tree keyed by `(zone_uuid, filled_polygons_hash_or_arc_ptr)` so `sub_board` runs do not rebuild the pour R-tree from scratch on every edit.
   - Cache `test_zones_to_zones` violation records per unordered pair of `(zone_a_id, zone_a_fill_sig, zone_b_id, zone_b_fill_sig)` in `RunCaches`. When neither zone's fill changed since the cached run (i.e. a track or footprint moved without refilling zones), emit the cached zone-to-zone violations directly in O(1) instead of running polygon-to-polygon clearance tests!
   - When `RunCaches` is default/empty (normal `xtask oracle drc` single-shot run), compute normally and populate cache — zero behavioral difference for the KiCad oracle.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine ax::scene` passes with 0 diffs against `Scene::full`.

### Step 3: Scope and carry `GLOBAL_CODES` passes in `Scene::updated`

1. Read `crates/engine/src/ax/check.rs:165-185` to list all 10 `GLOBAL_CODES` and inspect which DRC provider produces each one in `crates/engine/src/pcb/drc/`.
2. Classify each of the 10 `GLOBAL_CODES` by what edits can actually change its output:
   - `InvalidOutline`: depends ONLY on `EDGE_CUTS` drawings and `board_outline` changes. If `changes` contains no `EDGE_CUTS` item, carry `base.global` violations for `InvalidOutline` directly and skip the outline provider!
   - `TrackOnPostMachinedLayer`: per-track check; only changed/added tracks in `dirty` can create/remove it. Carry unchanged ones from `base.global` and run only on `sub`.
   - `DanglingTrack`, `DanglingVia`, `TrackNotCenteredOnVia`: only nets touched by `changes` or `renetted` can change connectivity/dangling endpoints. Check whether running them on `sub` (including all tracks/vias connected to dirty nets, or carrying unaffected nets from `base.global`) matches `Scene::full` 100%.
   - `StarvedThermal`, `ConnectionWidth`: only pads/vias whose nets or intersecting zones changed (or within `dirty`) can change. If no zone changed and only 1 track moved, only pads/vias on the touched nets can change.
   - `SilkClearance`: `Scene::updated` already carries `SilkCarry` (`ax/scene.rs:221`)! Measure whether `SilkClearance` still dominates `GLOBAL_CODES` or if `drc.find_isolated_islands()` (`core/checks.rs:387`) is the real bottleneck.
3. Also check `core/checks.rs:386-388` (`if whole { drc.find_isolated_islands(); }`):
   - `IsolatedCopper` is in `REGION_SKIPS` (`ax/check.rs:146`)! Check whether any of the 10 `GLOBAL_CODES` actually reads isolated islands. If NOT, do NOT run `drc.find_isolated_islands()` during `Scene::updated` (only run it when `IsolatedCopper` is not ignored).
   - Check `max_clearances(checker, context.board)` (`ax/scene.rs:223`): cache or reuse `base`'s `MaxClearances` when no design rules / netclasses / pad clearance overrides changed.
4. For any `GLOBAL_CODES` that can safely be skipped when their inputs are untouched by `changes`, add them to `local_codes` (ignored during the whole-board pass) and carry their previous findings from `base.global`. If ALL `GLOBAL_CODES` are carried/scoped on a simple track/footprint move, skip the whole-board `scoped.run(...)` entirely and propagate connectivity incrementally via `carry_connectivity`!
   - **Verify**: Run `ax::scene` tests (including an explicit `audit_against_full` test over 10+ edit types: move track, add track, move footprint, edit edge cuts, refill zone, delete via, change net, rotate footprint, silk overlap, dangling stub). Every single edit type MUST match `Scene::full` with 0 discrepancies.

### Step 4: Pool a warm QuickJS worker thread with precompiled `PRELUDE` bytecode in `crates/plugins/src/sandbox.rs`

1. Read `crates/plugins/src/sandbox.rs` completely (lines 1–260) and `crates/plugins/src/heap.rs`.
2. Verify what `rquickjs` version is in `Cargo.lock` and whether `rquickjs::Function` / `rquickjs::Module` / `ctx.compile(...)` or `qjs::JS_WriteObject` / `JS_ReadObject` bytecode serialization is exposed, OR whether keeping a warm thread with a `Runtime` and creating a fresh `Context::full(&runtime)` per run (evaluating precompiled `PRELUDE` bytecode or `PRELUDE` once) is cleanest.
3. Design the warm pool cleanly with **strict per-run isolation**:
   - Maintain a small bounded pool (e.g., 1–2 idle worker threads in a `Mutex<Vec<IdleWorker>>`, each spawned lazily with the standard stack size, auto-shutting down on idle timeout e.g. 60 s or when `pool.len() >= 2`).
   - Each worker holds a `Runtime` whose allocator (`Counted`) holds an `Arc<Mutex<Option<Arc<Heap>>>>` or `AtomicPtr` / slot swapped to the current request's `Arc<Heap>` BEFORE creating a fresh `Context::full(&runtime)` and cleared to `None` AFTER dropping the `Context` and calling `runtime.run_gc()`.
   - **CRITICAL isolation invariant**:
     - Create a **brand-new `Context::full(&runtime)`** for every script run (so zero globals, `Object.prototype` mutations, `globalThis` keys, microtasks, or host closures ever survive from run N to run N+1).
     - Reset `runtime.set_max_stack_size(clock.limits.stack)` and `runtime.set_interrupt_handler(...)` for each run, and clear the interrupt handler on exit.
     - If a script times out, hits OOM (`heap` limit), or is abandoned (`clock.must_stop()`), **do NOT return that worker to the pool** — drop the thread and `Runtime` cleanly so no corrupted allocator or stuck interrupt state is ever reused.
     - If `rquickjs` exposes bytecode compilation for `PRELUDE`, compile `PRELUDE` once per worker (or globally if portable across `Runtime`s — verify in a unit test!) and load bytecode into each fresh `Context`; otherwise measure `Context::full` + `PRELUDE` eval on a warm thread (eliminating thread creation + 4 MiB stack mmap + `Runtime` init already removes the majority of cold start).
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-plugins` passes all tests.

## Test plan

- `crates/engine/src/ax/scene.rs` tests:
  - Equivalence test: across at least 10 edit mutations on a board with filled copper pours, tracks, vias, silkscreen, and edge cuts, assert `Scene::updated` produces the exact same multiset of `(code, position, uuids, detail)` as `Scene::full`.
  - Timing assertion/report: print elapsed ms of `Scene::updated` after a 1-track move on a corpus board with pours; target `< 50 ms` warm (record before/after numbers).
- `crates/plugins/src/sandbox.rs` tests:
  - **Isolation test**: Run script A that mutates `Object.prototype.leaked = 1`, `globalThis.secret = "x"`, and `Array.prototype.push = null`; run script B immediately after on the same warm pool; assert `Object.prototype.leaked === undefined`, `globalThis.secret === undefined`, and `[1].push(2) === 2`.
  - **Timeout/OOM eviction test**: Run a script that triggers CPU timeout or heap limit; verify the worker is discarded and the next script runs cleanly with full fresh limits.
  - **Latency test**: Run 20 small scripts back-to-back and record median/p95 wall time vs cold spawn.
- `~/kelvin-build/lane-cargo <lane> xtask comments` -> 0 violations.
- `~/kelvin-build/pc-sh <lane> 'cargo xtask oracle drc'` -> 0 regressions.

## Done criteria

- Incremental `Scene::updated` on a local edit matches `Scene::full` with 0 violation diffs across all edit categories and cuts post-edit DRC latency by >= 5x (targeting `< 50 ms` warm).
- `xtask oracle drc` has 0 regressions.
- QuickJS warm worker pool passes all isolation, timeout/OOM eviction, and concurrency tests, cutting small-script latency significantly.
- `xtask comments` exits 0.

## STOP conditions

- If any cached or skipped `GLOBAL_CODES` pass produces even a single missed or extra violation vs `Scene::full` in `audit_against_full`, STOP and narrow the skip condition — never trade DRC accuracy for speed.
- If `Counted` allocator in `rquickjs` retains allocations from a previous `Context` after `drop(context); runtime.run_gc();` causing false OOMs on subsequent runs, measure residual bytes; if residual bytes grow unboundedly across 100 runs, evict workers after N runs or STOP and report.
- If `rquickjs` `Runtime` is `!Send` or requires thread affinity, keep each `Runtime` strictly pinned to its own worker thread (never move `Runtime` across threads).

## Maintenance notes

- Whenever a new `DrcCode` is added to `GLOBAL_CODES` in `ax/check.rs`, it must default to **un-skipped** (safe conservative default) until its exact invalidation predicate is proven against `Scene::full`.

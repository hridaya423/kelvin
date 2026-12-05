# Plan 006: Offload UI-thread blocking work (plugin preview, attach ghost, 4 ms plugin step) and cache drag snap/neighborhood lookups

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/app/src/shell/plugins/preview.rs crates/app/src/shell/plugins/run.rs crates/app/src/shell/attach.rs crates/app/src/shell/tools/edit.rs crates/app/src/shell/tools/cursor_view.rs crates/app/src/shell/tools/pick.rs crates/app/src/shell/tools/route_hud.rs crates/app/src/shell/tools/smart_guides.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P1
- **Effort**: M
- **Risk**: MED
- **Depends on**: Plan 001 (if editing `attach.rs` concurrently, run in wave after Plan 001 or rebase cleanly on its `attach.rs` changes)
- **Category**: performance
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

To hold 120 Hz (8.33 ms/frame) during interactive dragging, plugin parameter tweaking, and agent sessions, the Rune UI thread cannot execute synchronous scripts, schematic rebuilds, or linear board scans:

1. `crates/app/src/shell/plugins/preview.rs:22-65` calls `preview_question()` on every frame (serializing `self.plugin_values(panel)` to `serde_json::Value` and formatting a `String`) and then runs `self.native.runner.preview(engine, &plugin, &values, &selection)` synchronously on the UI thread (spawning a QuickJS runtime or Python process and blocking for tens to hundreds of milliseconds).
2. `crates/app/src/shell/plugins/run.rs:15,81-93` allocates `const STEP: Duration = Duration::from_millis(4);` on the UI thread per frame — half of an 8.33 ms 120 Hz frame budget before layout, scene rebuild, or GPU submission even run.
3. `crates/app/src/shell/attach.rs:368-460,659-756` runs synchronous `engine.query`, `engine.preview_batch`, `engine.save`, `facade::undo`, and schematic `ghost()` (`preview_batch_with` / `inspect_parked` + `sheets.scene_of(...)`) directly on the UI thread, freezing interaction while an attached agent works on a large schematic or board.
4. `crates/app/src/shell/tools/edit.rs:555` calls `grid::best_snap_on(...)` on every pointer move, and `crates/app/src/shell/tools/cursor_view.rs:48` calls `pointer_snapped(s)` (`pick.rs:96-103`) again during view build for the exact same pointer coordinate and revision.
5. `crates/app/src/shell/tools/route_hud.rs:60-79` scans every footprint and pad (`board.footprints.iter()` -> `footprint.pads`) on every grid-cell crossing, and `crates/app/src/shell/tools/smart_guides.rs:273-290` scans every footprint in `smart.parts` linearly on every pointer move during drag.

## Current state

Current code excerpts:

```rust
// crates/app/src/shell/plugins/preview.rs:22-65
    pub(super) fn step_preview(&mut self) -> bool {
        let Some(asked) = self.preview_question() else { return false };
        let now = self.ui.now;
        let Some(panel) = self.native.panel.as_mut() else { return false };
        if panel.looking.asked != asked {
            panel.looking.asked = asked;
            panel.looking.since = now;
            panel.looking.pending = true;
        }
        if !panel.looking.pending {
            return false;
        }
        if now - panel.looking.since >= SETTLE {
            self.preview_now();
        }
        if let Some(wake) = &self.waker {
            wake();
        }
        true
    }

    fn preview_question(&self) -> Option<String> {
        if self.native.running() || self.agents.pending.is_some() || tools::any_active(self) {
            return None;
        }
        let panel = self.native.panel.as_ref()?;
        self.native.plugin(&panel.id)?.preview.as_ref()?;
        let revision = self.engine.as_ref()?.revision();
        let values = serde_json::Value::Object(self.plugin_values(panel));
        Some(format!("{} {revision} {values} {:?}", panel.id, self.selected_references()))
    }

    pub(super) fn preview_now(&mut self) {
        let Some(panel) = &self.native.panel else { return };
        let Some(plugin) = self.native.plugin(&panel.id).cloned() else { return };
        let values = self.plugin_values(panel);
        let selection = self.selected_references();
        let Some(engine) = self.engine.as_mut() else { return };
        let found = self.native.runner.preview(engine, &plugin, &values, &selection);
        if let Some(panel) = self.native.panel.as_mut() {
            panel.looking.pending = false;
            panel.looking.shown = Some(found);
        }
    }
```

```rust
// crates/app/src/shell/plugins/run.rs:15-16, 81-93
const STEP: Duration = Duration::from_millis(4);
const AWAY: Duration = Duration::from_millis(5);

    pub(super) fn step_plugin(&mut self) -> bool {
        let Some(engine) = self.engine.as_mut() else { return false };
        let Some(session) = self.native.run.as_mut().and_then(|run| run.session.as_mut()) else { return false };
        match session.step(engine, STEP, false) {
            Progress::Waiting => {}
            Progress::Done => self.finish_plugin_run(),
            Progress::Heavy => self.step_plugin_away(),
        }
        if let Some(wake) = &self.waker {
            wake();
        }
        true
    }
```

```rust
// crates/app/src/shell/tools/cursor_view.rs:46-50
    let viewport = s.canvases[frame(s).0].viewport();
    s.ui.pointer?;
    let p = screen(s, pointer_snapped(s)?);
    Some(paint(mode, viewport, p, s.theme.c.ink, tool_runs))
```

```rust
// crates/app/src/shell/tools/route_hud.rs:60-79
    fn refresh(&mut self, board: &Board, around: Neighbourhood) {
        if self.around == Some(around) {
            return;
        }
        ...
        for (f, footprint) in board.footprints.iter().enumerate() {
            for pad in &footprint.pads {
                let b = pad_bbox(pad, board.design.max_error);
                ...
            }
        }
        self.around = Some(around);
    }
```

```rust
// crates/app/src/shell/tools/smart_guides.rs:273-290
fn near(smart: &Smart, placed: Extent, window: Extent, ppn: f64) -> (Vec<Target>, Vec<Solid>) {
    let mut targets = Vec::new();
    let mut obstacles = Vec::new();
    for &Part { target, back } in &smart.parts {
        let extent = target.extent;
        if distance(&placed, &extent) * ppn > NEARBY_POINTS {
            continue;
        }
        ...
    }
    targets.extend(smart.outline.iter().filter(|t| on_screen(&t.extent, &window)).copied());
    (targets, obstacles)
}
```

Repo conventions to follow:
- **No comments** in Rust code (`AGENTS.md` + `xtask comments` merge gate fails on every comment outside `// Port of ` / `// Forced by `).
- Reuse existing `engine_away` (`send_away` / `Returned`) pattern already present in `crates/app/src/shell/engine_away.rs` and `crates/app/src/shell/attach.rs` (`start_ghost` / `ghost_job`).
- Keep `crates/app/src/shell/tools/` files clean and under 1,000 lines; no new crates unless already in `Cargo.lock`.

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check app + plugins | `~/kelvin-build/lane-cargo <lane> check -p kelvin-app -p kelvin-plugins` | exit 0, 0 errors |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0, 0 violations |
| App tool & plugin tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app` | all pass |

## Scope

**In scope** (the only files you should modify):
- `crates/app/src/shell/plugins/preview.rs`
- `crates/app/src/shell/plugins/params.rs` (only to bump a `values_version: u64` counter when a panel param changes)
- `crates/app/src/shell/plugins/run.rs`
- `crates/app/src/shell/engine_away.rs` (add `Returned::PluginPreview` or `Returned::SheetGhost` variants if using `send_away`)
- `crates/app/src/shell/attach.rs` (offload schematic `ghost()` and heavy read-only queries)
- `crates/app/src/shell/tools/edit.rs`
- `crates/app/src/shell/tools/cursor_view.rs`
- `crates/app/src/shell/tools/pick.rs`
- `crates/app/src/shell/tools/mod.rs` (add small snap cache field on `Tools` state)
- `crates/app/src/shell/tools/route_hud.rs`
- `crates/app/src/shell/tools/smart_guides.rs`

**Out of scope** (do NOT touch):
- `crates/app/src/shell/attach.rs:173-217` TCP auth/handshake (Plan 001)
- `crates/app/src/shell/attach.rs:463-465` doc loading (Plan 009)
- `crates/app/src/shell/tools/route_hud.rs:33-34` `FLOATING` list (Plan 011)
- `crates/app/src/shell/tools/smart_guides.rs:324` gap label centering (Plan 012)
- `crates/plugins/src/sandbox.rs` QuickJS runtime pooling (Plan 007)

## Git workflow

- Branch: `lane/p006-ui-offload-snap` from `v02`
- Commit per logical step, no comments in Rust code, no push/merge into `v02`

## Steps

### Step 1: Dirty-flag `preview_question` and offload `preview_now` off the UI thread

1. Read `crates/app/src/shell/plugins/params.rs` and `crates/app/src/shell/plugins/mod.rs` to find where panel parameter values are mutated and where `Looking` lives.
2. Add a monotonic `values_version: u64` field to the plugin panel struct, bumped whenever a param widget edits a value (and initialized to 0 when the panel opens).
3. Replace the per-frame `serde_json::Value::Object(self.plugin_values(panel))` + `format!(...)` key in `preview.rs:43-52` with a cheap structural key `(plugin_id_hash_or_str, revision: u64, values_version: u64, selection_version_or_len_hash: u64)`. Only serialize `plugin_values(panel)` once `SETTLE` elapses and a preview job is actually dispatched.
4. Read `crates/app/src/shell/engine_away.rs` and `crates/app/src/shell/plugins/run.rs:95-108` to see how `send_away` safely loans the `Engine` to the worker thread and returns it on completion (or check if `Runner::preview` can run on a cloned `Design` snapshot or via `send_away`).
   - Prefer `send_away` if `self.may_go_away()` is true (no active tool, no running plugin); store the in-flight key on `Looking` (`in_flight: Option<PreviewKey>`) so repeated frames do not spawn duplicate jobs and stale responses (whose key no longer matches `panel.looking.asked`) are discarded cleanly.
   - Wake the UI via `self.waker` when the preview result arrives; do NOT wake every frame while idle (`!panel.looking.pending`).
   - **Verify**: `~/kelvin-build/lane-cargo <lane> check -p kelvin-app` exits 0.

### Step 2: Reduce `STEP` UI-thread slice in `plugins/run.rs` from 4 ms to 1.5 ms

1. In `crates/app/src/shell/plugins/run.rs:15`, lower `const STEP: Duration = Duration::from_millis(4);` to `Duration::from_micros(1500)` (1.5 ms), keeping `AWAY` at 5–8 ms on the worker thread.
2. Read `crates/plugins/src/session.rs` around `step(...)` to verify that a 1.5 ms slice still makes progress and promotes heavy host calls to `Progress::Heavy` without livelock.
3. Also check lines 89-91 of `plugins/run.rs`: only call `wake()` when `Progress::Waiting` or `Progress::Done` (when `Progress::Heavy` has handed off to `send_away`, the worker's completion already wakes the window; waking every frame while away causes idle spin).
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app plugin` passes.

### Step 3: Offload schematic `ghost()` and blocking read-only attach calls

1. Read `crates/app/src/shell/attach.rs:580-698` to see how PCB board ghosts already use a background `ghost_job` (`start_ghost` / `take_ghost`).
2. Mirror that pattern for schematic `ghost()` (`attach.rs:659-706`):
   - When `self.ui.view == View::Schematic` and a pending proposal touches `.kicad_sch`, build the `sheets.scene_of(...)` preview on a background thread (or via `engine_away` when `Change::Parked` needs `engine.inspect_parked`), storing a `sheet_ghost_job` keyed by `(revision, proposal_id)`.
   - Compute `sheet_box_now()` inside the same background job rather than synchronously on the UI thread in `attach.rs:664`.
   - Apply `built.scene` to `self.canvases[SHEET].scene` when the job finishes and call `wake()`.
3. In `attach.rs:368-378` (legacy `QUERIES` and `preview_batch`), check whether any query/preview_batch exceeds 5 ms; route read-only `QUERIES` through `agent_start`-style worker thread or clone the lightweight `Arc<Board>` / `Design` snapshot if `engine.query` does not mutate state. Keep mutating calls (`undo`, `redo`, `save`) ordered safely so no concurrent mutation races the UI thread.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app attach` passes.

### Step 4: Cache `grid::snap` / `pointer_snapped` across pointer-move and view-build

1. Read `crates/app/src/shell/tools/mod.rs`, `crates/app/src/shell/tools/pick.rs:96-103`, `crates/app/src/shell/tools/cursor_view.rs:40-50`, and `crates/app/src/shell/tools/edit.rs:537-570`.
2. Add a 1-entry snap cache on `Tools`:
   ```rust
   pub(super) struct SnapCache {
       pub view: View,
       pub revision: u64,
       pub zoom_bits: u64,
       pub pan_bits: [u64; 2],
       pub pointer_bits: [u32; 2],
       pub mods: Mods,
       pub snapped: V2,
   }
   ```
3. When `edit::moved` (or another active tool) already computes `cursor: V2` at the current pointer, store the snapped position in `m.cursor` and have `cursor_view::view` read the active tool's snapped cursor directly when `tool_runs(s)` is true instead of recomputing `pointer_snapped(s)` via `grid::snap`.
4. When no tool is active (idle crosshair with `always_show_cursor`), check `s.tools.snap_cache` (keyed by view, engine revision, viewport/camera transform bits, pointer bits, and mods) before running `snapped(s, at, mods)`. Use a `Cell<Option<SnapCache>>` if `view(s: &State)` only holds `&State`.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app cursor` and `grid` tests pass.

### Step 5: Replace O(N) linear footprint/pad scans in `route_hud.rs` and `smart_guides.rs`

1. In `crates/app/src/shell/tools/route_hud.rs:53-80`:
   - Add a per-(board ptr/revision, max_error) spatial grid index (uniform hash grid with cell size = `around.size` or footprint bounding box pre-filter) inside `NearPads`.
   - Even simpler and zero-overhead on first hit: store precomputed footprint outer bboxes `(usize, Box2I)` indexed into a uniform grid `HashMap<(i64, i64), Vec<usize>>` built once per `(board_ptr, revision, flipped, size)` in O(F), then on each cell crossing (`refresh`) query only the 3×3 neighboring grid cells instead of scanning all `board.footprints` and all `footprint.pads`.
2. In `crates/app/src/shell/tools/smart_guides.rs`:
   - Read lines 1–275 to see how `Smart` is built at drag start (`start(...)`).
   - At drag start (`Smart::new` / builder), sort `smart.parts` by `target.extent.lo.x` (or store a 2D uniform bucket grid over `target.extent`, e.g. 5 mm buckets, or a sorted X-interval sweep with prefix `max_hi_x`).
   - In `near(smart, placed, window, ppn)` (lines 273–290), compute the query box `placed.inflated(ceil(NEARBY_POINTS / ppn))` and visit only buckets overlapping that query box (or binary-search the sorted X range), skipping distant footprints in O(k) instead of O(N).
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app smart_guides` and `route_hud` pass, and `xtask comments` exits 0.

## Test plan

- Unit test in `crates/app/src/shell/tools/route_hud.rs`: generate a synthetic board with 500 footprints × 20 pads (10,000 pads); assert indexed `NearPads::refresh` returns the exact same set of `(footprint_idx, (from, to), net)` tuples as a brute-force reference scan for both normal and flipped views across 9 grid cells.
- Unit test in `crates/app/src/shell/tools/smart_guides.rs`: build a `Smart` with 1,000 parts; assert indexed `near(...)` returns the exact same `targets` and `obstacles` (order-normalized) as the linear scan across 5 viewport/drag positions.
- Unit test in `crates/app/src/shell/tools/cursor_view.rs` / `pick.rs`: verify cache hit on repeated `pointer_snapped` calls with identical state and cache invalidation when pointer, zoom, or revision changes.
- Unit test in `crates/app/src/shell/plugins/preview.rs`: verify `step_preview` does not re-serialize params when `values_version`, `revision`, and selection are unchanged, and discards stale async preview replies when `asked` moved on.
- Run `~/kelvin-build/lane-cargo <lane> xtask comments` -> 0 violations.

## Done criteria

- `preview.rs` no longer runs `runner.preview` synchronously on the UI thread and no longer allocates/serializes JSON on unchanged frames.
- `plugins/run.rs` `STEP` <= 1.5 ms and does not spin-wake while offloaded to `engine_away`.
- Schematic `ghost()` in `attach.rs` builds its scene off the UI thread.
- `cursor_view::view` reuses active-tool snap cursor and caches idle `pointer_snapped`.
- `route_hud::NearPads` and `smart_guides::near` use spatial indexing/bucketing verified equivalent to brute-force scan.
- All tests and `xtask comments` pass.

## STOP conditions

- If `Runner::preview` requires `!Send` state (e.g. a thread-local QuickJS runtime handle) that cannot run on `engine_away`'s worker thread, STOP and report the exact `!Send` field rather than adding `unsafe impl Send`.
- If `sheets.scene_of` relies on UI-thread-only font or GPU state that is not `Send`, STOP and report which field blocks background construction.
- If `edit.rs` / `cursor_view.rs` snap behavior diverges on grid-override modifiers (`Alt`/`Cmd`/`Shift`), fix the cache key to include `mods`; if modifier state is unavailable in `view()`, STOP and report.

## Maintenance notes

- Keep `SnapCache` strictly derived from immutable inputs (`view`, `revision`, camera, `pointer`, `mods`) so it can never return a stale snap after undo/redo or camera zoom.
- When Plan 007 lands warm QuickJS pooling, `preview_now` offloaded here will also drop from ~30 ms to ~2 ms end-to-end.

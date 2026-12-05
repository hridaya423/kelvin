# Plan 005: Cut resting RAM toward <600 MB by dropping CPU primitive shadow copies, sharing zone_triangulations, and removing triple Board storage in ax::Scene

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/render/src/scene.rs crates/render/src/scene/pool.rs crates/render/src/renderer/upload.rs crates/engine/src/pcb/board.rs crates/engine/src/ax/scene.rs crates/engine/src/ax/region.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P1
- **Effort**: L
- **Risk**: MED
- **Depends on**: none (pairs with Plan 004 for the full <600 MB resting RAM target; coordinate with Plan 007 on `crates/engine/src/ax/scene.rs`)
- **Category**: perf
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

`jetson-agx-thor-baseboard` rests at **2,411 MB** `phys_footprint` on Mac M4 Pro (1,857 MB Windows working set) against a **<600 MB** target (KiCad no-view is 539–595 MB). Plan 004 cuts ~460 MB of VRAM; the remaining excess is CPU heap:
1. **196 MB duplicate CPU primitive copies**: `kelvin-render::Scene` keeps `Arc<Vec<GpuPrim>>` (109.5 MB) and `Arc<Vec<GpuTri>>` (17.3 MB) plus hit/slot metadata resident on CPU alongside the 159 MB GPU copy, and `Arc::make_mut` clones whole layer vectors on edit.
2. **Unshared `zone_triangulations` (16 MB)**: `Board::clone()` deep-clones `zone_triangulations`, `layers`, `nets`, `groups`, `markers`, and `legacy` on every snapshot, DRC run, or export.
3. **Triple `Board` storage in `ax::Scene`**: `crates/engine/src/ax/scene.rs:29-41` keeps `source: Board`, `board: Board`, AND `frame: Board` simultaneously, triggering COW clones whenever `propagate_nets` mutates `board`.

## Current state

- `crates/render/src/scene.rs:175-200` — `Scene` holds `layers: Vec<Layer>` (each layer holds `Pool<GpuPrim>` and `Pool<GpuTri>`), `emphasis`, `looks`, `look_of`, `index: OnceLock<HitIndex>`.
- `crates/engine/src/pcb/board.rs:35-65` — `Board` wraps `footprints`, `drawings`, `tracks`, `zones` in `Shared<_>`, but leaves `zone_triangulations: ZoneTriangulations` unshared (`pub zone_triangulations: super::connectivity::algo::ZoneTriangulations`).
- `crates/engine/src/ax/scene.rs:29-41` — `Scene` stores `source: Board`, `board: Board`, `frame: Board`.
- `crates/engine/src/ax/region.rs:251-259` — `frame(board)` clones `Board` and clears `footprints`/`tracks`/`drawings`/`zones`/`zone_triangulations` just to carry design settings, layers, nets, and outline.

Current excerpts:

```rust
// crates/engine/src/pcb/board.rs:51-65
    pub footprints: Vec<Shared<Footprint>>,
    pub drawings: Shared<Vec<Drawing>>,
    pub tracks: Shared<Vec<BoardTrack>>,
    pub embedded_fonts: bool,
    pub embedded_files: EmbeddedFiles,
    pub points: Vec<Point>,
    pub zones: Shared<Vec<Zone>>,
    pub groups: Vec<Group>,
    pub generators: Vec<Generator>,
    pub markers: Vec<super::marker::PcbMarker>,
    pub legacy: Box<LegacySettings>,
    pub file_name: String,
    pub project: Option<super::text_vars::BoardProject>,
    pub zone_triangulations: super::connectivity::algo::ZoneTriangulations,
```

```rust
// crates/engine/src/ax/scene.rs:29-41
pub struct Scene {
    pub global: Vec<Found>,
    pub local: Vec<Found>,
    scoped: ScopedDrc,
    source: Board,
    board: Board,
    frame: Board,
    named: Named,
    margin: i32,
    dirty: Option<usize>,
    connectivity: Mutex<Option<ConnectivityData>>,
    silk: Option<Arc<SilkHits>>,
}
```

Repo conventions:
- **No comments** in Rust code (`xtask comments`).
- `Shared<T>` is Kelvin's COW wrapper (`crates/engine/src/shared.rs` — inspect its Deref/make_mut semantics before wrapping `zone_triangulations`).

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check workspace | `~/kelvin-build/lane-cargo <lane> check -p kelvin-engine -p kelvin-render -p kelvin-app` | exit 0 |
| Engine + render tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-render` and `test -p kelvin-engine ax::` | all pass |
| Memory probe on jetson | `<perf-bin> --scene board --size 1440x900 --scale 2 --fps 30 --frames 900 --realtime <jetson_copy>` + `footprint -p $PID` | malloc small + large drops >= 180 MB |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0 |

## Scope

**In scope**:
- `crates/engine/src/pcb/board.rs` (and callers mutating `board.zone_triangulations`)
- `crates/engine/src/ax/scene.rs`
- `crates/engine/src/ax/region.rs`
- `crates/render/src/scene.rs`
- `crates/render/src/scene/pool.rs`
- `crates/render/src/renderer/` upload/sync files (inspect with `rg "\.prims\b|\.tris\b" crates/render/src/`)

**Out of scope**:
- `crates/render/src/renderer/buffers.rs` & `passes.rs` coverage array (Plan 004)
- `crates/engine/src/ax/scene.rs` incremental DRC rule scheduling (Plan 007 — land Plan 005 first or rebase Plan 007 on top of Plan 005)

## Git workflow

- Branch: `lane/p005-ram-footprint` from `v02`
- Do NOT push or merge into `v02`

## Steps

### Step 1: Wrap `Board::zone_triangulations` in `Shared<ZoneTriangulations>`

1. Inspect `crates/engine/src/shared.rs` to match `Shared<Vec<Zone>>` usage.
2. In `crates/engine/src/pcb/board.rs:64`, change:
   `pub zone_triangulations: Shared<super::connectivity::algo::ZoneTriangulations>,`
3. Update all mutation sites (`rg "zone_triangulations" crates/`) to use `.make_mut()` on write and `Deref` on read.
4. Confirm `Board::clone()` is now O(1) for `zone_triangulations` (16 MB saved per clone).

**Verify**: `~/kelvin-build/lane-cargo <lane> check --workspace --all-targets` -> exit 0; `test -p kelvin-engine zone` -> all pass.

### Step 2: Eliminate redundant `Board` clones inside `ax::Scene`

1. Inspect all uses of `self.source`, `self.board`, and `self.frame` in `crates/engine/src/ax/scene.rs`:
   - `self.source` is ONLY used by `carry_connectivity(&base.source, &prepared)` and `renetted(&base.source, &base.board)`!
   - Instead of retaining a full cloned `source: Board`, record the compact per-item net snapshot `(Vec<(Kiid, i32)>)` needed by `renetted(...)` and pass `&base.board` / minimal item delta to `carry_connectivity` (verify exactly which fields of `&base.source` `carry_connectivity` reads before changing it!).
   - `self.frame` is just a `Board` with empty item vectors used as a template in `sub_board()`. That's cheap once `zone_triangulations` is `Shared` and `frame()` clears it, EXCEPT `frame.layers`, `frame.nets`, `frame.embedded_files`, and `frame.legacy` are still cloned. Share `frame` as `Arc<Board>` or build it lazily from `&self.board` without duplicating `embedded_files`.

**Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine ax::` -> all pass.

### Step 3: Release CPU-side `GpuPrim` and `GpuTri` shadow buffers after GPU upload

1. Audit every reader of `layer.prims` and `layer.tris` in `crates/render/src/` (`rg "\.prims\b|\.tris\b" crates/render/src/`).
   - List every non-upload reader:
     - `HitIndex` build (`crates/render/src/scene.rs`) — check whether `HitIndex` reads `prims`/`tris` or only `boxes`/`slots`!
     - `scan_layer` (`crates/render/src/renderer/buffers.rs:162`) — runs during upload/sync, NOT during draw!
     - Incremental `Scene::patch` / item edit (`crates/render/src/pcb/rebuild.rs`) — check whether item edits mutate `Pool<GpuPrim>` in place via `Arc::make_mut` or rebuild dirty slots from `Board`!
2. **Decision branch based on audit**:
   - **If `HitIndex` and `Scene::patch` do NOT read unmodified `GpuPrim`/`GpuTri` entries** (or only need slot ranges + boxes): add `Scene::release_uploaded_geometry(&mut self)` (or make `Pool::release_cpu(&mut self)` free the `Vec<T>` while retaining `len`, `dirty` ranges, and `generation`, and allow partial GPU `queue.write_buffer` updates from freshly built delta slices).
   - **If `Scene::patch` mutates existing `Pool<GpuPrim>` via `Arc::make_mut` when editing one item**: do NOT break incremental patching! Instead:
     1. Ensure `Scene::upload` / `Staged` drops any duplicate staging copy immediately after `queue.write_buffer` completes (verify `scene.staged = None` after upload).
     2. Compact `GpuPrim` struct size (audit `#[repr(C)] pub struct GpuPrim` field alignment and padding — shrinking `GpuPrim` by even 16 bytes saves 25–35 MB on jetson across both CPU and GPU!).
     3. Replace `Arc::make_mut` full-layer vector copies on edit with chunked pages (`const PAGE_SIZE: usize = 4096; Vec<Arc<Vec<T>>>`) inside `Pool<T>`, so editing 1 item copies at most 1 page (4,096 items) instead of 200,000 items, AND unmodified pages can be evicted from CPU once uploaded to GPU!

**Verify**:
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-render` -> all pass
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app rebuild` -> all pass
- Run jetson resting-RAM probe (`footprint -p $PID` after 25 s) and record exact before/after MB for `malloc small`, `malloc large`, and total `phys_footprint`.

### Step 4: Verify no edit/undo/pick regression

Run targeted tests covering `HitIndex` hit-testing, item drag/move/delete/undo, and `ax::scene` edit sequences:
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-render`
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine ax::`
- `~/kelvin-build/lane-cargo <lane> xtask comments`

## Done criteria

- [ ] `Board::zone_triangulations` is `Shared<ZoneTriangulations>` and all workspace targets compile cleanly
- [ ] `ax::Scene` no longer retains 3 full `Board` copies
- [ ] CPU primitive memory on jetson is reduced by >= 120 MB (measured via `footprint -p` and reported in commit/progress)
- [ ] All `kelvin-render` and `kelvin-engine ax::` tests pass
- [ ] `~/kelvin-build/lane-cargo <lane> xtask comments` exits 0
- [ ] `plans/README.md` status row updated

## STOP conditions

Stop and report back if:
- `HitIndex` or `pcb_bench` / headless CPU fallback reads `GpuPrim`/`GpuTri` after GPU upload in a way that conflicts with freeing CPU pages — report the exact caller sites and switch to the chunked-page + `GpuPrim` compaction path.
- `carry_connectivity` requires full `base.source` geometry rather than item/net snapshots — report which fields it reads before altering `ax::Scene`.

## Maintenance notes

- Combined with Plan 004 (~460 MB VRAM), this plan targets bringing jetson resting footprint from 2.4 GB down toward ~1.5 GB; reaching the strict `<600 MB` bar will additionally require boxing cold `Footprint` metadata fields and making `SnapIndex` (29 MB) + `Kiid` strings compact in a follow-up plan once measured.

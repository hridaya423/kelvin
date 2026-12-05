# Plan 002: Separate monotonic design_generation for RevisionCache, fix saving.rs dirty-state loss, and harden LiveConnectivity

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/engine/src/core/mod.rs crates/engine/src/core/draft.rs crates/engine/src/core/revision_cache.rs crates/engine/src/core/design.rs crates/app/src/shell/saving.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P0
- **Effort**: M
- **Risk**: MED
- **Depends on**: none
- **Category**: bug
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

Three core engine/app correctness defects can serve stale geometry or silently lose user edits:
1. `Draft::take_back` rewinds `Engine::revision` (`R+1 -> R`), violating `RevisionCache::prepare`'s `*built_at >= revision` monotonicity assumption, and `inspect_parked` mutates `self.design` in-place without advancing `revision` at all. Any cache read during or after a parked/aborted draft can return stale items or snap indices.
2. In `crates/app/src/shell/saving.rs:76-118`, `engine.save_board_later(editor)` clears `DocId::Board`/`DocId::Screen(_)` from `self.modified` before `layers_panel::save_local(...)` runs; if `save_local` fails, `LaterWrites` is dropped without calling `engine.save_failed(...)`, leaving unsaved edits marked clean with no close warning.
3. In `crates/engine/src/core/design.rs:262-289`, `LiveConnectivity::get()` calls `.expect(...)` on the background ratsnest thread handle; a panic in `kelvin-ratsnest` crashes the UI thread on every subsequent connectivity read instead of recovering.

## Current state

- `crates/engine/src/core/mod.rs:606-635` — `Engine` holds `revision: u64`, `newest_revision: u64`, and caches `snap_index`, `board_items`, `board_children` (`RevisionCache<T>`).
- `crates/engine/src/core/draft.rs:170-204` — `take_back` sets `self.revision = draft.revision`; `inspect_parked` calls `put_back` twice without changing `revision`.
- `crates/engine/src/core/revision_cache.rs:17-37` — `prepare` checks `if *built_at >= revision { return; }`; `take` and `get` check `*built_at == revision`.
- `crates/engine/src/core/design.rs:262-290` — `LiveConnectivity::get()` calls `.expect(...)` on mutex and thread `.join()`.
- `crates/app/src/shell/saving.rs:70-119` — `save_without_waiting` calls `save_board_later`, then `layers_panel::save_local`, then short-circuits `Err` without calling `save_failed`.

Current excerpts:

```rust
// crates/engine/src/core/draft.rs:174-200
fn take_back(&mut self, mut draft: Draft) -> Draft {
    let marked = self.drafting.take().unwrap_or_default();
    if draft.pickers.is_empty() {
        return draft;
    }
    draft.pickers = self.put_back(std::mem::take(&mut draft.pickers));
    self.modified = draft.modified.iter().chain(&marked).copied().collect();
    self.project_modified = draft.project_modified;
    self.drc_rules_modified = draft.drc_rules_modified;
    self.pending_fill = None;
    self.revision = draft.revision;
    draft
}

pub fn inspect_parked<R>(&mut self, parked: &mut Parked, look: impl FnOnce(&Design, &Diff) -> R) -> Result<R, Stale> {
    if parked.revision != self.revision {
        return Err(Stale);
    }
    if parked.draft.pickers.is_empty() {
        return Ok(look(&self.design, &Diff::default()));
    }
    let pickers = self.put_back(std::mem::take(&mut parked.draft.pickers));
    let diff = self.diff(&pickers);
    let seen = look(&self.design, &diff);
    parked.draft.pickers = self.put_back(pickers);
    Ok(seen)
}
```

```rust
// crates/app/src/shell/saving.rs:75-78
let Some(engine) = self.engine.as_mut() else { return false };
let saved = engine.save_board_later(editor).map_err(|error| error.to_string());
let local = layers_panel::save_local(engine, &self.appearance, &self.doc.layers, i32::from(self.doc.active_layer.0));
match saved.and_then(|(files, board)| Ok((files.into_iter().chain(local?).collect::<Vec<_>>(), board))) {
```

Repo conventions:
- **No comments** in Rust code (`xtask comments` fails on any non-port/non-forced comment).
- Keep KiCad file output byte-identical.

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check engine + app | `~/kelvin-build/lane-cargo <lane> check -p kelvin-engine -p kelvin-app` | exit 0 |
| Engine core & draft tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine core::` | all pass |
| App save tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app save` | all pass |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0 |

## Scope

**In scope**:
- `crates/engine/src/core/mod.rs`
- `crates/engine/src/core/draft.rs`
- `crates/engine/src/core/revision_cache.rs`
- `crates/engine/src/core/design.rs`
- `crates/app/src/shell/saving.rs`
- Related unit tests in `crates/engine/src/core/draft.rs`, `crates/engine/src/core/design.rs`, `crates/app/src/shell/saving.rs` (or `crates/app/src/shell/save_tests.rs` if present)

**Out of scope**:
- `crates/engine/src/ax/scene.rs` (Plan 005 & Plan 007)
- `crates/app/src/preferences/adapter.rs:71` (`apply_at_start` runs at `main.rs:104` before worker threads start; vetted and intentionally left alone)
- Any KiCad file writer formatting

## Git workflow

- Branch: `lane/p002-engine-invariants` from `v02`
- Do NOT push or merge into `v02`

## Steps

### Step 1: Add strictly monotonic `design_generation: u64` to `Engine` and key all `RevisionCache`s on it

1. Add `design_generation: u64` (initialized to `0`) on `Engine` in `crates/engine/src/core/mod.rs:612`.
2. Add helper `fn bump_generation(&mut self) { self.design_generation = self.design_generation.wrapping_add(1); }` and public getter `pub fn design_generation(&self) -> u64 { self.design_generation }`.
3. Call `self.bump_generation()` at every single place `self.design` mutates:
   - `record(...)`, `undo(...)`, `redo(...)`, `put_back(...)` (covering `extend_draft`, `take_back`, `inspect_parked` before AND after `look`, and `commit_parked`), `open(...)`, `merge_filled`, `apply`, and any direct `self.design` swap.
   - Verify with `rg "self\.revision\s*=" crates/engine/src/core/` and `rg "put_back\(" crates/engine/src/core/` that no mutation path misses `bump_generation()`.
4. Keep `self.revision` unchanged for history identity and `Parked.revision == self.revision` staleness checks (do NOT break `Parked` staleness!).
5. Update every caller of `self.snap_index`, `self.board_items`, and `self.board_children` (`prepare`, `take`, `get`) to pass `self.design_generation` instead of `self.revision`.
6. Also check `crates/engine/src/core/revision_cache.rs:20`: keep `*built_at >= generation` (now safe because `generation` is strictly monotonic) and verify `get()` also checks `*built_at == generation`.

**Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine core::draft` -> all pass.

### Step 2: Fix `saving.rs` dirty-state loss when `layers_panel::save_local` fails

1. In `crates/app/src/shell/saving.rs:75-119`:
   - Inspect `layers_panel::save_local` to confirm it only reads `engine` (no mutation of `self.modified`).
   - Call `layers_panel::save_local(...)` **before** `engine.save_board_later(editor)`. If `save_local` returns `Err(error)`, toast the failure and return `false` immediately without ever clearing `self.modified`.
   - Even better, if `save_board_later` succeeds and returns `Some(writes)`, ensure any early error path before spawning `kelvin-save` calls `self.save_failed(&writes.documents(), error)` so `DocId::Board` / `DocId::Screen(_)` are restored to `self.modified`.

**Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app save` -> all pass.

### Step 3: Make `LiveConnectivity::get()` and `rebuild_ratsnest_later()` panic-resilient

1. In `crates/engine/src/core/design.rs:262-290`:
   - Replace `.expect("the ratsnest thread handle is not poisoned")` with `.unwrap_or_else(std::sync::PoisonError::into_inner)`.
   - In `rebuild_ratsnest_later`: if `std::thread::Builder::new().spawn(...)` fails (`Err(_)`), run the ratsnest rebuild synchronously in-place and re-store `data` in `self.ready` instead of panicking with `.expect("the ratsnest thread starts")`.
   - In `get()`: if the background thread handle returns `Err(_)` (panicked), do NOT panic the UI thread; store a backup `Arc<Board>` inside `LiveConnectivity` (only while computing) or fall back cleanly so a worker panic logs to `eprintln!` and rebuilds connectivity synchronously from the board instead of bringing down the app.

**Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine core::design` -> all pass.

### Step 4: Add regression tests

1. In `crates/engine/src/core/draft.rs` tests:
   - `revision_cache_is_not_stale_after_draft_abort_or_park`: populate `board_items` before a draft, mutate an item inside a draft, query `board_items` inside the draft (at `revision = R+1`), abort/park the draft (rewinding `revision` to `R`), then query `board_items` again and assert it reflects the pre-draft design (not the aborted draft).
   - `inspect_parked_advances_generation_for_caches`: populate cache at `R`, park a draft that adds/moves an item, inspect parked and assert `design_generation` differs during `look` and differs again after `inspect_parked` returns.
2. In `crates/app/src/shell/saving.rs` (or existing save test module):
   - `save_local_error_keeps_board_modified`: modify the board, make the `.kicad_prl` target path unwritable (e.g. a directory at the `.kicad_prl` path), call `save_without_waiting`, assert it returns `false` AND `engine.modified().contains(&DocId::Board)` remains `true`.

**Verify**:
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine core::` -> all pass
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app save` -> all pass
- `~/kelvin-build/lane-cargo <lane> xtask comments` -> exit 0

## Done criteria

- [ ] `~/kelvin-build/lane-cargo <lane> check -p kelvin-engine -p kelvin-app` exits 0
- [ ] `~/kelvin-build/lane-cargo <lane> xtask comments` exits 0
- [ ] All 3 new regression tests exist and pass
- [ ] No files outside scope modified (`git status`)
- [ ] `plans/README.md` status row updated

## STOP conditions

Stop and report back if:
- `layers_panel::save_local` depends on side effects of `engine.save_board_later` (e.g., creating project directory or writing `.kicad_pro` first); if so, keep the order and instead call `self.save_failed(&writes.documents(), ...)` when `save_local` fails, or report back.
- Any existing `core::` test expects `design_generation == revision`.
- Verification fails twice after reasonable fixes.

## Maintenance notes

- `Engine::revision()` remains the semantic undo/redo cursor (used for `Parked` staleness and UI revision badges); `Engine::design_generation()` is strictly for cache invalidation.
- Plan 007 (`ax::Scene`) should also verify whether `ax_cache` keys on `revision` vs `design_generation`.

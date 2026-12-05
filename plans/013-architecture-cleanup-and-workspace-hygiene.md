# Plan 013: Architecture cleanup & workspace hygiene (invert kelvin-app -> kelvin-cli via kelvin-ax/kelvin-session, unify deps, split State into AppGlobal + TabState, fix comment violations, replace production `.spawn().expect()`)

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- Cargo.toml crates/app/Cargo.toml crates/engine/Cargo.toml crates/api/Cargo.toml crates/app/src/shell/workspace/mod.rs crates/app/src/shell/mod.rs crates/engine/src/ax/scene.rs crates/app/src/pcm_dialog/work.rs crates/app/src/remote_symbols/mod.rs crates/app/src/shell/pcb/tables.rs crates/app/src/viewer3d/stock_models.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P2
- **Effort**: L
- **Risk**: MED
- **Depends on**: Plans 001–012 (run as the final cleanup wave so crate moves and `State` refactoring cause zero rebase conflicts for feature/perf/UX lanes)
- **Category**: refactor
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

Five structural debt items slow compilation, violate workspace architecture boundaries (`AGENTS.md`), and risk production panics:

1. **Inverted crate dependency (`crates/app/Cargo.toml:19`)**: `kelvin-app` depends on `kelvin-cli = { path = "../cli" }` solely to share AX tool definitions, `codemode`, and formatting/session helpers (`kelvin_cli::ax`, `kelvin_cli::codemode`). Pulling a CLI binary crate into the GUI app violates the clean crate hierarchy in `AGENTS.md` and forces `kelvin-app` to rebuild whenever CLI subcommands change. Extracting the shared library code into `crates/ax` (`kelvin-ax`) lets both `kelvin-cli` and `kelvin-app` depend cleanly on `kelvin-ax` with zero inverted dependency!
2. **Workspace dependency & test-bin drift**:
   - `crates/engine/Cargo.toml:26` pins `png = "0.17"` while every other crate (`app`, `render`, `cli`, `plugins`, `xtask`, `vendor/rune`) uses `png = "0.18"` — compiling two major versions of `png` + `deflate`/`fdeflate` into the workspace!
   - `crates/api/Cargo.toml:22-23` declares `[[bin]] name = "fake_python" path = "tests/support/fake_python.rs"` as a regular workspace binary target so `cargo build --workspace` builds and installs a test-only fake Python binary alongside real products; mark it or move under `dev` / `required-features` / `[[example]]` (verify `CARGO_BIN_EXE_fake_python` test compatibility!).
   - Verify `Cargo.toml:15-16,35-37` (`vendor/rune` & `vendor/rune-kit` patch alignment with the pinned `rev` and `winit`/`parley_engine`/`accesskit_*` git patches).
3. **Fragile manual `std::mem::swap` tab handoff (`crates/app/src/shell/workspace/mod.rs:76-131`)**: `hand_app_to` and `hand_tab_to` perform **25+ manual `std::mem::swap` calls** between `from: &mut State` and `to: &mut State` every time the user switches tabs — including swapping `from.ui` wholesale and then swapping 6 individual subfields of `from.ui` back (`view`, `hierarchy_collapsed`, `selected_violation`, `inspect`, `marquee`, `hover`)! Every new field added to `State` or `Ui` silently leaks across tabs or gets lost on tab switch unless someone remembers to update `hand_app_to`. Splitting `State` into `AppGlobal` (shared across the window) and `TabState` (per open project tab) eliminates the entire 25-swap dance by construction!
4. **Comment-rule violations (`xtask comments`)**: Audit and fix every remaining `xtask comments` violation across `crates/` (including any stray comments outside `// Port of ` / `// Forced by `) so the merge gate passes cleanly with 0 violations.
5. **Production `.spawn().expect(...)` panics & ad-hoc drop threads**:
   - Five production thread spawns call `.spawn(...).expect(...)` (`crates/engine/src/ax/scene.rs:125`, `crates/app/src/pcm_dialog/work.rs:189`, `crates/app/src/remote_symbols/mod.rs:123`, `crates/app/src/shell/pcb/tables.rs:16`, `crates/app/src/viewer3d/stock_models.rs:91`), crashing the entire app on OS thread exhaustion instead of returning a fallible error or running inline.
   - `crates/app/src/shell/mod.rs:2888` spawns a brand-new OS thread (`"kelvin-drop"`) every time `drop_aside(value)` is called instead of sending `Box<dyn Any + Send>` to a single lazy background drop-worker channel.

## Current state

Current code excerpts:

```toml
# crates/app/Cargo.toml:15-27
[dependencies]
kelvin-api.workspace = true
kelvin-engine.workspace = true
kelvin-render.workspace = true
kelvin-cli = { path = "../cli" }
kelvin-plugins.workspace = true
...
png = "0.18"
```

```toml
# crates/engine/Cargo.toml:26
png = "0.17"
```

```rust
// crates/app/src/shell/workspace/mod.rs:76-95
pub(crate) fn hand_app_to(from: &mut State, to: &mut State) {
    std::mem::swap(&mut from.theme, &mut to.theme);
    std::mem::swap(&mut from.keymap, &mut to.keymap);
    std::mem::swap(&mut from.agents, &mut to.agents);
    std::mem::swap(&mut from.manager, &mut to.manager);
    std::mem::swap(&mut from.background_jobs, &mut to.background_jobs);
    std::mem::swap(&mut from.palette, &mut to.palette);
    std::mem::swap(&mut from.updates, &mut to.updates);
    std::mem::swap(&mut from.translations, &mut to.translations);
    std::mem::swap(&mut from.navlib, &mut to.navlib);
    std::mem::swap(&mut from.api, &mut to.api);
    std::mem::swap(&mut from.workspace, &mut to.workspace);
    std::mem::swap(&mut from.ui, &mut to.ui);
    std::mem::swap(&mut from.ui.view, &mut to.ui.view);
    std::mem::swap(&mut from.ui.hierarchy_collapsed, &mut to.ui.hierarchy_collapsed);
    std::mem::swap(&mut from.ui.selected_violation, &mut to.ui.selected_violation);
    std::mem::swap(&mut from.ui.inspect, &mut to.ui.inspect);
    std::mem::swap(&mut from.ui.marquee, &mut to.ui.marquee);
    std::mem::swap(&mut from.ui.hover, &mut to.ui.hover);
```

```rust
// Production .spawn().expect() sites:
// crates/engine/src/ax/scene.rs:125
// crates/app/src/pcm_dialog/work.rs:189
// crates/app/src/remote_symbols/mod.rs:123
// crates/app/src/shell/pcb/tables.rs:16
// crates/app/src/viewer3d/stock_models.rs:91
// And ad-hoc drop thread:
// crates/app/src/shell/mod.rs:2888
    let _ = std::thread::Builder::new().name("kelvin-drop".into()).spawn(move || drop(value));
```

Repo conventions to follow:
- **No comments** in Rust code (`xtask comments`).
- **Workspace build budget (`AGENTS.md`)**: Keep `Cargo.toml` minimal, GPL-3-compatible, and check `du -sh target` / lane build dir disk usage.
- Update `AGENTS.md` layout table if a new workspace member crate (`crates/ax`) is added.

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Full workspace check | `~/kelvin-build/lane-cargo <lane> check --workspace --all-targets` | exit 0, 0 errors |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0, 0 violations |
| Dependency tree check (png) | `~/kelvin-build/lane-cargo <lane> tree -p kelvin-engine -i png` | single `png v0.18.*` |
| Full workspace tests | `~/kelvin-build/pc-sh <lane> 'cargo test --workspace'` | all pass |

## Scope

**In scope**:
- `Cargo.toml` (workspace members + `png = "0.18"` workspace dep + `kelvin-ax`)
- `crates/ax/` (new lightweight crate extracted from `crates/cli/src/ax/` + `crates/cli/src/codemode.rs` shared with `kelvin-app`)
- `crates/cli/Cargo.toml` & `crates/cli/src/lib.rs` (re-export/depend on `kelvin-ax`)
- `crates/app/Cargo.toml` & `crates/app/src/` imports (`kelvin_cli::` -> `kelvin_ax::`)
- `crates/engine/Cargo.toml` & any `png 0.17 -> 0.18` API calls in `crates/engine/src/`
- `crates/api/Cargo.toml` & `crates/api/tests/plugin_python.rs` (clean up `fake_python` packaging)
- `crates/app/src/shell/workspace/mod.rs` & `crates/app/src/shell/mod.rs` (split `State` into `AppGlobal` + `TabState` or `Tab` ownership, plus pooled drop worker)
- `crates/engine/src/ax/scene.rs:125`, `crates/app/src/pcm_dialog/work.rs:189`, `crates/app/src/remote_symbols/mod.rs:123`, `crates/app/src/shell/pcb/tables.rs:16`, `crates/app/src/viewer3d/stock_models.rs:91`
- Any files reported by `xtask comments`
- `AGENTS.md` (update Layout table with `crates/ax`)

**Out of scope** (do NOT touch):
- Any behavioral changes to rendering, DRC, security policies, or UI layout (this plan is strictly refactoring & hygiene — zero behavior changes!)
- `vendor/` upstream crate internals

## Git workflow

- Branch: `lane/p013-arch-hygiene` from `v02`
- Commit each step independently so each refactor is cleanly bisectable; no comments in Rust code; do not push/merge into `v02`

## Steps

### Step 1: Fix all remaining `xtask comments` violations and unify `png` to `0.18`

1. Run `~/kelvin-build/lane-cargo <lane> xtask comments` to get the exact list of any current comment violations across `crates/`. Fix every reported file cleanly (do NOT touch `// Port of ` headers or `// Forced by ` lines).
2. Add `png = "0.18"` to `[workspace.dependencies]` in root `Cargo.toml`, and update `crates/engine/Cargo.toml`, `crates/render/Cargo.toml`, `crates/app/Cargo.toml`, `crates/cli/Cargo.toml`, `crates/plugins/Cargo.toml`, and `xtask/Cargo.toml` to use `png.workspace = true`.
3. Fix any small `png 0.17 -> 0.18` API differences in `crates/engine/src/` (grep `png::` in `crates/engine/src`).
4. Audit `crates/api/Cargo.toml:21-23` (`fake_python`):
   - Check whether `cargo install` / release packaging scripts (`scripts/` or `xtask`) pick up `fake_python`.
   - If `fake_python` is only needed by `crates/api/tests/plugin_python.rs`, either keep it gated behind a `test-helpers` feature or compile it inside the integration test via `rustc` / `example` or set `autobins = false` + `required-features = ["test-support"]` (check that `cargo test -p kelvin-api` still passes without extra flags, or adjust `plugin_python.rs` cleanly).
5. Audit `Cargo.toml:15-37` (`vendor/rune` & `vendor/rune-kit` vs git `rev = "eb5ae6c..."`) and verify `cargo check --workspace --all-targets` emits zero patch mismatch warnings.
   - **Verify**: `cargo tree -i png` shows only `png 0.18.*`; `xtask comments` exits 0; `check --workspace --all-targets` exits 0.

### Step 2: Replace 5 production `.spawn().expect()` calls and pool `drop_aside` worker

1. Replace the 5 production `.spawn().expect()` sites with safe fallible handling:
   - `crates/engine/src/ax/scene.rs:125`: if `std::thread::Builder::new().spawn(...)` returns `Err(_)`, reset `working = false` and execute the pending `work` synchronously (or return cleanly without panicking) so DRC never crashes the process.
   - `crates/app/src/pcm_dialog/work.rs:189`: on `Err(e)`, send an error result into the existing PCM reply channel and show a clean error status in the dialog.
   - `crates/app/src/remote_symbols/mod.rs:123`: on `Err(e)`, send an error into the remote provider channel cleanly.
   - `crates/app/src/shell/pcb/tables.rs:16`: on `Err(_)`, run `make()` inline on the calling thread and return an already-ready state instead of panicking.
   - `crates/app/src/viewer3d/stock_models.rs:91`: on `Err(e)`, record fetch failure status instead of panicking.
2. Replace `crates/app/src/shell/mod.rs:2888` (`drop_aside`) with a single lazy `OnceLock<Sender<Box<dyn Any + Send>>>` backed by one persistent `"kelvin-drop"` worker thread:
   - `drop_aside<T: Send + 'static>(value: T)` sends `Box::new(value)` over the bounded/unbounded channel (falling back to inline `drop(value)` if the worker couldn't spawn). Zero per-drop OS thread creation!
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine -p kelvin-app` passes; grep `spawn\(.*\)\.expect\(` in non-test production code returns 0 hits.

### Step 3: Extract `crates/ax` (`kelvin-ax`) to invert `kelvin-app -> kelvin-cli`

1. Grep `kelvin_cli::` across `crates/app/src/` to get the exact list of every symbol `kelvin-app` imports from `kelvin-cli`.
2. Create `crates/ax` (`name = "kelvin-ax"`) in the workspace depending ONLY on `kelvin-engine`, `kelvin-render`, `kelvin-plugins`, `serde`, `serde_json` (no CLI arg parser, no `main.rs`, no `kelvin-app`).
3. Move the shared AX surface/formatting/codemode modules (`ax/`, `codemode.rs`, shared `all_docs()` helper from Plan 009) from `crates/cli/src/` into `crates/ax/src/`, re-exporting them in `crates/cli/src/lib.rs` if any external callers expect them.
4. Replace `kelvin-cli = { path = "../cli" }` in `crates/app/Cargo.toml:19` with `kelvin-ax.workspace = true` and update `kelvin_cli::` imports in `crates/app/src/` to `kelvin_ax::`.
5. Update the Layout table in `AGENTS.md` to include `crates/ax`.
   - **Verify**: `cargo tree -p kelvin-app` does NOT contain `kelvin-cli`; `cargo check --workspace --all-targets` and `cargo test -p kelvin-ax -p kelvin-cli -p kelvin-app` all pass!

### Step 4: Split `State` tab handoff cleanly into `AppGlobal` + `TabState`

1. Read `crates/app/src/shell/mod.rs` (struct `State` and struct `Ui`) and `crates/app/src/shell/workspace/mod.rs` completely (lines 1–200).
2. Classify every field of `State` and `Ui` into two unambiguous groups (verifying against the existing `hand_app_to` / `hand_tab_to` swap list in `workspace/mod.rs:76-131` so **zero** behavioral change occurs!):
   - **Per-tab (`TabState` / `TabDoc`)**: `engine`, `doc`, `canvases`, `sheets`, `viewer3d`, `tools`, `selected`, `native`, `agent_bar`, `agents` (per-project session/proposal state), `vcs`, `gerbview`, per-tab `TabUi` (`view`, `hierarchy_collapsed`, `selected_violation`, `inspect`, `marquee`, `hover`, `palette_open`, undo toasts), per-tab palette form state (`form`, `form_from_list`, `import_layers`).
   - **App-global (`AppGlobal`)**: `theme`, `keymap`, `manager` (app-level part), `background_jobs`, `palette` (global command list/menu), `updates`, `translations`, `navlib`, `api`, `workspace`, `waker`, `leaving`, global `AppUi` (`now`, `window_size`, `pointer`, `layer_colors`, `user_theme`, `eeschema`, non-undo `toasts`, `next_toast`), shared attach listener port & receiver (`attach_port`, `attach_events`).
3. Refactor `Workspace::tabs` to store `Option<Box<TabState>>` (parked tabs) instead of `Option<Box<State>>`, and hold `pub app: AppGlobal` + `pub tab: TabState` on `State` (or provide thin helper accessors where ergonomic, keeping diff size reasonable).
   - Tab switching (`hand_tab_to`) collapses from 25+ fragile `std::mem::swap` lines down to `std::mem::swap(&mut state.tab, parked_tab)` + copying viewport dimensions!
4. Run all workspace/tab/multi-project tests in `crates/app` to prove tab switching, agent event routing to parked tabs, toast handoff, and viewport preservation work identically.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app workspace` and full `test -p kelvin-app` pass.

## Test plan

- `~/kelvin-build/lane-cargo <lane> xtask comments` -> 0 violations.
- `cargo tree -i png` -> single `png 0.18.*` across entire workspace.
- `cargo tree -p kelvin-app` -> zero dependency on `kelvin-cli`.
- Grep `spawn\(.*\)\.expect\(` across non-test production code in `crates/` -> 0 hits.
- Unit test for pooled `drop_aside`: drop 100 items back-to-back and verify all 100 `Drop` counters increment using a single background worker thread.
- Workspace tab-switch tests: verify switching between 2+ open projects preserves per-tab view, selection, tools, agent proposals, and parked-tab agent routing while sharing app-global theme, keymap, toasts, and attach listener.
- `~/kelvin-build/pc-sh <lane> 'cargo test --workspace'` -> all pass.

## Done criteria

- `kelvin-app` no longer depends on `kelvin-cli`; shared AX logic lives cleanly in `crates/ax`.
- Single `png 0.18` version across the workspace; `fake_python` does not pollute production binary builds.
- `hand_app_to` / `hand_tab_to` replaced by structural `AppGlobal` + `TabState` separation.
- Zero `xtask comments` violations across `crates/`.
- Zero production `.spawn().expect()` panics; `drop_aside` uses a single pooled worker thread.
- Full workspace build and tests pass.

## STOP conditions

- If splitting `State` into `AppGlobal` + `TabState` touches > 120 files in `crates/app` due to direct `s.field` accesses everywhere, use `Deref`/`DerefMut` or split `TabUi` out of `Ui` first and group `TabState` behind a clean boundary rather than churning 150 unrelated UI files; if that still cannot shrink `hand_tab_to` cleanly to <= 5 lines, STOP and propose the exact `State` layout before mass-editing.
- If `crates/ax` extraction hits a circular dependency between `kelvin-plugins` and `kelvin-ax`, STOP and draw the exact crate DAG before moving files.

## Maintenance notes

- With `AppGlobal` vs `TabState` enforced by types, any new state added to Kelvin must explicitly choose per-window or per-tab lifetime — eliminating an entire class of tab-leak bugs permanently.

# Plan 011: Fix broken UX states — stale ghost-diff banner, Agent Bar empty/waiting/clickable states, Studio 3D capture progress & cancel, and Route HUD floating panel list

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/app/src/shell/ghost_diff.rs crates/app/src/shell/agentbar/view.rs crates/app/src/shell/agentbar/mod.rs crates/app/src/viewer3d/studio.rs crates/app/src/shell/tools/route_hud.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P0
- **Effort**: M
- **Risk**: LOW
- **Depends on**: none
- **Category**: ux
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

Four concrete user-facing UI states are currently broken, invisible, or misleading in `v0.2`:

1. **Stale ghost-diff banner is completely invisible (`crates/app/src/shell/ghost_diff.rs:252-256,447`)**: When an agent proposal goes stale because the user edited or deleted an item, `of_calls` builds a `Ghost` from `Diff::default()` with `ghost.stale = Some(...)` — which has **no** added/moved/removed pieces, so `ghost.bounds()` returns `None`! Line 447 checks `if let (Some(words), Some(bounds)) = (..., ghost.bounds())`, so the `"No longer applies: ..."` banner **never renders at all**.
2. **Five Agent Bar UX defects (`crates/app/src/shell/agentbar/view.rs:54-70,139,186-239`, `crates/app/src/shell/agentbar/mod.rs:188`)**:
   - **Silent failure with no project open**: `submit()` (`mod.rs:188`) silently returns when `s.engine.is_none()`, giving the user zero explanation why pressing Enter did nothing, and `view()` renders the normal `"Ask {name}"` input instead of a clear no-project state.
   - **Accept / Reject are unclickable plain text**: `waiting_row` (`view.rs:66-69`) renders `text("Accept")` and `text("Reject")` with keycaps, with NO `.on_press(...)` handlers — users clicking Accept or Reject get zero response.
   - **Transcript disappears when waiting for proposal review**: `view.rs:195` writes `let transcript = (!turns.is_empty() && !waiting).then(...)`, wiping out the conversation and what the agent just explained right when the user needs to read it to decide Accept vs Reject!
   - **No viewport width clamp**: `view.rs:229` hardcodes `.w(WIDTH)` without clamping to viewport width on narrow windows / split views.
   - **Leading-space hack in placeholder**: `view.rs:139` prepends a literal leading space (`format!(" {name} is working...")` / `format!(" Ask {name}...")`) instead of proper input horizontal padding (`.px(...)`).
3. **Studio 3D capture has no frame progress and no cancel (`crates/app/src/viewer3d/studio.rs:269-344`)**: Rendering a 120-frame 4K turntable can take 10–30+ seconds; the user only sees an initial toast `"Rendering a turntable of 120 frames…"` with no frame counter (`"Frame 37 / 120"`) and no way to cancel mid-render.
4. **Route HUD overlaps v0.2 floating panels (`crates/app/src/shell/tools/route_hud.rs:33-34`)**: `FLOATING` and `FLOATING_ALSO` list 17 panel keys to dodge when placing the interactive routing HUD, but omit the newer v0.2 floating panels (`"agent-bar"`, `"assembly"`, `"plugin"`, `"ghost-drc"`, `"sync-row"`).

## Current state

Current code excerpts:

```rust
// crates/app/src/shell/ghost_diff.rs:252-256, 447
        Err(error) => {
            let mut ghost = compose(&Diff::default(), &board_name, &HashMap::new(), &HashMap::new(), engine.revision());
            ghost.stale = Some(stale_words(&error, calls, asked));
            return Some(ghost);
        }
    ...
    if let (Some(words), Some(bounds)) = (ghost.stale.clone().map(|cause| format!("No longer applies: {cause}")).or_else(|| ghost.words()), ghost.bounds()) {
```

```rust
// crates/app/src/shell/agentbar/view.rs:54-70, 139, 195, 229
fn waiting_row(s: &State, k: usize) -> El {
    let c = &s.theme.c;
    row().key(format!("agent-waiting-{k}"))
        ...
        .child(text("Accept").font(ty::LABEL).color(c.ink_muted))
        .child(caps(c, &s.keymap.caps(Action::AcceptProposal)))
        .child(text("Reject").font(ty::LABEL).color(c.ink_muted))
        .child(caps(c, &s.keymap.caps(Action::RejectProposal)))
}
...
        .placeholder(if running.is_some() { format!(" {name} is working; Stop ends the run") } else { format!(" Ask {name} to check or change the design") }, c.ink_muted)
...
    let transcript = (!turns.is_empty() && !waiting).then(|| {
...
    Some(
        surface(c)
            .key("agent-bar")
            .w(WIDTH)
```

```rust
// crates/app/src/shell/agentbar/mod.rs:186-190
pub fn submit(s: &mut State) {
    let prompt = s.agent_bar.edit.text.trim().to_owned();
    if prompt.is_empty() || s.agent_bar.running.is_some() || s.engine.is_none() {
        return;
    }
```

```rust
// crates/app/src/shell/tools/route_hud.rs:33-34
const FLOATING: [&str; 14] = ["identity", "search", "layers", "board-tools", "checks", "inspector", "history", "agent", "proposal", "toasts", "console-panel", "find-bar", "search-pane", "net-inspector"];
const FLOATING_ALSO: [&str; 3] = ["design-blocks", "vertex-pane", "autoplace-progress"];
```

Repo conventions to follow:
- **No comments** in Rust code (`xtask comments`).
- **Design bar (`docs/design-bar.md`) & Theme tests (`crates/app/src/theme/tests.rs`)**: Use ONLY theme tokens (`c.*`, `space::*`, `radius::*`, `motion::*`, `ty::*`), never raw hex/oklch/literal radii. All clickable controls need `.cursor(Cursor::Pointer)`, `.hover(...)`, `.press(...)`, `.focusable(true)`, `.role("button")`, and `.label(...)`.
- **Visual verification (`AGENTS.md`)**: Capture `--snap` screenshots for every modified UI state (stale ghost banner, Agent Bar waiting/no-project/narrow, Studio capture progress bar) and inspect them visually.

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check app | `~/kelvin-build/lane-cargo <lane> check -p kelvin-app` | exit 0, 0 errors |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0, 0 violations |
| Theme lint tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app theme::` | all pass |
| Agent bar & ghost tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app agentbar` | all pass |
| Snap visual verification | `~/kelvin-build/lane-cargo <lane> run --bin kelvin-app -- --scene <scene> --snap <out.png>` | inspect rendered PNGs |

## Scope

**In scope** (the only files you should modify):
- `crates/app/src/shell/ghost_diff.rs`
- `crates/app/src/shell/agentbar/view.rs`
- `crates/app/src/shell/agentbar/mod.rs`
- `crates/app/src/shell/agentbar/scenes.rs` (add/update scene coverage for waiting + no-project states if helpful)
- `crates/app/src/viewer3d/studio.rs`
- `crates/app/src/viewer3d/stage.rs` (only to show the capture progress/cancel pill in the 3D overlay)
- `crates/app/src/shell/tools/route_hud.rs` (lines 33–34 + wherever `FLOATING`/`FLOATING_ALSO` are iterated)

**Out of scope** (do NOT touch):
- `crates/app/src/shell/tools/route_hud.rs:60-79` `NearPads` indexing (Plan 006)
- `crates/app/src/viewer3d/studio.rs:65-110` `as_made_settings` (Plan 008)
- `crates/app/src/viewer3d/stage.rs:224` reduced-motion loop guard (Plan 012)
- `crates/app/src/shell/chrome.rs` `button_face` `PRESS_SCALE` (Plan 012)

## Git workflow

- Branch: `lane/p011-ux-broken-states` from `v02`
- Commit per logical step; no comments in Rust code; do not push/merge into `v02`

## Steps

### Step 1: Anchor stale ghost-diff banner when `ghost.bounds()` is `None`

1. Read `crates/app/src/shell/ghost_diff.rs:430-480`.
2. Change line 447 so the status/stale banner renders whenever `words` is `Some(...)`, computing its anchor position as:
   - If `ghost.bounds()` is `Some(bounds)`: keep the existing corner anchored above `bounds` (`corner[0].round().max(BADGE_EDGE)`, `(corner[1] - space::ROW_H - space::STRIP_GAP).round().max(BADGE_EDGE)`).
   - If `ghost.bounds()` is `None` (which happens on `ghost.stale.is_some()`): anchor cleanly at the top-center of the board canvas below the tool strip (e.g., `row().key("ghost-drc-row").pin(Some(space::EDGE), Some(space::TOOL_STRIP_TOP + space::CONTROL + space::STRIP_GAP), Some(space::EDGE), None).justify_center().child(banner)`), or at `(BADGE_EDGE, space::TOOL_STRIP_TOP + space::CONTROL + space::STRIP_GAP)`.
3. Verify `ghost_diff.rs` unit tests cover `ghost.stale = Some(...)` with `ghost.bounds() == None` and assert the `"ghost-drc"` element is emitted in `overlay(s)`.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app ghost_diff` passes.

### Step 2: Fix all 5 UX defects in Agent Bar (`agentbar/view.rs` & `agentbar/mod.rs`)

1. Read `crates/app/src/shell/agentbar/view.rs` completely (lines 1–260) and `crates/app/src/shell/agentbar/mod.rs` (lines 1–215).
2. **No-project state**:
   - In `agentbar/view.rs:225`: when `s.engine.is_none()`, render a dedicated `no_project(s)` body (matching `no_agent(s)` style): title `"Open a project first"`, one concise sentence explaining the Agent Bar works on the currently open schematic or board, plus a `"Close"` (`Esc`) hint (and an `"Open project…"` button wired to `Action::Open` if available).
   - In `agentbar/mod.rs:188`: if `submit(s)` is somehow invoked while `s.engine.is_none()`, set `s.agent_bar.problem = Some("Open a project before asking an agent.".to_owned())` instead of failing silently.
3. **Clickable Accept / Reject in `waiting_row` (`view.rs:54-70`)**:
   - Replace the static `text("Accept")` + `caps(...)` and `text("Reject")` + `caps(...)` with real interactive buttons using `super::super::chrome::button_caps(...)` (or clickable `row()` buttons with `.key("agent-accept")` / `.key("agent-reject")`, `.role("button")`, `.focusable(true)`, `.cursor(Cursor::Pointer)`, `.hover(...)`, `.press(...)`, `.on_press(|s: &mut State| s.run(Action::AcceptProposal))` and `.on_press(|s: &mut State| s.run(Action::RejectProposal))`).
4. **Keep transcript visible while waiting (`view.rs:195`)**:
   - Change `let transcript = (!turns.is_empty() && !waiting).then(...)` to `let transcript = (!turns.is_empty()).then(...)` (cap `max_h` with `.scroll(...)` if needed so transcript + waiting bar + input row stay comfortably within the viewport height).
   - Also keep `problem` visible if present unless superseded.
5. **Clamp Agent Bar width to viewport (`view.rs:229`)**:
   - Compute available width from the window viewport (check how `split.rs` or `palette` reads window width, e.g., `s.ui.window_size[0]` or `.max_w(WIDTH).w_full()` inside a padded container with `px(space::EDGE)`). Ensure on a 640 px window the Agent Bar shrinks cleanly without clipping off-screen.
6. **Remove leading-space placeholder hack (`view.rs:139`)**:
   - Remove the leading `" "` from both placeholder strings (`format!("{name} is working; Stop ends the run")` and `format!("Ask {name} to check or change the design")`) and apply clean horizontal padding (e.g. `.px(4.0)` or wrapping container padding) on the `text_input` if visual alignment requires it.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app agentbar` passes + capture `--snap` of `agentbar` scenes and visually inspect.

### Step 3: Add live frame progress and cancellation to Studio 3D capture

1. Read `crates/app/src/viewer3d/studio.rs:150-346` and `crates/app/src/viewer3d/stage.rs:150-230` to inspect `Capture`, `shoot(...)`, and where 3D status overlays render.
2. Extend `Capture` in `viewer3d/studio.rs` with:
   - `done: Arc<AtomicU32>` (frames completed so far)
   - `total: u32` (`1` for `Shot::Still`, `120` — or whatever constant `shoot` uses — for `Shot::Turntable`)
   - `cancel: Arc<AtomicBool>`
3. Inside `shoot(...)`:
   - Before each turntable frame, check `if cancel.load(Ordering::Relaxed) { return Err("Cancelled".to_owned()); }` (and clean up any partial output file/folder on cancel).
   - After each frame finishes, call `done.fetch_add(1, Ordering::Relaxed)` and invoke `waker()` so the UI updates smoothly.
4. Add a `cancel_studio_capture(&mut self)` method on `State` that sets `capture.cancel.store(true, Ordering::Relaxed)`.
5. Render a compact floating progress pill in `crates/app/src/viewer3d/stage.rs` whenever `s.viewer3d.capture.is_some()`:
   - Show `"Rendering 4K picture…"` (for `Still`) or `format!("Rendering turntable {done} / {total}")` (for `Turntable`) plus a compact horizontal progress bar (`el().h(3.0).fill(c.accent)` inside `c.well`) and a clickable `"Cancel"` button (`.key("studio-capture-cancel")`, `.role("button")`, `.focusable(true)`, `.on_press(State::cancel_studio_capture)`).
   - When cancelled, show a clean toast `"Capture cancelled"` instead of `"Studio capture failed"`.
   - **Verify**: Unit test in `viewer3d/studio.rs` verifies `cancel` stops the turntable loop early and reports cancelled cleanly; `check -p kelvin-app` exits 0.

### Step 4: Add v0.2 floating panels to `route_hud.rs` obstacle list

1. Read `crates/app/src/shell/tools/route_hud.rs:25-45` and grep `FLOATING` inside `crates/app/src/shell/tools/route_hud.rs`.
2. Verify the exact `.key(...)` strings of all v0.2 floating panels across `crates/app/src/shell/`:
   - `"agent-bar"` (`agentbar/view.rs:228`)
   - `"assembly"` (`plugins/assembly.rs:443`)
   - `"plugin"` (`plugins/panel.rs:473`)
   - `"ghost-drc"` (`ghost_diff.rs:453`)
   - `"sync-row"` (`workspace/split.rs:113`)
   - Check if any other v0.2 floating panels exist (e.g. `"viewer3d-missing"` is 3D-only, so not needed for 2D routing).
3. Add those verified keys to `FLOATING_ALSO` (updating the array length or changing to a `&[&str]` slice so future additions don't require counting elements).
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app route_hud` passes and `theme::` tests pass.

## Test plan

- `crates/app/src/shell/ghost_diff.rs`: unit test asserting `overlay()` produces `"ghost-drc"` when `ghost.stale.is_some()` and `ghost.bounds().is_none()`.
- `crates/app/src/shell/agentbar/tests.rs`:
  - Assert `view()` renders `"agent-no-project"` when `s.engine.is_none()`.
  - Assert `waiting_row` buttons `"agent-accept"` and `"agent-reject"` exist with `.role("button")` and invoke Accept/Reject.
  - Assert `"agent-transcript"` stays present when `waiting` is true.
  - Assert placeholder text does not start with `' '`.
- `crates/app/src/viewer3d/studio.rs`: unit test verifying `cancel` atomic stops turntable capture and clears partial state.
- `crates/app/src/shell/tools/route_hud.rs`: unit test verifying `FLOATING` / `FLOATING_ALSO` includes `"agent-bar"`, `"assembly"`, `"plugin"`, `"ghost-drc"`, and `"sync-row"`.
- Visual `--snap` inspection of Agent Bar (waiting + no-project + narrow viewport) and stale ghost-diff banner.
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app theme::` and `xtask comments` -> 0 violations.

## Done criteria

- Stale ghost-diff banner renders visibly even when `ghost.bounds()` is `None`.
- Agent Bar handles no-project cleanly, keeps transcript visible while waiting, has working Accept/Reject buttons, clamps width to viewport, and has no leading-space placeholder hack.
- Studio 3D capture displays live frame progress and supports responsive cancellation.
- Route HUD dodges all v0.2 floating panels (`agent-bar`, `assembly`, `plugin`, `ghost-drc`, `sync-row`).
- All unit tests, theme tests, `--snap` visual checks, and `xtask comments` pass.

## STOP conditions

- If Rune's `text_input` widget clips the first pixel of placeholder text without a leading space (i.e., if the `" "` was working around a Rune text-layout bug), verify in a `--snap` screenshot! If `text_input` itself needs internal padding, use `.px(...)` on `text_input` (or wrap in a padded container) — if neither shifts the placeholder, STOP and report the Rune `text_input` clipping behavior rather than shipping clipped text.
- If `shoot(...)` in `viewer3d/studio.rs` blocks inside a single opaque encoder call for all 120 frames instead of looping per frame, STOP and report the exact loop structure before adding cancellation.

## Maintenance notes

- Converting `FLOATING` / `FLOATING_ALSO` to a single `&[&str]` slice makes keeping the route HUD obstacle list synchronized with new floating panels trivial.

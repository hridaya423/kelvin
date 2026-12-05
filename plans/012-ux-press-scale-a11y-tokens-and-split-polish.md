# Plan 012: Polish micro-interactions (press scale, reduced motion, transitions), keyboard accessibility, Studio 3D split pane & Auto-Sync toggle, action copy, and theme ratchet

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/app/src/shell/chrome.rs crates/app/src/project_manager/welcome.rs crates/app/src/start_wizard/view.rs crates/app/src/shell/mod.rs crates/app/src/viewer3d/models_panel.rs crates/app/src/viewer3d/stage.rs crates/app/src/shell/agent.rs crates/app/src/vcs/compare/view.rs crates/app/src/shell/workspace/split.rs crates/app/src/shell/workspace/sync.rs crates/app/src/shell/toasts.rs crates/app/src/shell/plugins/assembly.rs crates/app/src/shell/plugins/panel.rs crates/app/src/shell/tools/smart_guides.rs crates/app/src/theme/tests.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P1
- **Effort**: L
- **Risk**: LOW
- **Depends on**: Plan 011 (touches `viewer3d/stage.rs`; run after Plan 011 merges)
- **Category**: ux
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

Several visual-craft, accessibility, motion, and design-system gaps undermine Kelvin's polish bar (`docs/design-bar.md`):

1. **Inconsistent tactile press feedback & literal scale values**: `shell/chrome.rs:181-192` (`button_face`) omits `.press_scale(motion::PRESS_SCALE)`, while `welcome.rs:300` (`.press_scale(0.985)`), `start_wizard/view.rs:68` (`.press_scale(0.97)`), and `shell/mod.rs:2979` (`.fade(0.08, 0.06, 0.97)`) hardcode literal numbers instead of `motion::PRESS_SCALE` / `motion::*`.
2. **Literal radius bypass in `viewer3d/models_panel.rs:399,411`**: Uses `.radius(4.0)` instead of `radius::FULL` for 8×8 status dots.
3. **Unchecked `reduced_motion` loops**: `shell/agent.rs:18` (`presence_dot` halo `.looping(LoopSpec::opacity(...))`) and `viewer3d/stage.rs:224` (`status` `"Updating the 3D view"` `.looping(...)`) animate continuously even when the user's OS/app has reduced motion enabled.
4. **Missing keyboard focusability & roles**:
   - `vcs/compare/view.rs:69-85` (`compare-divider`) and compare action rows lack `.focusable(true)` / `.role("separator")` / keyboard step nudging.
   - `workspace/split.rs:116-152` (`split-divider`) has `.role("separator")` but no `.focusable(true)` or Left/Right arrow resize + Enter/Space reset to 50/50.
   - `shell/toasts.rs:63-76` (`toast-action`) has `.role("button")` and `.on_press(...)` but lacks `.focusable(true)` and `.focus_ring(...)`.
5. **Split View usability gaps (`workspace/split.rs`, `workspace/sync.rs`)**:
   - No clear active-pane focus indicator separating the focused canvas pane from the unfocused pane in Split View.
   - Split View is hardcoded to `Schematic | Board` (`split.rs:159`), with no option to pair `Board | Board3d` (Studio 3D live split pane).
   - `sync.rs` auto-checks schematic->board sync on every edit with no visible Auto-Sync toggle in the sync badge/popover.
6. **Generic dialog button labels (`"OK"`, `"Run"`, `"Done"`)**: Multiple dialogs (`report_dialog/mod.rs:112`, `pad_table/view.rs:208`, `render_job/view.rs:140`, `job_settings/view.rs:104`, `library_tables/view.rs:207`, `dialogs/pcb/*.rs`, `dialogs/sch/*.rs`) label their primary submit button `"OK"` instead of a specific action verb (`"Close"`, `"Apply"`, `"Delete"`, `"Create Array"`, `"Renumber"`, `"Save"`).
7. **Transition & alignment polish**:
   - `plugins/assembly.rs:448` & `plugins/panel.rs:478` use `.transition(motion::fade(...))` without rise/consistent side-panel entrance, and `plugins/assembly.rs:476` (`assembly-pin-one`) omits `.transition(motion::at_once())` so canvas overlays lag behind camera pan/zoom!
   - `tools/smart_guides.rs:324` centers gap labels with a hardcoded `- 22.0` magic offset (`middle[0] - 22.0`) instead of proper centering, misaligning short (`"1 mm"`) and long (`"123.45 mm"`) gap badges.
8. **Theme lint coverage gaps (`crates/app/src/theme/tests.rs:20-36`)**: `literals()` catches `Color::rgb(` / `.radius(4.0)` but misses `Color { r: ... }`, `Color::WHITE`, `Color::BLACK`, literal `.press_scale(0.9...)`, and unguarded spacing literals — letting `vcs/compare/view.rs:26,31` (`Color { r: linear(r), ... }`) slip past the lint.

## Current state

Current code excerpts:

```rust
// crates/app/src/shell/chrome.rs:181-192
fn button_face(c: &Colors, key: String, size: f32, active: bool) -> El {
    let r = if size >= space::CONTROL { radius::ROW } else { radius::TIP };
    el().key(key)
        .size(size, size)
        .center()
        .radius(r)
        .fill(if active { c.active } else { Color::TRANSPARENT })
        .hover(c.hover)
        .press(c.pressed)
        .cursor(Cursor::Pointer)
        .motion(motion::FAST)
}
```

```rust
// crates/app/src/viewer3d/models_panel.rs:399, 411
.child(el().size(8.0, 8.0).radius(4.0).fill(c.warning))
```

```rust
// crates/app/src/shell/agent.rs:12-20
pub(super) fn presence_dot(c: &Colors, busy: bool) -> El {
    let halo = el().key("presence-halo")
        .absolute(-4.0, -4.0)
        .size(14.0, 14.0)
        .radius(radius::FULL)
        .fill(c.ink.alpha(0.18))
        .looping(LoopSpec::opacity(1.6, 0.0, 0.0, 1.0));
    el().size(6.0, 6.0).radius(radius::FULL).fill(c.ink).children(busy.then_some(halo))
}
```

```rust
// crates/app/src/shell/toasts.rs:65-75
                row()
                    .key(format!("toast-action{id}"))
                    .pt(4.0)
                    .role("button")
                    .label(label)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut State| {
                        s.ui.toasts.retain(|toast| toast.id != id);
                        s.run(action);
                    })
                    .child(text(label).font(ty::LABEL_STRONG).color(c.accent))
```

```rust
// crates/app/src/shell/plugins/assembly.rs:476
    vec![canvas(shape).key("assembly-pin-one").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))]
```

```rust
// crates/app/src/shell/tools/smart_guides.rs:324-335
            let at = if gap.axis == 0 { [middle[0] - 22.0, middle[1] + TICK + 4.0] } else { [middle[0] + TICK + 4.0, middle[1] - 8.0] };
```

Repo conventions to follow:
- **No comments** in Rust code (`xtask comments`).
- **Design bar (`docs/design-bar.md`) & Theme tests (`crates/app/src/theme/tests.rs`)**: Every color, radius, font, and motion constant comes from `crate::theme`.
- **Visual verification (`AGENTS.md`)**: Capture `--snap` screenshots for Split View (active pane indicator + Board|3D split), Compare View, Smart Guides gap badges, and Assembly/Plugin panels.

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check app | `~/kelvin-build/lane-cargo <lane> check -p kelvin-app` | exit 0, 0 errors |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0, 0 violations |
| Theme lint tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app theme::` | all pass |
| App unit tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app` | all pass |

## Scope

**In scope** (the only files you should modify):
- `crates/app/src/shell/chrome.rs`
- `crates/app/src/project_manager/welcome.rs`
- `crates/app/src/start_wizard/view.rs`
- `crates/app/src/shell/mod.rs` (line 2979 tooltip fade + reduced-motion helper if needed)
- `crates/app/src/viewer3d/models_panel.rs`
- `crates/app/src/viewer3d/stage.rs` (line 224 reduced-motion guard)
- `crates/app/src/shell/agent.rs` (line 18 reduced-motion guard)
- `crates/app/src/vcs/compare/view.rs` (keyboard focus/roles + move linear Color conversion into `theme` or helper inside `theme/` if required by ratchet)
- `crates/app/src/shell/workspace/split.rs`
- `crates/app/src/shell/workspace/sync.rs`
- `crates/app/src/shell/toasts.rs`
- `crates/app/src/shell/plugins/assembly.rs`
- `crates/app/src/shell/plugins/panel.rs`
- `crates/app/src/shell/tools/smart_guides.rs` (line 324 gap label centering only)
- `crates/app/src/dialogs/` & `crates/app/src/*_dialog/` & `crates/app/src/pad_table/view.rs`, `render_job/view.rs`, `job_settings/view.rs`, `library_tables/view.rs`, `library_tables/options.rs` (specific action labels replacing `"OK"`/`"Run"`/`"Done"`)
- `crates/app/src/theme/tests.rs` & `crates/app/src/theme/motion.rs`

**Out of scope** (do NOT touch):
- `crates/app/src/shell/tools/smart_guides.rs:273-290` spatial indexing (Plan 006)
- `crates/app/src/shell/ghost_diff.rs` & `agentbar/` (Plan 011)
- `crates/app/src/shell/workspace/mod.rs` `State` split (Plan 013)
- `crates/app/src/viewer3d/studio.rs` (Plans 008 & 011)

## Git workflow

- Branch: `lane/p012-ux-polish-a11y` from `v02`
- Commit per logical step; no comments in Rust code; do not push/merge into `v02`

## Steps

### Step 1: Unify `PRESS_SCALE`, fix `.radius(4.0)`, and guard `reduced_motion` loops

1. In `crates/app/src/shell/chrome.rs:181-192` (`button_face`), add `.press_scale(motion::PRESS_SCALE)`.
2. Replace hardcoded press-scale/fade literals:
   - `crates/app/src/project_manager/welcome.rs:300`: add `pub const CARD_PRESS_SCALE: f32 = 0.985;` to `theme/motion.rs` (or use `motion::PRESS_SCALE`) so no literal float remains.
   - `crates/app/src/start_wizard/view.rs:68`: use `motion::PRESS_SCALE`.
   - `crates/app/src/shell/mod.rs:2979`: use `motion::FAST_EXIT` / `motion::PRESS_SCALE` (or a named `motion::TIP_SCALE` / `motion::TIP_ENTER`).
3. In `crates/app/src/viewer3d/models_panel.rs:399,411`: replace `.radius(4.0)` with `.radius(radius::FULL)`.
4. Check how Rune / Kelvin detects reduced motion (grep `reduced_motion` across `crates/app/src` and `vendor/rune`).
   - Guard `.looping(LoopSpec::opacity(...))` in `crates/app/src/shell/agent.rs:18` (`presence_dot` — pass `reduced: bool` or `s: &State`) and `crates/app/src/viewer3d/stage.rs:224`: when reduced motion is active, omit `.looping(...)` and render a static subtle opacity indicator.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app theme::` passes.

### Step 2: Add keyboard focusability and ARIA roles to Compare View, Split Divider, and Toast actions

1. In `crates/app/src/shell/toasts.rs:63-76`: add `.focusable(true)` and `.focus_ring(2.0, 2.0, c.accent)` (matching `agentbar/view.rs` & `start_wizard/view.rs`) to `toast-action{id}`.
2. In `crates/app/src/shell/workspace/split.rs:116-152`:
   - Add `.focusable(true)` and `.focus_ring(2.0, 0.0, c.accent)` to `split-divider`.
   - Add `.on_key(...)` handler on `split-divider` so `ArrowLeft` / `ArrowRight` adjust `s.workspace.split.sheet_share` by `±0.05` (clamped to `[NARROWEST, 1.0 - NARROWEST]`) and `Enter` / `Space` / `0` reset it to `0.5`.
3. Read `crates/app/src/vcs/compare/view.rs` completely:
   - On `compare-divider` (lines 69–85), add `.role("separator")`, `.focusable(true)`, `.focus_ring(2.0, 0.0, c.accent)`, and `.on_key(...)` for Left/Right swipe nudging and `Enter`/`Space` reset.
   - Audit every interactive row/pin/tab in `vcs/compare/view.rs` and add missing `.role("button")` / `.focusable(true)` / `.label(...)` where clickable elements lack keyboard access.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> check -p kelvin-app` exits 0.

### Step 3: Split View active-pane indicator, Board | Studio 3D split option, and Auto-Sync toggle

1. Read `crates/app/src/shell/workspace/split.rs` and `crates/app/src/shell/workspace/sync.rs` completely.
2. **Active-pane indicator (`split.rs`)**:
   - In `pane(s, view, share)`, when `showing_both(s)` is true, add a crisp subtle indicator on the focused pane (e.g., a 2 px top accent bar `el().key(format!("pane-active-{}", view.name())).pin(Some(0.0), Some(0.0), Some(0.0), None).h(2.0).fill(c.accent)` or subtle `c.accent` border edge) so the user immediately sees which pane owns keyboard shortcuts and commands.
3. **Studio 3D split pane (`split.rs`)**:
   - Extend `Split` state with a `right: View` or `pair: SplitPair` (`SchematicBoard | BoardStudio3d`, defaulting to `SchematicBoard` so all existing behavior/tests remain unchanged).
   - Wire a view action / toggle (check `keymap.rs` / view menu) to switch the split pairing between `Schematic | Board` and `Board | 3D`, rendering `pane(s, View::Board, Some(sheet_share))` + `divider(s)` + `pane(s, View::Board3d, None)` when `BoardStudio3d` is selected.
   - Verify `divider(s)` reads the viewport widths of the actual left/right panes rather than hardcoding `SHEET` / `BOARD`.
4. **Auto-Sync toggle (`sync.rs`)**:
   - Add `pub auto_sync: bool` (default `true`, matching current behavior) to `Sync` in `workspace/sync.rs`.
   - When `auto_sync` is `false`, skip automatic background re-checks on every schematic edit (`step_sync`), while keeping a manual `"Check now"` button in the sync popover.
   - Add a clean toggle row (`"Auto-check schematic changes"`) inside the sync popover in `sync.rs`.
   - **Verify**: Unit tests in `workspace/split.rs` and `workspace/sync.rs` pass + `--snap` visual verification of Split View.

### Step 4: Replace generic `"OK"` / `"Run"` / `"Done"` labels with specific action verbs

1. Audit all occurrences of `"OK"`, `"Run"`, and `"Done"` in `crates/app/src/dialogs/`, `report_dialog/mod.rs`, `pad_table/view.rs`, `render_job/view.rs`, `job_settings/view.rs`, `library_tables/view.rs`, `library_tables/options.rs`, and `plugins/panel.rs`.
2. Replace generic primary button copy with clear, specific action verbs that match each dialog's real effect:
   - `report_dialog/mod.rs:112`: `"OK"` -> `"Close"`
   - `dialogs/pcb/delete_items.rs:52`: `"OK"` -> `"Delete"`
   - `dialogs/pcb/create_array.rs:76`: `"OK"` -> `"Create Array"`
   - `dialogs/pcb/renumber_pads.rs:27`: `"OK"` -> `"Renumber"`
   - `dialogs/pcb/swap_layers.rs:50`: `"OK"` -> `"Swap Layers"`
   - `dialogs/pcb/offset_item.rs:38` / `move_point.rs:31` / `position_relative.rs:50`: `"OK"` -> `"Move"`
   - `dialogs/pcb/outset.rs:53`: `"OK"` -> `"Apply Outset"`
   - `dialogs/pcb/unused_pads.rs:29`: `"OK"` -> `"Remove Pads"`
   - `dialogs/sch/new_symbol.rs:47`: `"OK"` -> `"Create Symbol"`
   - `dialogs/sch/update_symbol_fields.rs:36`: `"OK"` -> `"Update Fields"`
   - `dialogs/sch/assign_netclass.rs:40`: `"OK"` -> `"Assign"`
   - `dialogs/pcb/filter_selection.rs:43`: `"OK"` -> `"Filter"`
   - All property/settings dialogs (`page_settings`, `field_properties`, `pin_properties`, `zone_properties`, `router_settings`, `pad_table`, `library_tables`, `render_job`, `job_settings`, etc.): `"OK"` -> `"Apply"` (or `"Save"` where it writes config).
   - Leave status strings like `multichannel.rs:135` (`let status = if ok { "OK" } ...`) alone — only change **button labels**!
   - Check any UI tests asserting button text `"OK"` and update them to the new verb.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app` passes.

### Step 5: Fix panel/overlay transitions (`assembly.rs`, `panel.rs`) and `smart_guides.rs:324` gap label centering

1. In `crates/app/src/shell/plugins/assembly.rs:476`: add `.transition(motion::at_once())` to `canvas(shape).key("assembly-pin-one")...` so pin-1 rings track board pan/zoom instantaneously with zero spring lag.
2. Check how other right-docked panels (`inspector`, `checks`, `layers`) configure `.transition(...)` in `crates/app/src/shell/` and align `plugins/assembly.rs:448` and `plugins/panel.rs:478` to that exact same panel transition helper.
3. In `crates/app/src/shell/tools/smart_guides.rs:324-336`:
   - Replace the hardcoded `middle[0] - 22.0` centering hack on horizontal gaps (`gap.axis == 0`) with true centered positioning: either wrap the badge in a zero-width centered container pinned at `(middle[0].round(), (middle[1] + TICK + 4.0).round())` with `.justify_center()` (or `translate_x(-50%)` / `layout_size` / approximate width from `said.len()` if Rune doesn't support percentage translate — check Rune's `El` API in `vendor/rune` first!).
   - Similarly center vertical gap labels (`gap.axis == 1`) vertically around `middle[1]` instead of hardcoded `- 8.0`.
   - **Verify**: Visual `--snap` of smart-guide gap badges with short (`"1 mm"`) and long (`"100.25 mm"`) values confirms exact visual centering.

### Step 6: Expand `crates/app/src/theme/tests.rs` ratchet

1. Read `crates/app/src/theme/tests.rs` completely (lines 1–160).
2. Extend `literals()` in `theme/tests.rs` to also catch:
   - `Color {` (raw struct color construction outside `theme/`) — move `vcs/compare/view.rs:20-32` linear-sRGB conversion into `crate::theme::srgb([f32; 3])` so `compare/view.rs` passes cleanly!
   - `Color::WHITE` and `Color::BLACK` outside `theme/` (use `c.ink` / `c.ground` / `c.accent_ink` tokens instead — inspect every existing hit first and fix or ratchet).
   - Literal `.press_scale(0.` (must reference `motion::*`).
3. Add a **spacing ratchet** test in `theme/tests.rs` (count existing raw `.px(<num>)` / `.py(<num>)` / `.gap(<num>)` literals outside `theme/` and assert `count <= CURRENT_RATCHET` so no new off-grid magic spacing can regress into the codebase while keeping existing clean code green).
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app theme::` passes with 0 failures and `xtask comments` exits 0.

## Test plan

- `crates/app/src/theme/tests.rs`: expanded lint tests (`Color {`, `Color::WHITE`/`BLACK`, `.press_scale(0.`, `.radius(<num>)`, spacing ratchet) all pass.
- `crates/app/src/shell/workspace/split.rs` & `sync.rs`: unit tests for keyboard divider resize/reset, `Board | 3D` split mode, and `auto_sync = false` gating.
- `crates/app/src/shell/agent.rs` & `viewer3d/stage.rs`: unit tests asserting `.looping(...)` is omitted when reduced motion is enabled.
- `crates/app/src/shell/tools/smart_guides.rs`: `--snap` visual verification of centered gap labels.
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-app --bin kelvin-app` and `xtask comments` -> 0 violations.

## Done criteria

- `button_face` applies `motion::PRESS_SCALE`; zero literal press-scale floats or `.radius(4.0)` remain.
- `reduced_motion` disables continuous opacity loops in `agent.rs` and `viewer3d/stage.rs`.
- Compare divider, Split divider, and Toast action buttons are keyboard-focusable with proper ARIA roles and focus rings.
- Split View shows a clear active-pane indicator, supports `Board | Studio 3D`, and Sync popover has an Auto-Sync toggle.
- Generic `"OK"` button labels are replaced with clear action verbs across dialogs.
- `assembly-pin-one` uses `motion::at_once()` and `smart_guides` gap labels center accurately.
- Expanded `theme/tests.rs` lints and spacing ratchet pass.

## STOP conditions

- If Rune (`vendor/rune`) does not currently expose a `reduced_motion` flag or OS accessibility query, STOP and check whether a `ui.reduced_motion: bool` preference exists in Kelvin's preferences (`crates/app/src/preferences/`); if neither exists, wire a `reduced_motion` setting cleanly into `Preferences` + `State` rather than inventing a no-op stub, or STOP and report.
- If pairing `View::Board3d` in `split.rs` requires two simultaneous wgpu surfaces/compositor changes beyond `pane()`, STOP and report the exact `compositor.rs` constraint before hacking around it.

## Maintenance notes

- Lower the spacing ratchet constant in `crates/app/src/theme/tests.rs` whenever UI files are migrated to `space::*` tokens so drift stays strictly monotonic downward.

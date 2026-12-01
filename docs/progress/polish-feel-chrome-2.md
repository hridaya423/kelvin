# Polish wave 6b: feel of the chrome, second part (agent PL)

Branch `polish/feel-chrome-2`, from `dev` at `0b0dc9e65`. Build directory `C:/kelvin-build/target-ph`, profile `perf`, scratch `C:/kelvin-build/tmp-pl`. Tools: `C:/kelvin-build/tmp-pl/tools` (`feel.py`, `jobs.py` as in wave 6a). Pictures: `D:/kelvin/polish/feel-chrome-2/{before,after,compare}/`. The "before" frames come from `D:/kelvin/polish/feel-chrome/bin-after/kelvin-app.exe` (the end of wave 6a, the same chrome as the start commit).

## Decisions

- `rune-kit` is now vendored in `vendor/rune-kit` (patched through the root `Cargo.toml`, listed in `vendor/rune-kit/KELVIN-CHANGES.md`), because items 2 and 8 change kit controls.
- Item 4: Rune's default fade for a mounted or removed element is now a 0.16 s enter and a 0.12 s exit (`rune::default_transition`), the theme's `MODERATE` and `MODERATE_EXIT`. This covers every dialog and scrim at once (51 files build their own scrim). No scale and no trigger origin: the dialogs know no trigger point.
- Item 5: the group "Select" of the Selection menu is now "Items and Groups" (board and schematic) and "Move and Rotate" (footprint). A submenu opens after the pointer rests 120 ms, or at once on a click or Right arrow. A rest of 300 ms on another row closes it; a quick pass over rows (the diagonal move) closes nothing. A click on an open submenu row leaves it open (it toggled before).
- Item 6: `El::secondary_on_down(true)` on the board and schematic canvases when the right button drag setting is "none" (`stage::menu_on_press`). With pan or zoom set, the menu opens on release as before.

## Items

| # | Item | State |
| --- | --- | --- |
| 1 | Press answers in the frame of the press | done. `vendor/rune/src/runtime/input/hover.rs`: the press track goes to 1 with `Anim::INSTANT` (it used a 0.1 s spring), back to 0 with a 0.1 s ease-out. Strips `before/` and `after/` of `tool-press`, `layer-row-press`, `dialog-press`: on the frame of the press the pixel value is 54 (tool), 54 (row), 68 (dialog button) at once; before it climbed 46, 50, 52, 53 over four frames (tool), 40 to 54 over six frames (row), 55 to 67 (dialog). |
| 2 | Control states | done. Checkbox: a pressed look (hover fill plus the pressed overlay) and a press overlay on the live control; a disabled unchecked box is empty (transparent). Switch: a round knob (14 px in the 36 x 16 track) with no stretch, position carries the state; track gets hover and pressed overlays. Radio: pressed overlay. Picture `after/control-states.png`, crop `compare/control-states-rows.png`. Hover of switch and radio stays quiet (a soft step); judged distinct from rest at 2x. |
| 3 | Toast overlap | done. A toast fades in place for 0.12 s (`leaving`, `toasts::expire`), then it leaves and the next one glides to its place. Strip `after/toast-stack.png` against `before/toast-stack.png`. Test `two_toasts_never_overlap_while_one_leaves_and_the_next_moves_into_its_place`. |
| 4 | Dialog fades on tokens | done. `rune::default_transition` (0.16 s in, 0.12 s out, no bounce) is the default of every mounted element; test `the_default_fade_of_every_mounted_element_and_dialog_runs_on_the_motion_tokens` in `theme/tests.rs`. No scale and no trigger origin: no dialog knows its trigger. |
| 5 | Menus | done. Group names changed so that no path repeats a title (Items and Groups, Arrange Items, Arrange, Modify Items, Move and Rotate); hover opens a submenu after 120 ms, a rest of 300 ms on another row closes it, click and Right arrow open at once; the third level does not overlap the second by more than 6 px at any x of a 1280 wide window. Pictures `after/g5-menu-selection-hover-1920x1080.png` and `-1280x720.png`, `before/g5-menu-selection-1920x1080.png`. Tests in `shell/chrome_feel_tests.rs`. |
| 6 | Context menu press-drag-release | done for the board and schematic canvas when right drag is "none"; with pan or zoom the menu opens on the release as before. Other context menus (rows, panels) still open on release. Deviation entry in `docs/deviations.md`. Tests in `chrome_feel_tests.rs`. |
| 7 | Test args and attach message | done. `shell::init` ignores the process arguments under `cfg!(test)`; the attach failure is silent under `cfg!(test)`. |
| 8 | Text field pointer target | done. The kit's input node has `py(2)`, so it measures 24 points; the look is unchanged (pixel check of the text position in `control-states`). Test `the_text_field_of_the_kit_has_a_pointer_target_of_at_least_24_points`. |
| 9 | Lists keep scroll and selection | partly. Read: the Checks list is a virtual list keyed by marker id, `sync_checks` keeps the selected id while it exists (`checks/run.rs`), so an update of the same list keeps both. A new run clears the selection on purpose (ids are positions in the new run). Test `the_checks_list_keeps_its_selected_row_and_scroll_position_when_the_list_updates` is written and reviewed by eye but not run: drive C fell under 11 GB (see For the orchestrator). The chooser while libraries load and the net inspector are not checked. |

## Evidence

- Idle, 900 frames at 60 fps, jetson, `idle.sh`: before (end of wave 6a) animating 60, at rest 839 on the 4070 and on the UHD; after animating 57, at rest 842 on both. No more idle frames.
- Pan (12 middle-button drags of 150 px, 0.4 s each), `ui+composite` GPU mean in ms, order before, after, after, before. 4070: before 0.105 and 0.098, after 0.079 and 0.087. UHD: before 2.24 and 1.92, after 1.56 and 1.41. Drag (4 primary drags, 4070): before 0.602, after 0.444. A first drag run with 12 drags hung in the before program (killed by process id); not caused by this branch. Drag on the UHD was not measured.
- Press strips: the pressed look is on the frame of the press (item 1 table row).
- `cargo check --profile perf -p kelvin-app --bin kelvin-app`: pass. `cargo test --profile perf -p kelvin-app --bin kelvin-app`: 1625 passed, 1 failed (`a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`, known), 28 ignored; this run held the 9 tests of `chrome_feel_tests` and the token test of `theme/tests.rs`.
- No comment added to Kelvin's own Rust code (checked on the diff; `cargo xtask comments` not run, drive C under the floor).

## Findings beyond the items

- Rune's `motion::INSTANT` is a 0.1 s spring, not zero time; `Anim::INSTANT` is the real one. Other callers of `motion::INSTANT` may ramp the same way.
- Rune ignores `Transition::pop_layout = false`: an exiting node always leaves layout at once. The toast fix therefore fades the toast in place first.
- At x positions where the second menu level opens to the right and the third has no room, the third flips left over the first level (not over its parent). Its overlap with the second level stays under 6 px (test sweep over x at 1280 wide).
- A 12-drag run of the pan script on the before program hung in the headless run (CPU busy for 20 minutes); the 4-drag run is fine.
- The dialog scenes (`update-footprints`) start with the dialog already open, so no strip of a dialog opening was taken; the token test holds the 0.16 s and 0.12 s.

## For the orchestrator

- Drive C had 7.9 GB free at the end (floor 11 GB; the build guard refused a build at 10.1 GB). Another process fills the drive; this branch's target folder is 1.8 GB. Not run for that reason: the test of item 9, `cargo xtask comments`, and `cargo check --workspace --all-targets`.
- The deviation entry for item 6 is in `docs/deviations.md` under "Polish wave 6b"; confirm or reverse it.

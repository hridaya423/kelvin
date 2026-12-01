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

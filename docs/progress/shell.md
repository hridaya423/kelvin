# Stream: shell

Branch `t3/design-kelvin-shell`. It owns `crates/app/src/main.rs`, `crates/app/src/shell/**` and `crates/app/src/theme/**`.

## Done

- Theme tokens in `crates/app/src/theme/`:
  - `colors.rs`: the cold OKLCH palette at hue 258.
  - `layers.rs`: three board-layer palettes. "Kelvin" is the designed palette at equal lightness. "KiCad" and "KiCad Classic" are generated from `common/settings/builtin_color_themes.h`.
  - `motion.rs`: three springs (FAST, MODERATE, SLOW) and three exit tweens.
  - `text.rs`: the type roles, in Inter and IBM Plex Mono.
  - `kit.rs`: the rune-kit `Kit`, built from the palette.
- Fonts copied into `crates/app/assets/fonts/` with their OFL licences.
- Placeholder board data extracted from `demos/royalblue54L_feather` into `D:/kelvin/shell-scratch/board_small.txt` (script: `extract_board.py`).

## In progress

- `shell/` view-model structs, panels, palette, keymap, agent surface.
- `main.rs` with snapshot scenes.

## Remains

- Snapshots at 1x and 2x into `D:/kelvin/snaps/shell/`, then the look-and-iterate loop.
- Script runs that check the hover glide.
- design-slop audit.

## Machine notes

- Drive C has almost no free space. Builds set `TMP` and `TEMP` to `D:/kelvin/tmp`, or rustc crashes with `STATUS_STACK_BUFFER_OVERRUN`.
- Every cargo command uses `-j 4` and runs alone.

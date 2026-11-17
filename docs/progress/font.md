# Stream: font

Branch `t3/port-kicad-text-font-geometry`. Owns `crates/engine/src/font/`. Build with `CARGO_TARGET_DIR=D:/kelvin/target-font cargo ... -p kelvin-engine`.

## State

- Done: stroke font, markup parser, text layout (`getLinePositions`, `drawMarkup`, `StringBoundaryLimits`, `LinebreakText`), `EDA_TEXT` text box and line positions, pen width, `EscapeString`, `UnescapeString`, `ExpandTextVars`, `ResolveTextVars`.
- Gate: `cargo test -p kelvin-engine --test font_oracle` (needs `KICAD_CLI`, set by `.cargo/config.toml`).
  - Board text through `kicad-cli pcb export gerbers`: 7441 segments, maximum difference 0 nm.
  - Schematic text through `kicad-cli sch export svg`: 4841 segments, maximum difference 0 (units of 100 nm).
- Not done: outline fonts, font lookup, KiCad unit tests port. See "Remaining".

## Public API (`kelvin_engine::font`)

See the module docs below once the outline part lands.

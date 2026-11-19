# skrifa 0.44.0, patched

Copy of skrifa 0.44.0 (MIT OR Apache-2.0) from crates.io. The workspace `Cargo.toml` patches `skrifa` to this directory.

One change, in `src/outline/glyf/hint/instance.rs` (`setup`): the control value table is scaled as FreeType 2.13.3 does in `tt_size_run_prep` (`FT_MulFix( cvt / 64, scale )` with the full 16.16 scale). skrifa 0.44.0 and 0.50.0 scale the 26.6 value by `scale >> 6`, which gives other low bits. Without the change, Lato at 358 ppem hints one 26.6 unit away from `kicad-cli` (jetson-agx-thor-baseboard User_Eco1 and User_Eco2).

Dev-dependencies and the `Cargo.toml.orig`, `scripts` and `tests` folders are not copied.

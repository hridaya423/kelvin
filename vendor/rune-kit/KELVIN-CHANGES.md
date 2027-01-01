# Changes to rune-kit in this copy

This folder holds the crate `rune-kit` of the Rune project at revision `eb5ae6c9f77b1a0051d8e1e5ee936ebea086bb90`
(`crates/rune-kit` of `https://github.com/anomalyco/rune`), with the file `LICENSE` of that revision (MIT).
The root `Cargo.toml` of Kelvin points Cargo at it with `[patch."https://github.com/anomalyco/rune"]`.
The folders `tests`, `examples` and the file `rustfmt.toml` are not copied. `Cargo.toml` writes out `edition` and
`license`, and the path dependencies are git dependencies at the pinned revision.

## Changes to the source

| File | Change | Reason |
| --- | --- | --- |
| `checkbox.rs` | A checked or mixed box is filled with `bg_accent` and its mark drawn in `knob_on`; the hover and press fills apply only to an empty box. | The selected mark is a filled ink mark (Kelvin's design bar, section 8). |
| `markdown.rs`, `markdown/` | A quote that starts with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]` draws a title and a rule in its colour in place of the marker; `Block::Quote` holds its kind and `MarkdownStyle::alerts` sets the titles and colours. | The project pages (Docs) show the notices that git servers and mdBook show. |

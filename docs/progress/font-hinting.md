# Stream: font-hinting

Branch `t3/font-hinting`. Owns `crates/engine/src/font/` (outline font files) and `xtask/src/font.rs`. Build directory `C:/kelvin-build/target-font-hinting`. Scratch data and copies of the five boards: `D:/kelvin/oracle/font-hinting/`.

## State

Done:

- Hinting. `OutlineFont` loads glyph outlines through `skrifa` (new dependency, 0.44, MIT or Apache-2.0, already in the lock file through the UI stack) with a `HintingInstance` per character size: `FT_LOAD_NO_BITMAP` is FreeType's default load target (`Target::Smooth { mode: Normal }`), the TrueType interpreter v40, the automatic hinter for TrueType fonts without `fpgm` and `prep`, the CFF hinter for CFF fonts (`Engine::AutoFallback`). The size is KiCad's `FT_Set_Char_Size( face, 0, scaler, 1152, 0 )`: `(scaler * 1152 + 36) / 72` in 26.6, so 358.25 ppem for normal text and 229.25 ppem for super and subscript. skrifa rounds the ppem for fonts with `head` flag bit 3, as FreeType does. The pen receives 26.6 values divided by 64, so `x * 64` gives FreeType's integers back. skrifa decomposes with FreeType's rules (`PathStyle::FreeType`, integer midpoints of 26.6 values).
- Render caches. `kicad-cli` regenerates every outline-font render cache when it saves a board (evidence below), so the board writer now regenerates them too: `pcb::render_cache::render_cache_polygons` ports `EDA_TEXT::GetRenderCache` and the outline branch of `CALLBACK_GAL::DrawGlyph` (glyph polygons, `Fracture` when a glyph has holes) and its stroke branch (overbars and underlines become `TransformOvalToPolygon` ovals of the text thickness, error thickness / 180, `ERROR_INSIDE`). `Out` holds the board (`Out::board`, set by `write_board` and `core::write_item`); `format_text` takes the parent footprint to resolve the shown text. Without a board (`write_footprint`), the writer keeps the stored cache as before.
- `PCB_TEXT::GetDrawRotation` for board text normalises the angle (`Text::draw_rotation` now calls `text_polygons::draw_rotation`). The cache header of `issue14549` needed it (`270`, not `-90`).
- Font lookup. A family that is not installed now goes through the alias rules of the fontconfig configuration that KiCad ships (`D:/KiCad/etc/fonts/conf.d`: `30-metric-aliases`, `40-nonlatin`, `45-generic`, `45-latin`, `49-sansserif`, `60-generic`, `60-latin`, `65-nonlatin`, `69-unifont`), held as data in `font/fontconfig_aliases.txt`. Rules apply in file order: `prefer` inserts before the matched family, `accept` after it, `default` at the end; `49-sansserif` appends `sans-serif` when no generic family is in the list. The first family of the list that exists wins. Example: `Liberation Mono` and `FreeMono` give `Courier New`, as `kicad-cli` reports.

## Paused 2026-11-17 20:52 (machine at its memory limit)

- Last: committed hinting, cache regeneration, overbar ovals, angle normalisation, fontconfig alias rules and English-first style names. `font_oracle` on that head: 20 of 22 outline cases at 0 nm, worst 123 nm (Times bold italic and Segoe Script fake italic, one 26.6 unit each). The release `xtask` build of the head crashed in rustc (0xc0000409, memory), so `render-cache-compare` has not run on the head yet; a stale binary (without the fontconfig, overbar and angle fixes) gave issue22475 1/1 identical, issue14549 5/6, RoyalBlue 66/72, tinytapeout 0/4, jetson 2/72 (worst 6.5 µm, "Recovery button" at 270°, 649 against 650 vertices). FreeType 2.13.3 source (KiCad's bundled version) is downloaded to `D:/kelvin/dl/freetype/freetype-2.13.3.tar.gz` (verified), not yet extracted.
- Next: rebuild, run the gate on the five boards, then find the jetson Lato difference; then extract FreeType to `D:/kelvin/ref/freetype` and port `FT_Outline_EmboldenXY` and the transform on raw points for fake bold and italic; then merge `dev-next`, run the tests and the gates, and report.
- First command: `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp CARGO_TARGET_DIR=C:/kelvin-build/target-font-hinting cargo build -j 4 --release -p xtask`, then `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe KELVIN_REF=D:/kelvin/ref KELVIN_ORACLE=D:/kelvin/oracle/pcb-io-2 C:/kelvin-build/target-font-hinting/release/xtask.exe render-cache-compare` (the untracked `crates/engine/tests/scratch_fontconfig.rs` prints font lookups; delete it before the slice report).

## Evidence that kicad-cli regenerates every cache

- `kicad-cli pcb upgrade --force` on a 9.0 and on a 10.0 file with one `gr_text` in "Ubuntu Sans": the cache is rebuilt in the substitute font (Noto Sans Bold).
- A 10.0 file in "Calibri" (installed) whose first cache vertex was moved by 0.05 mm: `kicad-cli` writes the regenerated vertex, not the stored one.
- The only corpus files with `(render_cache` are the five boards below (search of `demos` and `qa/data`).
- A likely cause: the `EDA_TEXT` copy constructor resets the cache (`common/eda_text.cpp:131`). The exact copy in the load path was not traced; the behaviour was measured.

## Gate numbers

See the table at the end of this file (filled per slice).

## Remaining

| Item | Reason |
| --- | --- |
| Fake italic and fake bold on the raw outline points | KiCad applies `FT_Set_Transform` and `FT_Outline_Embolden` to the outline points (on and off curve) before decomposition. skrifa gives the decomposed path only, so the port shears and emboldens the path points. The shear differs by at most 1 unit of 26.6 (122 nm at 2 mm text); emboldening differs more (see gate). |
| Text boxes | `format_text_box` still writes the stored cache. No corpus board has a text box in an outline font. |
| Library footprints | `write_footprint` has no board, so it keeps the stored cache. No corpus footprint has an outline font. |
| Tofu glyph, symbol charmap fonts, CFF fonts, embedded fonts | As in `font.md`. |

## Parity rows

| Row | Status |
| --- | --- |
| `13-core.md`: Outline (TrueType and OpenType) font and outline decomposer | see gate |
| `13-core.md`: Font lookup and fontconfig | partial: alias rules of KiCad's fontconfig configuration ported; embedded fonts open |

No row of `14-unassigned.md` names this stream.

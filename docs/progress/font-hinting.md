# Stream: font-hinting

Branch `t3/font-hinting`. Owns `crates/engine/src/font/` (outline font files) and `xtask/src/font.rs`. Build directory `C:/kelvin-build/target-font-hinting`. Scratch data and copies of the five boards: `D:/kelvin/oracle/font-hinting/`. FreeType 2.13.3 source (the version KiCad 10.0.8 ships as `D:/KiCad/bin/freetype.dll`): `D:/kelvin/ref/freetype/freetype-VER-2-13-3`.

## State

Done:

- Hinting. `OutlineFont` loads glyph outlines through `skrifa` (new dependency, 0.44, MIT or Apache-2.0, already in the lock file through the UI stack) with a `HintingInstance` per character size: `FT_LOAD_NO_BITMAP` is FreeType's default load target (`Target::Smooth { mode: Normal }`), the TrueType interpreter v40, the automatic hinter for TrueType fonts without `fpgm` and `prep`, the CFF hinter for CFF fonts (`Engine::AutoFallback`). The size is KiCad's `FT_Set_Char_Size( face, 0, scaler, 1152, 0 )`: `(scaler * 1152 + 36) / 72` in 26.6, so 358.25 ppem for normal text and 229.25 ppem for super and subscript. skrifa rounds the ppem for fonts with `head` flag bit 3, as FreeType does. The pen receives 26.6 values divided by 64, so `x * 64` gives FreeType's integers back.
- Fake italic and fake bold on the raw outline points. `font/ft_outline.rs` ports `FT_Outline_Decompose`, `FT_Outline_Get_Orientation`, `FT_Outline_EmboldenXY`, `FT_MulDiv` and `FT_Vector_NormLen` from FreeType 2.13.3 (FreeType licence, GPL-compatible; `FT_Long` is 32 bits on Windows, so the port wraps at 32 bits where FreeType does). `Outline::from_path` rebuilds the tagged points from skrifa's path (it drops the implied midpoints between two conic controls), `shear` is `FT_Set_Transform` with KiCad's 12° matrix, `embolden` is `FT_Outline_Embolden( outline, 1 << 6 )`, and `to_path` decomposes as FreeType does. The orientation that decides holes is the exact `FT_Outline_Get_Orientation`.
- Degenerate contours. KiCad keeps contours that collapse to fewer than three points; the render cache holds them as one- or two-point polygons. The port keeps them. The font oracle skips rings of two points or fewer, because KiCad's Gerber plotter skips them (`common/plotters/GERBER_plotter.cpp:1012`).
- Render caches. `kicad-cli` regenerates every outline-font render cache when it saves a board (evidence below), so the board writer regenerates them too: `pcb::render_cache::render_cache_polygons` ports `EDA_TEXT::GetRenderCache` and the outline branch of `CALLBACK_GAL::DrawGlyph` (glyph polygons, `Fracture` when a glyph has holes) and its stroke branch (overbars and underlines become `TransformOvalToPolygon` ovals of the text thickness, error thickness / 180, `ERROR_INSIDE`). `Out` holds the board (`Out::board`, set by `write_board` and `core::write_item`); `format_text` takes the parent footprint to resolve the shown text. Without a board (`write_footprint`), the writer keeps the stored cache.
- `PCB_TEXT::GetDrawRotation` for board text normalises the angle (`Text::draw_rotation` calls `text_polygons::draw_rotation`).
- Font lookup. A family that is not installed goes through the alias rules of the fontconfig configuration that KiCad ships (`D:/KiCad/etc/fonts/conf.d`: `30-metric-aliases`, `40-nonlatin`, `45-generic`, `45-latin`, `49-sansserif`, `60-generic`, `60-latin`, `65-nonlatin`, `69-unifont`), held as data in `font/fontconfig_aliases.txt`. Rules apply in file order: `prefer` inserts before the matched family, `accept` after it, `default` at the end; `49-sansserif` appends `sans-serif` when no generic family is in the list. The first family of the list that exists wins. Style names sort English (0x0409) first, so a localized name does not hide a bold-italic face.
- New gate: `cargo xtask render-cache-compare [filter]` (`xtask/src/font.rs`) compares each regenerated cache of the five boards with the cache that `kicad-cli pcb upgrade` writes (the pcb-io-2 oracle), and prints caches, identical caches, header differences, vertex counts and the largest distance.

## Evidence that kicad-cli regenerates every cache

- `kicad-cli pcb upgrade --force` on a 9.0 and on a 10.0 file with one `gr_text` in "Ubuntu Sans": the cache is rebuilt in the substitute font (Noto Sans Bold).
- A 10.0 file in "Calibri" (installed) whose first cache vertex was moved by 0.05 mm: `kicad-cli` writes the regenerated vertex, not the stored one.
- The only corpus files with `(render_cache` are the five boards below (search of `demos` and `qa/data`).
- A likely cause: the `EDA_TEXT` copy constructor resets the cache (`common/eda_text.cpp:131`). The exact copy in the load path was not traced; the behaviour was measured.
- Traced in lane `output`, round 1: the parser itself drops every board cache it reads. `parsePCB_TEXT` calls
  `SetVisible( true )` on a board text after its cache, and `parsePCB_TEXT_effects` ends with `SetTextAngle` on a
  footprint text or field (`pcb_io_kicad_sexpr_parser.cpp:4071`); `EDA_TEXT::SetTextAngle` calls `ClearRenderCache`
  without a condition (`common/eda_text.cpp:258`). The board plotter therefore draws fresh glyphs for every text
  (`plot/brditems_text.rs`, `42808521`); with that, tinytapeout-demo's "Liberation Mono" footprint text plots as
  `kicad-cli` plots it.

## Lato: solved (lane `output`, 2026-11-19)

The cause was not the interpreter. skrifa 0.44.0 (and 0.50.0) scale the control value table (CVT) differently from FreeType 2.13.3. `tt_size_run_prep` (`src/truetype/ttobjs.c` 996) computes `FT_MulFix( face->cvt[i] / 64, size->ttmetrics.scale )`: the CVT value in font units times the full 16.16 scale. skrifa computes `Fixed( cvt * 64 ) * Fixed( scale >> 6 )`, which drops the low bits of the scale. For Lato at 358 ppem (units per em 2000, scale 750797) the CVT entries differ by one 26.6 unit in part; the prep program reads them with `RCVT`, and the difference reaches the points that `IUP` interpolates.

How it was found:

- A FreeType 2.13.3 build from `D:/kelvin/ref/freetype/freetype-VER-2-13-3` (MSVC, CMake, Ninja, in `D:/kelvin/tmp/ft`) with a trace in `TT_RunIns`: after each instruction it prints the range, the opcode, the stack top, hashes of the glyph zone (`cur` and `org`), the CVT, and the storage area, and the reference points.
- A copy of skrifa with the same trace in `Engine::run` (`D:/kelvin/tmp/skdbg`).
- The first divergence is in the `prep` program: `RCVT` returns 11788 in FreeType and 11787 in skrifa. The CVT hashes differ from the first `fpgm` instruction.

The fix is in a patched copy of skrifa 0.44.0, `vendor/skrifa` (workspace `[patch.crates-io]`; `vendor/skrifa/KELVIN.md` states the one change in `hint/instance.rs`). Both skrifa 0.44.0 and 0.50.0 have the old formula, so a version bump does not help. The patch could go to skrifa upstream.

Numbers after the patch (release build, head of this commit): `font_oracle` 3 tests pass; `render-cache-compare`: jetson 72 of 72 identical, 43648 against 43648 vertices, largest distance 0 nm (was 2 of 72, 43618 against 43648); the other four boards unchanged at 72, 4, 6, 1 of the same count at 0 nm; `pcb-roundtrip`: identical 602 (4 up to KiCad's heap order), identical to the `kicad-cli` re-save only 47, rejected by both 3, different 0, error 0 (was 5 different, the render-cache files); `board-plot-compare jetson`: 8 of 8 cases equal (was User_Eco1 and User_Eco2 different in the Gerber and SVG cases).

## Gate numbers

Head `f278b33` (dev-next `462f470` merged), before the slice report:

| Gate | Result |
| --- | --- |
| `font_oracle` (22 outline cases against `kicad-cli` Gerber) | 22 of 22 at 0 nm (was 19.6 µm worst before hinting, 123 nm before the FreeType outline port) |
| `render-cache-compare`, RoyalBlue54L-Feather | 72 of 72 caches identical, 9141 against 9141 vertices, 0 nm |
| `render-cache-compare`, tinytapeout-demo | 4 of 4 identical, 17154 against 17154 vertices, 0 nm |
| `render-cache-compare`, issue14549 | 6 of 6 identical, 3576 against 3576 vertices, 0 nm |
| `render-cache-compare`, issue22475 | 1 of 1 identical, 739 against 739 vertices, 0 nm |
| `render-cache-compare`, jetson-agx-thor-baseboard | 2 of 72 identical, 43618 against 43648 vertices, largest distance 6473 nm ("Recovery button", 270°, 649 against 650 vertices); reason above |
| pcb-io-2 files that differ (baseline 5) | pending on this head |
| tests | pending on this head |

Before the stream (pcb-io-2 baseline): the five boards differed only inside outline-font render caches, by 5 to 20 µm.

## Remaining

| Item | Reason |
| --- | --- |
| Text boxes | `format_text_box` still writes the stored cache. No corpus board has a text box in an outline font. |
| Library footprints | `write_footprint` has no board, so it keeps the stored cache. No corpus footprint has an outline font. |
| Tofu glyph, symbol charmap fonts, CFF fonts, embedded fonts | As in `font.md`. |

## Parity rows

| Row | Status |
| --- | --- |
| `13-core.md`: Outline (TrueType and OpenType) font and outline decomposer | hinting, fake bold and fake italic ported; exact against `kicad-cli` on 22 oracle cases and on all 5 render-cache boards (jetson since the patched skrifa) |
| `13-core.md`: Font lookup and fontconfig | partial: alias rules of KiCad's fontconfig configuration ported; embedded fonts open |

No row of `14-unassigned.md` names this stream.

## Output lane, step 0 (2026-11-18)

The lane `output` merged this branch (`8f065a8`) after plot-2, which had its own skrifa hinting in `font/outline.rs`.
The merge keeps this branch's `outline.rs` (fake bold and italic on the raw FreeType points, the `Scales` of
`char_size` and `pixels`) and adds plot-2's accessors for the PDF outline fonts: `face`, `face_is_bold`,
`face_is_italic`, `is_bold`, `is_italic`, `is_fake_italic`, `get_embedding_permission` and `EmbeddingPermission`. The
duplicate `skrifa` line of `crates/engine/Cargo.toml` is gone (the workspace dependency stays). `render-cache-compare`
runs on the lane head in round 1.

## Output lane, round 1 (2026-11-18)

`render-cache-compare` on the build of `d78c1418` (`D:/kelvin/font-hinting/render-cache-o8.txt`): the same numbers as the
table above. RoyalBlue54L-Feather 72 of 72, tinytapeout-demo 4 of 4, issue14549 6 of 6, issue22475 1 of 1 identical at
0 nm; jetson-agx-thor-baseboard 2 of 72 identical, 43618 against 43648 vertices, largest distance 6473 nm (Lato
hinting, above). `pcb-roundtrip` on the same build: 1 file different (jetson), was 5 before this scope.

### Gates on the merged head (`4b313757`, code `f9133d18`)

`dev-next` `9685d547` and `8ec3e9ef` are merged. Release `xtask` `D:/kelvin/oracle/plot-2/xtask-o4.exe`:

| Gate | Result |
| --- | --- |
| `font_oracle` (`crates/engine/tests/font_oracle.rs`, `KICAD_CLI` set) | `outline_font_matches_kicad_gerber`, `stroke_font_matches_kicad_gerber`, `stroke_font_matches_kicad_schematic_svg`: pass (no case differs) |
| `render-cache-compare` (`D:/kelvin/font-hinting/render-cache-o9.txt`) | RoyalBlue54L-Feather 72 of 72, tinytapeout-demo 4 of 4, issue14549 6 of 6, issue22475 1 of 1 identical at 0 nm; jetson 2 of 72, 43618 against 43648 vertices, largest distance 6473 nm (Lato) |
| `pcb-roundtrip` (`D:/kelvin/font-hinting/pcb-roundtrip-o9.txt`) | 601 identical (3 up to KiCad's heap order), 47 identical to the `kicad-cli` re-save only, 3 rejected by both, 1 different (jetson, Lato render caches), 0 errors |
| tests on `785df030` | 1,327 passed, 0 failed, 2 ignored |

The numbers equal those of round 1 on `d78c1418`. The remaining items are the table "Remaining" above.

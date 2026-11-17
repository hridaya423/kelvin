# Stream: font

Branch `t3/port-kicad-text-font-geometry`. Owns `crates/engine/src/font/`. Build with `CARGO_TARGET_DIR=D:/kelvin/target-font cargo ... -p kelvin-engine -j 4`. Run one cargo or kicad-cli process at a time.

## State

Done: stroke font, markup parser, text layout, `EDA_TEXT` text box, line positions and pen width, string escapes, `ExpandTextVars`, outline fonts (rustybuzz shaping, glyph decomposition, bezier flattening, fake bold and italic, font lookup), port of KiCad's own tests.

Not done: see "Remaining".

## Gate numbers

Run `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo test -p kelvin-engine --test font_oracle -j 4 -- --nocapture`. Each test skips when `KICAD_CLI` is unset.

| Gate | Compared | Result |
| --- | --- | --- |
| Stroke font, board text, `pcb export gerbers` | 7441 segments, 70 cases | maximum difference 0 nm |
| Stroke font, schematic text, `sch export svg` | 4841 segments | maximum difference 0 (units of 100 nm) |
| Outline fonts, board text, gerber regions | 22 cases, 11 faces | worst boundary distance 19.6 µm, see below |
| KiCad `test_markup_parser`, `test_kicad_stroke_font`, `test_text_attributes`, `test_eda_text` | 6 tests | pass |
| KiCad `test_expand_text_vars` (suite `ExpandTextVarsTests`) | 12 tests | pass |

### Outline font comparison

Each case is 2 mm text, one text per 100 mm cell. The test reads the filled regions (`G36`/`G37`) of the KiCad gerber and compares them with `TextItem::plot_glyphs`. The metric is the largest distance from any vertex of one result to the boundary of the other, in both directions.

| Font | Text | KiCad to ours | Ours to KiCad |
| --- | --- | --- | --- |
| Arial | Hamburgefonts 0123 | 5.8 µm | 5.9 µm |
| Times New Roman | same | 12.2 µm | 11.9 µm |
| Courier New | same | 7.9 µm | 7.9 µm |
| Verdana | same | 10.6 µm | 10.6 µm |
| Segoe UI | same | 9.8 µm | 9.8 µm |
| Calibri | same | 7.0 µm | 9.9 µm |
| Consolas | same | 5.3 µm | 5.4 µm |
| Georgia | same | 12.1 µm | 12.0 µm |
| Arial bold, italic; Times bold italic | short words | 12.6, 13.3, 13.2 µm | 12.4, 6.7, 15.1 µm |
| Segoe Script, fake italic | Fake style script | 19.6 µm | 17.5 µm |
| Arial and Times, kerning and ligature text | AVAWTo kerning fi office | 9.6 and 9.5 µm | same |
| Arial rotated 30°, Verdana mirrored | | 11.4 and 10.6 µm | 11.3 and 10.6 µm |
| Calibri two lines, Arial super and subscript, tab | | 5.7, 5.7, 9.6 µm | 6.5, 5.0, 9.6 µm |
| Segoe UI Greek and Cyrillic, Arabic | | 6.2, 9.5 µm | 6.2, 9.5 µm |
| Missing font (falls back) | No such font | 3.9 µm | 3.9 µm |

The horizontal extents of every case match KiCad exactly (0 nm), so advances, kerning, ligatures, mirroring, tab stops and alignment match. The vertical extents differ by 0 to 6 µm, and the worst boundary distance is 20 µm.

Cause of the residual: KiCad calls `FT_Load_Glyph(face, id, FT_LOAD_NO_BITMAP)`, which hints the glyph. FreeType's TrueType interpreter (v40) moves points vertically onto the pixel grid. KiCad sets 1152 dpi, so one pixel is about 1/358 em, which is 5 to 8 µm at 2 mm text. This port does not run the TrueType bytecode, so it keeps the unhinted outline. The size of the residual (at most about 1.5 pixel) and the exact horizontal match agree with this cause. Further reduction needs a hinting engine, for example the `skrifa` interpreter. That adds a dependency and no hinted-output oracle exists apart from `kicad-cli` itself.

Two smaller known differences:

- KiCad merges holes into outlines (fractured regions) in its gerber, so ring counts differ (ours 23, KiCad 17 for the first case). The metric ignores ring structure.
- Contours that collapse to fewer than 3 distinct vertices are dropped in `build_glyph`. KiCad keeps them in `GLYPH_DATA`, but its polygon cleanup removes them before any output.

## Public API (`kelvin_engine::font`)

Geometry types are local to this module: `V2D` (f64 vector), `Angle { degrees }`, `Box2I`, `Box2D`. Points that leave the module use `geom::V2`. These duplicate what `geom` may later provide; replace them then.

### Fonts

- `get_font(name, bold, italic, embedded_files: &[PathBuf]) -> Font`. An empty name or a name that starts with `KiCad Font` gives the stroke font. Any other name goes through font lookup. When lookup fails, the result is the stroke font. Results are cached per `(name, bold, italic)`.
- `enum Font { Stroke(&'static StrokeFont), Outline(Arc<OutlineFont>) }` with these methods:
  - `is_stroke`, `is_outline`, `interline(glyph_height, metrics)`, `super_sub_size_multiplier`, `super_sub_baseline_offset(style)`.
  - `get_text_as_glyphs(glyphs: Option<&mut Vec<Glyph>>, text, &Placement, position, style) -> TextRun { next: V2, bounding_box: Box2I }`.
  - `draw_markup`, `get_line_positions`, `draw(text, position, cursor, &TextAttributes, &Metrics) -> Vec<Glyph>`, `get_lines_as_glyphs` (outline text, all lines).
  - `string_boundary_limits(text, size, thickness, bold, italic, metrics) -> V2`, `get_aligned_draw_position`, `linebreak_text(text, column_width, size, thickness, bold, italic) -> String`.
- `Placement { size, angle, mirror, origin }` carries what KiCad passes as separate arguments.
- `fontconfig::find_font(name, bold, italic, embedded_files) -> Option<FoundFont { file, face_index, result }>`. `FindResult` is `Ok`, `Substitute`, `MissingBold`, `MissingItal` or `MissingBoldItal`. Matching uses fontdb on the system fonts, then fontconfig-like scoring (family, style name, slant, weight), then the sans-serif, serif and monospace lists of fontconfig's `60-latin.conf`.

### Glyph data

- `enum Glyph { Stroke(StrokeGlyph), Outline(OutlineGlyph) }`.
- `StrokeGlyph { strokes: Vec<Vec<V2D>>, bounding_box }`. `Glyph::stroke_segments()` gives integer segments with KiCad's truncation.
- `OutlineGlyph { polygons: Vec<Polygon> }`, `Polygon { outline: Vec<V2>, holes: Vec<Vec<V2>> }`. Outline fonts are already flattened (error size 2, as KiCad's `FontErrorSize`). Fracturing and triangulation are left to the consumer.

### Text items

- `TextAttributes` has the fields of KiCad's `TEXT_ATTRIBUTES` (colour omitted), `Default`, and `compare(&other) -> Ordering` in KiCad's key order.
- `TextItem { shown_text, draw_pos, attributes }` has these methods:
  - `effective_pen_width(default_pen_width)`, `interline(metrics)`.
  - `text_box(line, metrics) -> Box2I`, `line_positions(line_count, metrics) -> Vec<V2>`.
  - `effective_text_shape(Option<(Box2I, Angle)>, metrics)`, `plot_glyphs(default_pen_width, offset, metrics)`.
  - `compare(&other)`.
- `Metrics::DEFAULT` holds interline pitch 1.68, overbar 1.23 and underline −0.16.
- Free functions: `pen_size_for_bold`, `pen_size_for_normal`, `clamp_text_pen_size` (module `text`).

### Strings (`font::strings`)

`escape_string(source, EscapeContext)`, `unescape_string`, `expand_text_vars(source, Option<Resolver>, ExpandFlags, depth)`, `resolve_text_vars`, `restore_escaped_markers`. A `Resolver` is `&dyn Fn(&mut String) -> bool`.

### Markup (`font::markup`)

`parse(&str) -> Node`. `Node { kind: NodeKind, content: Option<String>, children }`, with the same shape as KiCad's `MARKUP::NODE`.

## Decisions

- Coordinates follow KiCad: board nm, schematic 100 nm. `V2D` to `V2` truncates, `ki_round` rounds half away from zero.
- Text variable expansion treats `${...}` and the `<<<ESC_DOLLAR:` markers as KiCad does. The `@{...}` math evaluator is not ported. The text is passed through.
- Code point semantics are used for strings. KiCad on Windows works on UTF-16 units, so text with characters above U+FFFF can differ on that platform.
- Outline font size compensation 1.4, face size 1433, subscript size 917 and super and subscript offsets are KiCad's values. Fake bold and fake italic apply when lookup returns `MissingBold`, `MissingItal` or `MissingBoldItal`. Fake bold uses an approximation of `FT_Outline_Embolden(1 << 6)`.
- Font lookup is an approximation of fontconfig (Windows KiCad also uses fontconfig, with the system font directories). When fontdb and fontconfig disagree for an unusual family, the result can differ.
- Items must supply draw rotation, keep-upright and flip handling themselves. This module takes final attributes.

## Remaining

| Item | Reason |
| --- | --- |
| TrueType hinting (v40) for outline fonts | Cause of the 6 to 20 µm vertical residual. Needs a bytecode interpreter dependency. Decide with the owner whether 20 µm at 2 mm text is acceptable for fab output. |
| Tofu (`.notdef`) glyph box for missing glyphs | Rare. The outline path returns no polygons for a glyph without an outline. |
| Symbol charmap fonts (`symbol_pua_test.ttf` case) | The test font is not in `D:/kelvin/ref/kicad` (the `resources/fonts` directory is absent), so no oracle exists. KiCad's three outline font tests need that directory. One was ported using an installed font (`outline_interline_ignores_face_height_ratio`). |
| CFF (`.otf`) fonts | No installed OpenType CFF font on this machine to compare. The decomposer handles cubic curves in code, but no gate reaches it. |
| Math evaluator (`@{...}`) | Belongs with the project and variable resolver stream. |
| Hover, URL mouse handling | UI concern, not geometry. |
| Embedded font loading from board files | `get_font` accepts embedded file paths. Extraction from `.kicad_pcb` belongs to the project file stream. |

## Tests

- `crates/engine/tests/font_oracle.rs`: three gates above.
- `crates/engine/tests/font_kicad_tests.rs`: ports of `test_markup_parser.cpp`, `test_kicad_stroke_font.cpp`, `test_text_attributes.cpp`, `test_eda_text.cpp`.
- `crates/engine/tests/font_expand_text_vars.rs`: port of the `ExpandTextVarsTests` suite.

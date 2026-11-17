# Stream: drawing-sheet

Branch `t3/drawing-sheet-items`. Owns `crates/engine/src/drawing_sheet/` and `xtask/src/drawing_sheet.rs`. Build with `CARGO_TARGET_DIR=D:/kelvin/target-drawing-sheet cargo ... -p kelvin-engine -p xtask -j 4`. Run one cargo or `kicad-cli` process at a time.

## State

Done: the draw item list of a drawing sheet for a page, a title block and a sheet context, with the page info and title block types, the text variable resolver, the label incrementer, and the gate against `kicad-cli`.

Not done: see "Remaining".

## Gate numbers

Run `cargo xtask drawing-sheet-compare` (set `DS_FILTER=<part of a label>` to run one sheet; the SVGs are cached under `D:/kelvin/oracle/drawing-sheet/sch-NN` and `pcb-V-N`, so delete those directories to force a new `kicad-cli` run).

Schematic plots (`sch export svg --drawing-sheet <file>`): one root plus 32 sub-sheets in one `kicad-cli` run per drawing sheet. The 32 sub-sheets are the 15 standard page types A5 to A0, A to E, USLetter, USLegal, USLedger and GERBER in landscape and portrait, and `User` 300 x 200 mm and 200 x 300 mm. Every page has its own title block (title, date, revision, company, 9 comments, one comment with `${DS_TEST}` from `-D`, one with `${TITLE}`, one with a line break). The comparison covers every polyline (lines, rectangles, polygons, stroke text segments) in order, its pen width, every text string, and bitmap position and size.

| Drawing sheets | Pages | Draw items | Polylines compared | Texts compared | Largest coordinate or width difference |
| --- | --- | --- | --- | --- | --- |
| 41: the built-in default, 36 templates in `D:/KiCad/share/kicad/template`, 4 corpus files (`pagelayout_logo`, `cern-ohl-left`, `custom_ds`, `cartiglio_IPSES`) | 1353 | 121,338 | 3,801,578 | 59,370 | 0 (units of 100 nm) |
| `synthetic features` (our own sheet) | 33 | 1,509 | 87,448 | 889 | 0 |
| `synthetic outline fonts` | 33 | 231 | 0 (filled glyphs) | 231 | extents differ by at most 134 (13.4 µm) |
| `synthetic bitmaps` | 33 | 157 | 0 | 0 | 157 bitmaps, 0 |

The synthetic features sheet covers: bounding boxes (`maxlen`, `maxheight`), bold, italic, rotation by 30, 90, 180, 270 degrees, all justifications, multi-line text (`\n`), label increments (`incrlabel` on numbers and letters), markup, all four corner anchors, a repeat that leaves the page, first-page-only and later-pages-only items, rotated polygons with repeat and two contours, and text variables.

Board plots (`pcb export svg --mode-multi --layers F.Cu,Edge.Cuts`): 3 drawing sheets (built-in default; default plus a text with `${LAYER}`, `${SHEETNAME}`, `${FILENAME}`, `${PROJECTNAME}`, `${PAPER}`; the same with zero line widths so that the default pen width shows) on 3 boards (A4, A2 portrait, User 250 x 180 mm), 2 layers each, in nm.

| Drawing sheets | Pages | Draw items | Polylines compared | Texts compared | Largest difference |
| --- | --- | --- | --- | --- | --- |
| built-in default | 6 | 412 | 12,809 | 226 | 50 nm |
| default plus layer text | 6 | 418 | 15,119 | 232 | 50 nm |
| default pen widths plus layer text | 6 | 418 | 15,119 | 232 | 50 nm |

The SVG holds millimetres with 4 decimals, so its step is 100 nm and a difference of 50 nm is exact agreement (the SVG rounds half-way values with `printf`, we round half away from zero).

Unit tests: 14 tests in `crates/engine/src/drawing_sheet` (`cargo test -p kelvin-engine --lib drawing_sheet`). `cargo test -p kelvin-engine -p xtask -j 4` passes: 177 engine unit tests, 12 + 6 + 3 engine integration tests (font), 2 xtask tests, 0 failures.

## Public API (`kelvin_engine::drawing_sheet`)

- `build_draw_items(&DrawingSheet, &PageInfo, &TitleBlock, &SheetContext) -> Vec<DrawItem>`. This is `DS_DRAW_ITEM_LIST::BuildDrawItemsList`. The order is the model order, with repeats in order, as KiCad plots after the bitmaps. KiCad plots bitmaps first; a renderer must do the same.
- `SheetContext` (plain struct, `SheetContext::schematic()` for 100 nm units, `SheetContext::board()` for 1 nm): `iu_per_mm`, `default_pen_width`, `page_number`, `sheet_count`, `file_name`, `sheet_name`, `sheet_path`, `sheet_layer`, `variant_name`, `variant_description`, `is_first_page`, `properties`, `project: ProjectVars`, `clock: Clock`, `kicad_version: Option<String>`, `flags`.
- `DrawItem::{Line, Rect, Polygons, Text, Bitmap}`, each with `peer: Peer { item, index }` (index in `DrawingSheet::items` and in the repeat run), positions in internal units, and `pen_width` (the pen that `SyncDrawItems` stores; a plotter draws with `max(pen_width, default_pen_width)`).
- `DrawText::text_item()` gives the `font::TextItem` (unescaped shown text, attributes). `DrawText::plot_pen_width(default)` and `DrawText::plot_glyphs(default)` give what `PlotDrawingSheet` plots, through `font::TextItem::plot_glyphs`.
- `DrawBitmap { position (centre), pixel_width, pixel_height, scaling_factor, size }`. The image stays in `DsBitmap::image` (PNG bytes); `PngHeader::read` gives size and resolution.
- `PageInfo`, `PageSizeType` (all 16 standard types, `from_name`, `name`, portrait, user size passed in, `set_width_mils`/`set_height_mils` with the 10 mil clamp). KiCad keeps the user size in a static; here `PageInfo::new(type, portrait, user_size_mils)` takes it.
- `TitleBlock { title, date, revision, company, comments: [String; 9] }` with `text_var_resolver` (`TITLE_BLOCK::TextVarResolver`), `contextual_text_vars` (`GetContextualTextVars`), `text_vars()` (the list that `DS_DRAW_ITEM_LIST::GetTextVars` gives).
- `ProjectVars { name, text_vars, vcs_hash, vcs_short_hash }` with `text_var_resolver` and `expand` (`PROJECT::TextVarResolver`, `ExpandTextVars( ..., aProject )`). `Clock` carries what `wxDateTime::Now()` gives (`Clock::utc_now()` is UTC, wx uses local time).
- `increment_string(text, delta)` (`STRING_INCREMENTER` with skip-IOSQXZ off, no index limit, part 0).

## Decisions

- Singleton `DS_DATA_MODEL::GetTheInstance()` becomes the `&DrawingSheet` parameter. `SetupDrawEnvironment` is a local struct. `m_EditMode` is not ported (editor only). A parsed drawing sheet with no items stays empty (KiCad's parser sets `AllowVoidList`).
- `m_WSunits2Iu` is `iu_per_mm * 0.0254 / 10 * 10 / (25.4 / 1000)`. The `/ 10 * 10` is what `PlotDrawingSheet` does with the plotter's IUs per decimil.
- KiCad quirks kept: polygon corners are truncated to integers (not rounded) for the bounding box used by the repeat test and for the final unit conversion; `SetConstrainedTextSize` measures in whole millimetres (`KiROUND( (int) width / 1000.0 )` after `(int)` truncation); the label of a repeated text is the increment of `m_TextBase`, not of the expanded text, and an item that is skipped as outside the page does not step the label; `${KICAD_VERSION}` is `KiCad E.D.A. <version>`; the properties map is consulted only when no title block is attached; consecutive equal polygon points are dropped (`SHAPE_LINE_CHAIN::Append`).
- Text variables are expanded with `font::strings::expand_text_vars`. `@{...}` is not evaluated (see Remaining).

## KiCad surprises (evidence)

- `AlphabeticFromIndex` reads `aAlphabet[-1]` for an index with a zero digit in the second column (676 gives `ZA`). `increment_string` returns `None` there, so the label falls back to the base text. It needs a repeat label of at least 676 steps, so no sheet reaches it (repeat count is at most 100 but `incrlabel` is unbounded).
- The SVG plotter writes a closed polygon without its last point and then `Z`; the gate drops the last point of a closed outline the same way.
- A `.kicad_wks` with a quoted string that holds a raw line break makes `kicad-cli` print `Unterminated delimited string` and plot the built-in sheet instead, with exit code 0.

## Overlap to clean up later

The board I/O stream and the schematic I/O stream each port their own `PAGE_INFO` and `TITLE_BLOCK`. This module has a third copy (`page_info.rs`, `title_block.rs`), complete for the drawing sheet. A cleanup stream must keep one copy: `PageInfo` here takes the user size as an argument instead of a static, and `TitleBlock` has public fields. `PAGE_INFO::Format` and `TITLE_BLOCK::Format` (file writers) and the wx paper ids and descriptions are not ported here.

## Remaining

| Item | Reason |
| --- | --- |
| `@{...}` math evaluator in text | Not ported anywhere yet (`EXPRESSION_EVALUATOR`). A text with `@{...}` keeps its markers. |
| Outline-font text compared by extent only | The SVG holds filled glyph polygons; the largest extent difference is 13.4 µm, the hinting residual that `docs/progress/font.md` explains. Multi-line outline text has no gate case (KiCad plots one group per line). |
| Bitmap pixel data | The gate compares position and size of the image box. PNG decoding is not needed for the draw item. The PPI of a PNG with a `pHYs` chunk follows `wxPNGHandler` from memory (metres divided by 100, then `* 2.54`), with no oracle: no corpus sheet has a bitmap and the test PNG has no `pHYs`. |
| `FILEPATH` and `FILENAME` on a platform with other separators | Both separators `/` and `\` split `FILENAME`; `FILEPATH` returns the string unchanged (wx normalises to the native separator). |
| `CURRENT_TIME_LOCALE` format | KiCad uses the OS locale; `Clock` writes `HH:MM:SS`. `CURRENT_DATE` is the UTC date, KiCad uses local time. |
| `VCSHASH` | `ProjectVars` carries the value; this module does not read git. |
| Board gate scope | One board per page type is not run: three page types (A4, A2 portrait, User) with two layers each. The page types themselves are all run in the schematic gate. Drawing sheets with outline fonts, bitmaps and bounding boxes run only in the schematic gate. |
| Page options on later pages | `is_first_page` false is covered by 32 of 33 pages; the root is the first page. |

## Tests

- `crates/engine/src/drawing_sheet/tests.rs`: default sheet on A4 against the KiCad SVG, text variables, `\n` and label steps, constrained size and bold pen, first-page options, board scale.
- `page_info.rs` (2), `title_block.rs` (4), `increment.rs` (1, the KiCad `test_increment.cpp` cases that fit the drawing sheet settings), `png.rs` (1).
- Only part of KiCad's `qa/tests` for these files is ported. The corpus gate carries the rest of the evidence.

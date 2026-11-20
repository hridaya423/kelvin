# Printing: engine side

Lane: output. Written 2026-11-20 before any code. Status: engine plans written (`crates/engine/src/print/`), unit tests pin the rules; the picture check is not done.

## Scope

KiCad prints through wxWidgets: a dialog collects settings, a `wxPrintout` asks for page N, and the page draws a GAL view onto the printer device. Kelvin has no wx device. The engine therefore produces a `PrintPlan`: a list of pages. Each page is data that says what to draw and where on the paper. The app turns a page into a render scene (`kelvin-render`), then into a printer job or a PDF. Page selection (from, to, copies) belongs to the OS print dialog. The engine only reports the page count and the range `1..=count`.

Sources read: `include/printout.h`, `common/printout.cpp`, `common/board_printout.cpp`, `pcbnew/pcbnew_printout.cpp`, `common/dialogs/dialog_print_generic.cpp`, `pcbnew/dialogs/dialog_print_pcbnew.cpp`, `eeschema/printing/sch_printout.cpp`, `eeschema/printing/dialog_print.cpp`.

## What KiCad prints

### Board (`PCBNEW_PRINTOUT`)

Settings (`PCBNEW_PRINTOUT_SETTINGS`): layer set, mirror, scale, title block (frame and title block), black and white, background, drill marks (none, small, full), pagination (all layers on one page, or one page per layer), Edge.Cuts on all pages, "as item checkboxes", colour theme.

Rules:

1. Page count. Count of checked layers when the pagination is one page per layer. Otherwise 1 when at least one layer is checked, else 0. Zero means "Nothing to print".
2. Page N with one page per layer. The layer set of the page is the Nth layer of `UIOrder()` of the layer set, as long as N is in range. The page title is that layer's name. A page with several layers is titled "Multiple Layers".
3. Edge.Cuts is added to the layer set of every page when the setting is on.
4. Scale. 1 is real size. 0 is fit to page. A custom scale clamps to 0.01 through 100. Fit takes the minimum of `pageSizeIU.x / bbox.w` and `pageSizeIU.y / bbox.h`. The box is the drawing sheet (page size) when the title block prints, else `ComputeBoundingBox(false, false)` of the board. A zero width or height gives scale 1. KiCad writes the fit result back into the settings, so after the first page every page uses the same scale. The plan keeps that behaviour.
5. View centre is the centre of that box. Mirror flips x.
6. Colour. Black and white sets every layer colour to black and the background to white. Colour mode forces alpha 1. Background off forces a white background.
7. Visible items. Without "as item checkboxes": footprint text, values, references, footprints, tracks, vias, zones, filled shapes and pads are always on, so layer visibility alone decides. Via layers draw only when the page has a copper layer. With the option: each of the listed items follows the board's own visibility.
8. Drill marks. None, small (fixed mark of `m_SmallDrillMarkSize` mm, black), full (real hole shape; hole walls draw only in colour mode).
9. The drawing sheet draws when the title block option is on.

### Schematic (`SCH_PRINTOUT`)

1. One page per sheet of the hierarchy, in the order of `SortByPageNumbers(false)`. Page count is the number of active sheets.
2. Scale is always fit: `min(paper.x / sheet.x, paper.y / sheet.y)` with the sheet size from the screen's page settings. No custom scale.
3. All layers visible. The drawing sheet draws when the title block option is on. The page number and first-page flag of the drawing sheet come from the printed screen.
4. Monochrome sets every colour to black and the background to white. Background off gives white. A colour theme overrides the editor theme when "use theme" is on.
5. Pins electrical type is off. KiCad 10 can print through the PDF plotter (`m_UsePdfPrint`); that path is the existing schematic PDF plot and needs no new code.

## Shape of the engine API

```text
engine/src/print/
  mod.rs        PrintPage, PrintPlan, Color mode, DrillMarks, Pagination
  board.rs      board_print_plan(board, settings, paper) -> PrintPlan
  sch.rs        sch_print_plan(schematic, settings, paper) -> PrintPlan
```

`PrintPage` carries: title, paper size in IU, layer set (board) or sheet path (schematic), scale resolved, view centre, mirror, monochrome, background colour, drawing sheet flag, drill marks mode and size, item-visibility overrides. The app supplies the paper size in inches (from the OS) and the engine converts to IU the way `pageSizeIn` becomes `pageSizeIU`.

The settings types hold the values that KiCad persists (`m_Printing` in the app settings): monochrome, title block, scale, layers, mirror, drill marks, pagination, edge cuts, as-items, background, use theme, colour theme. Load and save follow `settings/app_settings`.

## Verification

KiCad's print path needs a GUI, so `kicad-cli` has no oracle for it. Two checks stand in:

1. Plan unit tests that pin the rules above with numbers read from the source: page count per option, layer order of pages, scale clamp, fit-to-page result on a corpus board for A4 and Letter, board-box versus sheet-box.
2. A picture check (gate 4): the app renders a page to a PNG with `--snap`; the agent opens it. A one-page-per-layer print of a demo board is compared against the same layer plotted by `kicad-cli pcb export svg` with the same layer set, scale and colour mode (shape coverage, same method as `pcb-scene-compare`).

## Plan

1. `print/mod.rs` types and settings load and save. Unit tests for clamp and page count.
2. `board.rs`: page list, layer order, Edge.Cuts rule, fit scale, view box.
3. `sch.rs`: page list through `sort_by_page_numbers`, fit scale, drawing sheet flags.
4. Hand the plan to the render crate: one function `page_to_scene` is the app's job and stays outside this lane unless the render lane has a hook.
5. Gate: item 2 of Verification.

## Log

### 2026-11-20 10:30: engine plans

- `print/mod.rs`: `PrintoutSettings` (load and save through `AppSettingsParams`: `printing.monochrome`, `title_block`, `scale`), `ScaleChoice` (fit is 0, one is 1, custom clamps to 0.01 through 100), `fit_scale`.
- `print/board.rs`: `PcbnewPrintoutSettings` (layer set, mirror, drill marks, pagination, edge cuts on all pages, as item checkboxes; `set_layer_set_from_list` returns the page count as `setLayerSetFromList` does), `print_page` and `board_print_plan`. One page per layer takes the layer from `UIOrder()`; Edge.Cuts joins every page when the option is on; the title is the layer name for one layer and "Multiple Layers" otherwise. The fit scale is computed on the first page and kept for the later pages, as KiCad writes it back into its settings. The fit box is the sheet with a title block and `compute_bounding_box(false, false)` without; an empty box gives scale 1. The small drill mark is 0.35 mm (`SmallDrillMarkSize` of the advanced configuration). Hole walls draw for full marks in colour mode only.
- `print/sch.rs`: `sch_print_plan` lists the sheets through `sort_by_page_numbers`, one page per sheet, always fit scale on the sheet size from the screen's page settings, the drawing sheet flag from `title_block`, the page number and first-page flag of the sheet. The paper size in IU truncates to whole mils before the conversion, as the `int` parameter of `SCH_PRINTOUT::milsToIU` does.
- Not done: the colour theme application (`use_theme` is passed on as a theme name), the item-visibility list for `as item checkboxes` (the plan carries the flag; the renderer reads the board's own visibility), the picture check, and the app side (`page_to_scene`).
- Tests: `cargo test -p kelvin-engine print::` (12 tests).


### 2026-11-20 13:40: item visibility per page

- `BoardVisibility` (`pcb/footprint_bbox.rs`) now holds the visible render items of the project (`board.visible_items`). The default set is `GAL_SET::DefaultVisible()`; the file overrides only the user visibility layers, through the existing `visible_user_layers`. `is_element_visible` answers `BOARD::IsElementVisible`.
- `BoardPage.items` replaces the two flags of the first slice. It lists the render items drawn on the page, as `PCBNEW_PRINTOUT::setupViewLayers` sets them: with "as item checkboxes", the 21 listed items that the board shows; otherwise the ten always-on items, plus the four via items when the page has a copper layer. Drill marks add the hole items (and the hole walls for full marks in colour). The drawing sheet item follows the title block option.
- Tests: `cargo test -p kelvin-engine print::` (15 tests).
- Not done: colour theme application, the picture check, the app side (`page_to_scene`).

### 2026-11-20 14:30: colour theme choice

- `PcbnewPrintoutSettings.theme` and `BoardPage.theme` carry the print colour theme. `set_background_and_theme` follows the OK handler of `DIALOG_PRINT_PCBNEW`: it stores the background and use-theme flags in the application settings and in the printout settings, and takes the selected theme only when "use theme" is on (the editor's theme applies otherwise). The schematic page already carried its theme (`SchPage.theme`, from `use_theme` and `color_theme`).
- Tests: `cargo test -p kelvin-engine print::` (16 tests).
- Engine side complete. Open: the picture check and the app side (`page_to_scene`, the colours of a theme are the renderer's job). Both need a render hook in `kelvin-render` and belong to the app lane.

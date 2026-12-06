// Port of KiCad 10.0.8 eeschema/tools/sch_drawing_tools.cpp (ImportGraphics) and eeschema/import_gfx/dialog_import_gfx_sch.cpp
// (TransferDataFromWindow).

use crate::core::FileArg;
use crate::geom::vector2d::V2D;
use crate::import_gfx::sch::{SchGraphic, SchImporter};
use crate::import_gfx::{self, dxf::DxfImportUnits};
use crate::sch::screen::SchItem;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, Item};
use super::pcb_import_graphics::{dxf_units, read_source};
use super::sch_create::{DOCUMENT, point_iu, screen_document};
use super::sch_item::move_item;
use super::CommandError;

pub(super) const FILE: ArgDef = ArgDef::new("file", ArgKind::Text, "The SVG or DXF file; a relative name is relative to the project folder.").file(FileArg::Path).required();
pub(super) const SCALE: ArgDef = ArgDef::new("scale", ArgKind::Number, "The import scale, positive.").default("1.0");
pub(super) const UNITS: ArgDef =
    ArgDef::new("units", ArgKind::Text, "The unit of a DXF file without units in its header: inches, feet, millimeters, centimeter or mils.").default("\"Inches\"");
pub(super) const LINE_WIDTH: ArgDef = ArgDef::new("line_width", ArgKind::Number, "The line width in millimetres of DXF items that have none.").default("0.2");
pub(super) const AT: ArgDef = ArgDef::new("at", ArgKind::Point, "The cursor point in nanometres: every item moves by it, as the interactive placement does.");
pub(super) const ORIGIN: ArgDef = ArgDef::new("origin", ArgKind::Point, "The place at point in nanometres: it sets the import offset.");

pub(super) const IMPORT_GRAPHICS: CommandDef = CommandDef {
    name: "graphics.import",
    effects: &[],
    title: "Import Graphics",
    description: "Imports the graphic shapes of an SVG or DXF file into a schematic sheet as graphic lines, shapes and \
                  texts, as KiCad's schematic Import Graphics does: an SVG file is read in millimetres at 96 dpi, a DXF \
                  file in the units of its header (or the `units` argument when it has none); the result is multiplied \
                  by the scale. With `origin` the import offset is set, as the dialog's absolute placement does; with `at` \
                  every item moves by that point, as the interactive placement does.",
    args: &[DOCUMENT.required(), FILE, SCALE, UNITS, LINE_WIDTH, AT, ORIGIN],
    kicad_actions: &["eeschema.EditorControl.importGraphics", "eeschema.EditorControl.ddImportGraphics"],
    run: import_graphics,
};

pub(super) fn imported_items(design: &Design, args: &Args, lib_symbol_unit: Option<i32>) -> Result<Vec<SchItem>, CommandError> {
    let scale = args.number("scale");
    if scale <= 0.0 {
        return Err(CommandError::argument("scale", "Import scale must be a positive number.".to_string()));
    }
    let source = read_source(design, args)?;
    let mut importer = SchImporter::new(lib_symbol_unit);
    importer.line_width_mm = 0.0;
    let mut unit = DxfImportUnits::Default;
    if source.dxf {
        unit = dxf_units(args)?;
        importer.line_width_mm = (args.number("line_width") * 1.0e6).round() / 1.0e6;
    }
    if let Some([x, y]) = args.opt_point("origin") {
        let iu_to_mm = 1.0 / importer.millimeter_to_iu;
        let nm_to_iu = importer.millimeter_to_iu / 1.0e6;
        importer.import_offset_mm = V2D::new(x as f64 * nm_to_iu / scale * iu_to_mm, y as f64 * nm_to_iu / scale * iu_to_mm);
    }
    if source.dxf {
        import_gfx::import_dxf(&source.data, scale, &mut importer, unit);
    } else {
        import_gfx::import_svg(&source.data, scale, &mut importer);
    }
    if importer.items.is_empty() {
        let mut message = String::new();
        for warning in &importer.messages {
            message.push_str(warning);
            message.push('\n');
        }
        message.push_str("No graphic items found in file.");
        return Err(CommandError::argument("file", message));
    }
    let delta = match args.opt_point("at") {
        Some(at) => Some(point_iu("at", at)?),
        None => None,
    };
    Ok(importer
        .items
        .into_iter()
        .map(|graphic| {
            let mut item = match graphic {
                SchGraphic::Line(line) => SchItem::Line(line),
                SchGraphic::Shape(shape) => SchItem::Shape(shape),
                SchGraphic::Text(text) => SchItem::Text(text),
            };
            if let Some(delta) = delta {
                move_item(&mut item, delta);
            }
            item
        })
        .collect())
}

fn import_graphics(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = screen_document(commit.design(), args.text("document"))?;
    for item in imported_items(commit.design(), args, None)? {
        commit.add(doc, Item::Sch(item))?;
    }
    Ok(())
}

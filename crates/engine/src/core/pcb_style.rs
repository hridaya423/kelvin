// Port of KiCad 10.0.8 pcbnew/footprint.cpp FOOTPRINT::ApplyDefaultSettings with the StyleFromSettings of pcbnew/pcb_text.cpp, pcb_textbox.cpp, pcb_shape.cpp, pcb_dimension.cpp and pcb_barcode.cpp.

use serde_json::Value;

use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::text::{Field, Text};
use crate::pcb::text::EdaText;
use crate::project::Project;

use super::pcb_dimension::measurement_defaults;
use super::pcb_draw::line_thickness;
use super::pcb_text::{is_back_layer, text_defaults};
use super::setup::STYLE_FLAGS;

#[derive(Clone, Copy, Default)]
pub(super) struct StyleFlags {
    pub fields: bool,
    pub text: bool,
    pub shapes: bool,
    pub dimensions: bool,
    pub barcodes: bool,
}

pub(super) fn style_flags(project: Option<&Project>) -> StyleFlags {
    let read = |index: usize| {
        let key = format!("board.design_settings.defaults.{}", STYLE_FLAGS[index].1);
        project.and_then(|project| project.file.get(&key)).and_then(Value::as_bool).unwrap_or(false)
    };
    StyleFlags { fields: read(0), text: read(1), shapes: read(2), dimensions: read(3), barcodes: read(4) }
}

fn style_text(base: &mut EdaText, layer: PcbLayerId, in_footprint: bool, back: bool, project: Option<&Project>) {
    let defaults = text_defaults(project, layer);
    base.size = defaults.size;
    base.stroke_width = defaults.thickness;
    base.italic = defaults.italic;
    if in_footprint {
        base.keep_upright = defaults.upright;
    }
    base.mirrored = back;
}

fn style_field(field: &mut Field, back: bool, project: Option<&Project>) {
    let Text { base, layer, .. } = &mut field.text;
    style_text(base, *layer, true, back, project);
}

pub(super) fn apply_default_settings(footprint: &mut Footprint, board: &crate::pcb::board::Board, project: Option<&Project>, flags: StyleFlags) {
    if flags.fields {
        for field in &mut footprint.fields {
            let back = is_back_layer(board, field.text.layer);
            style_field(field, back, project);
        }
    }
    for drawing in &mut footprint.drawings {
        match drawing {
            Drawing::Text(text) if flags.text => {
                let back = is_back_layer(board, text.layer);
                style_text(&mut text.base, text.layer, true, back, project);
            }
            Drawing::TextBox(text_box) if flags.text => {
                let layer = text_box.layer;
                text_box.shape.stroke.width = line_thickness(project, layer);
                let back = is_back_layer(board, layer);
                style_text(&mut text_box.text, layer, true, back, project);
            }
            Drawing::Shape(shape) if flags.shapes && !shape.layer.is_copper() => {
                shape.base.stroke.width = line_thickness(project, shape.layer);
            }
            Drawing::Dimension(dimension) if flags.dimensions => {
                let layer = dimension.text.layer;
                let back = is_back_layer(board, layer);
                style_text(&mut dimension.text.base, layer, true, back, project);
                dimension.line_thickness = line_thickness(project, layer);
                let defaults = measurement_defaults(project);
                dimension.set_units_mode(defaults.units_mode);
                dimension.units_format = defaults.units_format;
                dimension.precision = defaults.precision;
                dimension.suppress_zeroes = defaults.suppress_zeroes;
                dimension.text_position = defaults.text_position;
                dimension.keep_text_aligned = defaults.keep_text_aligned;
                dimension.update();
            }
            Drawing::Barcode(barcode) if flags.barcodes => {
                barcode.text_size = text_defaults(project, barcode.layer).size.y;
            }
            _ => {}
        }
    }
}
